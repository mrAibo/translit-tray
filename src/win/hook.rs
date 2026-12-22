//! Хуки WH_KEYBOARD_LL и WH_MOUSE_LL. Живут в потоке окна и цикла сообщений.
//! Коллбеки быстрые: без файлов, без ожиданий, без реестра. Тяжёлое уходит в цикл сообщений через PostMessage.

use super::{app, app::App, input, measure, tray};
use crate::config::Hotkey;
use crate::engine::{Edit, Feed};
use std::mem::{size_of, zeroed};
use std::cell::Cell;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_PACKET, VK_SCROLL};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetWindowLongW, GetWindowThreadProcessId,
    SetWindowsHookExW, UnhookWindowsHookEx, ES_PASSWORD, GUITHREADINFO, GWL_STYLE, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
    WM_XBUTTONDOWN,
};

const VK_BACK: u32 = 0x08;
const VK_CAPITAL: u32 = 0x14;

/// Зажатые модификаторы: по биту на левую и правую клавишу.
#[derive(Clone, Copy, Default)]
pub struct Mods(u8);

impl Mods {
    fn bit(vk: u32) -> Option<u8> {
        // LSHIFT RSHIFT LCTRL RCTRL LALT RALT, затем LWIN RWIN.
        match vk {
            0xA0..=0xA5 => Some(1 << (vk - 0xA0)),
            0x5B => Some(0x40),
            0x5C => Some(0x80),
            _ => None,
        }
    }

    fn set(&mut self, vk: u32, down: bool) {
        if let Some(bit) = Self::bit(vk) {
            if down {
                self.0 |= bit;
            } else {
                self.0 &= !bit;
            }
        }
    }

    /// Спрашиваем систему на каждое нажатие, а не ведём свой учёт: отпускание Win после Win+L
    /// уходит на экран блокировки, хук его не видит, и своя копия «залипала» бы.
    fn from_system() -> Mods {
        let mut mods = Mods::default();
        for vk in [0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C] {
            let down = unsafe { GetAsyncKeyState(vk) } < 0;
            mods.set(vk as u32, down);
        }
        mods
    }

    fn shift(self) -> bool {
        self.0 & 0x03 != 0
    }
    fn ctrl(self) -> bool {
        self.0 & 0x0C != 0
    }
    fn alt(self) -> bool {
        self.0 & 0x30 != 0
    }
    fn win(self) -> bool {
        self.0 & 0xC0 != 0
    }

    /// Горячая клавиша сработала: тот же `vk` и точно тот же набор модификаторов.
    fn matches(self, hotkey: &Hotkey, vk: u32) -> bool {
        vk == hotkey.vk
            && self.ctrl() == hotkey.ctrl
            && self.shift() == hotkey.shift
            && self.alt() == hotkey.alt
            && self.win() == hotkey.win
    }
}

/// Как обращаться с клавишей в режиме транслита.
#[derive(Debug, PartialEq)]
enum Kind {
    Backspace,
    /// Даёт текст: буква, цифра, OEM-клавиша, пробел.
    Text,
    /// CapsLock: историю не сбрасывает.
    Neutral,
    /// Стрелки, Home/End, Enter, Tab, Esc, Delete, F-клавиши и прочее: сброс и пропуск.
    Reset,
}

fn classify(vk: u32) -> Kind {
    match vk {
        VK_BACK => Kind::Backspace,
        VK_CAPITAL => Kind::Neutral,
        // пробел, цифры, буквы, цифровой блок, OEM-клавиши
        0x20 | 0x30..=0x39 | 0x41..=0x5A | 0x60..=0x6F | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2 => Kind::Text,
        _ => Kind::Reset,
    }
}

/// Какие клавиши сейчас зажаты: нажатие зажатой клавиши — автоповтор.
pub struct Held([bool; 256]);

impl Held {
    /// Фиксирует нажатие; `true`, если клавиша уже была нажата (автоповтор).
    fn press(&mut self, vk: u32) -> bool {
        std::mem::replace(&mut self.0[(vk & 0xFF) as usize], true)
    }

    fn release(&mut self, vk: u32) {
        self.0[(vk & 0xFF) as usize] = false;
    }
}

/// Состояние хука клавиатуры. Лежит в `App`, значит доступно только из потока сообщений.
pub struct Keys {
    /// Нажатия, которые мы проглотили: их отпускание глотаем тоже.
    swallowed: [bool; 256],
    held: Held,
    foreground: HWND,
    /// В окне с фокусом бывает автодополнение (браузер, Excel): см. `input::send_edit`.
    autocomplete: bool,
    /// Кэш «в этом окне с фокусом поле пароля»: (окно, результат).
    password: (HWND, bool),
}

impl Keys {
    pub fn new() -> Keys {
        Keys {
            swallowed: [false; 256],
            held: Held([false; 256]),
            foreground: null_mut(),
            autocomplete: false,
            password: (null_mut(), false),
        }
    }
}

thread_local! {
    static MOUSE: Cell<HHOOK> = const { Cell::new(null_mut()) };
}

/// Ставит хук клавиатуры; `None` — система отказала.
pub fn install() -> Option<HHOOK> {
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), GetModuleHandleW(std::ptr::null()), 0) };
    (!hook.is_null()).then_some(hook)
}

pub fn uninstall(keyboard: HHOOK) {
    watch_mouse(false);
    unsafe { UnhookWindowsHookEx(keyboard) };
}

/// Хук мыши нужен только в режиме транслита: иначе через нас зря идёт каждое движение мыши.
pub fn watch_mouse(on: bool) {
    let hook = MOUSE.with(Cell::get);
    unsafe {
        if on && hook.is_null() {
            MOUSE.with(|m| m.set(SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), GetModuleHandleW(std::ptr::null()), 0)));
        } else if !on && !hook.is_null() {
            UnhookWindowsHookEx(hook);
            MOUSE.with(|m| m.set(null_mut()));
        }
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Замер (`--measure`) считает только настоящие нажатия, вместе с нашим SendInput; без флага start == 0 и ничего не копится.
    let start = if measure::enabled() { measure::now() } else { 0 };
    let result = handle_key(code, wparam, lparam);
    if start != 0 && code == HC_ACTION as i32 && matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
        let event = &*(lparam as *const KBDLLHOOKSTRUCT);
        if event.dwExtraInfo != input::MARK {
            measure::record(start);
        }
    }
    result
}

unsafe fn handle_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let event = &*(lparam as *const KBDLLHOOKSTRUCT);
        // Свои события и Unicode-пакеты пропускаем сразу, до любой работы.
        if event.dwExtraInfo != input::MARK && event.vkCode != u32::from(VK_PACKET) {
            let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            // `None`: состояние занято (вложенный вызов), клавишу не трогаем.
            if app::with(|app| on_key(app, event.vkCode, event.scanCode, down)) == Some(true) {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wparam as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN) {
        // Клик мог переставить курсор: слово началось заново.
        app::with(|app| app.engine.reset());
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

/// `true` — клавишу проглотить.
fn on_key(app: &mut App, vk: u32, scan: u32, down: bool) -> bool {
    let index = (vk & 0xFF) as usize;
    if !down {
        app.keys.held.release(vk);
        return std::mem::take(&mut app.keys.swallowed[index]);
    }

    let foreground = unsafe { GetForegroundWindow() };
    if foreground != app.keys.foreground {
        app.keys.foreground = foreground;
        app.keys.password = (null_mut(), false);
        app.keys.autocomplete = has_autocomplete(foreground);
        app.keys.held = Held([false; 256]); // отпускание могло уйти в другое окно
        app.engine.reset();
    }
    if Mods::bit(vk).is_some() {
        return false;
    }
    let mods = Mods::from_system();
    let repeat = app.keys.held.press(vk);

    let (toggle, convert) = (app.config.toggle, app.config.convert);
    // Автоповтор горячей клавиши глотаем: режим не меняется, конвертация не шлётся.
    if repeat && (mods.matches(&toggle, vk) || mods.matches(&convert, vk)) {
        return true;
    }
    if mods.matches(&toggle, vk) {
        app.enabled = !app.enabled;
        app.engine.reset();
        tray::post(app::WM_MODE);
        // Scroll Lock переключит лампочку сам; для других клавиш глотаем.
        return toggle.vk != u32::from(VK_SCROLL) && swallow(app, index);
    }
    if mods.matches(&convert, vk) {
        app.engine.reset(); // вставка заменит текст: прежняя история к нему не относится
        tray::post(app::WM_CONVERT);
        return swallow(app, index);
    }
    // Прочие сочетания со Scroll Lock глотаем, иначе лампочка разойдётся с режимом.
    if vk == u32::from(VK_SCROLL) && toggle.vk == vk {
        return swallow(app, index);
    }

    if !app.enabled {
        return false;
    }
    if mods.ctrl() || mods.alt() || mods.win() {
        app.engine.reset();
        return false;
    }
    let focus = focus_window(foreground);
    match classify(vk) {
        Kind::Neutral => false,
        Kind::Reset => {
            app.engine.reset();
            false
        }
        Kind::Backspace | Kind::Text if in_password_field(&mut app.keys, focus) => {
            app.engine.reset();
            false
        }
        Kind::Backspace => match app.engine.backspace() {
            Some(edit) => apply(app, index, edit),
            None => false,
        },
        Kind::Text => match input::char_for_key(vk, scan, mods.shift(), focus) {
            Some(c) => match app.engine.feed(c) {
                Feed::Edit(edit) => apply(app, index, edit),
                Feed::Pass => false,
            },
            None => {
                app.engine.reset();
                false
            }
        },
    }
}

fn swallow(app: &mut App, index: usize) -> bool {
    app.keys.swallowed[index] = true;
    true
}

/// Отправляет правку вместо клавиши. Если система ввод не приняла, клавиша идёт как есть.
fn apply(app: &mut App, index: usize, edit: Edit) -> bool {
    if input::send_edit(edit.erase, &edit.text, app.keys.autocomplete) {
        swallow(app, index)
    } else {
        app.engine.reset();
        false
    }
}

/// Окно, куда идёт ввод. У Пуска и UWP оно живёт в другом потоке, чем активное окно, и раскладка там своя.
fn focus_window(foreground: HWND) -> HWND {
    unsafe {
        let mut info: GUITHREADINFO = zeroed();
        info.cbSize = size_of::<GUITHREADINFO>() as u32;
        // Поток 0 — поток активного окна, с учётом вложенного ввода.
        if GetGUIThreadInfo(0, &mut info) == 0 || info.hwndFocus.is_null() {
            foreground
        } else {
            info.hwndFocus
        }
    }
}

/// Программы, которые сами дописывают хвост слова и выделяют его.
fn is_autocomplete_exe(path: &str) -> bool {
    let exe = path.rsplit('\\').next().unwrap_or(path).to_ascii_lowercase();
    matches!(
        exe.as_str(),
        "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "vivaldi.exe" | "browser.exe" | "excel.exe"
    )
}

/// Вызывается один раз на смену окна, не на каждую клавишу.
fn has_autocomplete(window: HWND) -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len) != 0;
        CloseHandle(process);
        ok && is_autocomplete_exe(&String::from_utf16_lossy(&path[..len as usize]))
    }
}

/// Окно с фокусом — Edit со стилем ES_PASSWORD. Результат кэшируется по HWND.
/// Браузеры и другие нестандартные поля так не определяются (см. README).
fn in_password_field(keys: &mut Keys, focus: HWND) -> bool {
    if keys.password.0 == focus {
        return keys.password.1;
    }
    unsafe {
        let mut class = [0u16; 16];
        let len = GetClassNameW(focus, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        let is_edit = String::from_utf16_lossy(&class[..len]).eq_ignore_ascii_case("edit");
        let password = is_edit && GetWindowLongW(focus, GWL_STYLE) as u32 & ES_PASSWORD as u32 != 0;
        keys.password = (focus, password);
        password
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hotkey(vk: u32, ctrl: bool, shift: bool) -> Hotkey {
        Hotkey { vk, ctrl, shift, alt: false, win: false }
    }

    #[test]
    fn hotkey_needs_exact_modifiers() {
        let mut mods = Mods::default();
        let scroll = hotkey(0x91, false, false);
        assert!(mods.matches(&scroll, 0x91));
        mods.set(0xA1, true); // правый Shift
        assert!(!mods.matches(&scroll, 0x91), "лишний Shift");
        assert!(mods.matches(&hotkey(0x91, false, true), 0x91));
        mods.set(0xA2, true); // левый Ctrl
        assert!(!mods.matches(&hotkey(0x91, false, true), 0x91), "лишний Ctrl");
        assert!(mods.matches(&hotkey(0x91, true, true), 0x91));
        assert!(!mods.matches(&hotkey(0x91, true, true), 0x92), "другой vk");
    }

    #[test]
    fn autocomplete_programs() {
        assert!(is_autocomplete_exe(r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
        assert!(is_autocomplete_exe(r"C:\Office16\EXCEL.EXE"));
        assert!(!is_autocomplete_exe(r"C:\Windows\notepad.exe"));
        assert!(!is_autocomplete_exe(r"C:\chrome.exe\other.exe"));
    }

    #[test]
    fn held_key_repeats_until_released() {
        let mut held = Held([false; 256]);
        assert!(!held.press(0x91), "первое нажатие");
        assert!(held.press(0x91), "автоповтор");
        assert!(held.press(0x91), "ещё автоповтор");
        assert!(!held.press(0x78), "другая клавиша");
        held.release(0x91);
        assert!(!held.press(0x91), "после отпускания");
    }

    #[test]
    fn modifier_released_on_either_side_only() {
        let mut mods = Mods::default();
        mods.set(0xA0, true);
        mods.set(0xA1, true);
        mods.set(0xA0, false);
        assert!(mods.shift(), "правый Shift ещё зажат");
        mods.set(0xA1, false);
        assert!(!mods.shift());
    }

    #[test]
    fn classify_keys() {
        assert_eq!(classify(0x08), Kind::Backspace);
        assert_eq!(classify(0x14), Kind::Neutral);
        for text in [0x20, 0x30, 0x39, 0x41, 0x5A, 0xBA, 0xDE, 0xE2] {
            assert_eq!(classify(text), Kind::Text, "{text:#x}");
        }
        for reset in [0x0D, 0x09, 0x1B, 0x25, 0x24, 0x2E, 0x21, 0x70, 0x91] {
            assert_eq!(classify(reset), Kind::Reset, "{reset:#x}");
        }
    }
}
