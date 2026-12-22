//! Скрытое окно, иконка в трее, меню, справка и уведомления.

use super::{app, autostart, focus, wide};
use crate::config::PRESETS;
use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, CreateFontW, DeleteObject, HFONT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, GetCursorPos, GetForegroundWindow, GetSystemMetrics, IsWindow, MessageBoxW, PostMessageW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowTextW, TrackPopupMenu,
    CW_USEDEFAULT, ES_MULTILINE, ES_READONLY, HICON, ICONINFO, MB_ICONINFORMATION, MB_SETFOREGROUND, MF_CHECKED, MF_GRAYED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, SM_CXSMICON, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE,
    WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_SETFONT, WM_TIMER, WNDCLASSEXW, WS_CAPTION,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE,
};

pub const ID_TOGGLE: u32 = 1;
pub const ID_CONVERT: u32 = 2;
pub const ID_SETTINGS: u32 = 3;
pub const ID_RELOAD: u32 = 4;
pub const ID_AUTOSTART: u32 = 5;
pub const ID_EXIT: u32 = 6;
pub const ID_HELP: u32 = 7;
/// Пресеты клавиши включения: ID_PRESET + номер в `PRESETS`.
pub const ID_PRESET: u32 = 100;

/// Сообщение иконки трея окну (в lparam — мышиное сообщение).
const WM_TRAY: u32 = WM_APP;

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    /// Принял ли трей нашу иконку: при входе в систему он может быть ещё не готов.
    static ICON_SHOWN: Cell<bool> = const { Cell::new(false) };
    /// Идёт двойной щелчок: его второе отпускание режим уже не переключает.
    static DOUBLE_CLICK: Cell<bool> = const { Cell::new(false) };
    /// Окно справки и его шрифт.
    static HELP: Cell<(HWND, HFONT)> = const { Cell::new((null_mut(), null_mut())) };
}

fn window() -> HWND {
    WINDOW.with(Cell::get)
}

/// Создаёт скрытое окно (оно нужно для сообщений трея, окна на экране нет) и иконку.
pub fn create(enabled: bool) -> bool {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: w!("TranslitTrayWindow"),
            hIconSm: null_mut(),
        };
        if RegisterClassExW(&class) == 0 {
            return false;
        }
        // Обычное окно, а не message-only: широковещательное TaskbarCreated идёт только им. Оно не показывается.
        let hwnd = CreateWindowExW(0, class.lpszClassName, w!("Translit Tray"), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        if hwnd.is_null() {
            return false;
        }
        WINDOW.with(|w| w.set(hwnd));
        SetTimer(hwnd, 1, 1000, None); // раз в секунду смотрим, не изменился ли конфиг (не в хуке)
        TASKBAR_CREATED.with(|m| m.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
        // Провал не фатален (панель задач может быть не готова при входе): `ensure_icon` повторит.
        add_icon(enabled);
        true
    }
}

fn add_icon(enabled: bool) {
    let shown = notify(NIM_ADD, enabled);
    ICON_SHOWN.with(|s| s.set(shown));
}

/// Раз в секунду: если трей не принял иконку, пробуем снова.
pub fn ensure_icon() {
    if !ICON_SHOWN.with(Cell::get) {
        add_icon(app::enabled());
    }
}

/// Окно с сообщением: для случаев, когда иконки, а значит и уведомлений, ещё нет.
pub fn alert(text: &str) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), w!("Translit Tray"), MB_ICONINFORMATION | MB_SETFOREGROUND) };
}

/// Справка в обычном окне с моноширинным текстом: колонки ровные, окно не мешает работать.
pub fn show_help(text: &str) {
    let text = wide(&text.replace('\n', "\r\n"));
    let (hwnd, _) = HELP.with(Cell::get);
    unsafe {
        if IsWindow(hwnd) != 0 {
            SetWindowTextW(hwnd, text.as_ptr());
            SetForegroundWindow(hwnd);
            return;
        }
        let px = |n: i32| n * GetDpiForSystem() as i32 / 96;
        let style = WS_CAPTION | WS_SYSMENU | WS_VISIBLE | (ES_MULTILINE | ES_READONLY) as u32;
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW, w!("EDIT"), null(), style, CW_USEDEFAULT, CW_USEDEFAULT, px(480), px(400),
            null_mut(), null_mut(), GetModuleHandleW(null()), null(),
        );
        if hwnd.is_null() {
            return;
        }
        let font = CreateFontW(-px(15), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Consolas"));
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        SetWindowTextW(hwnd, text.as_ptr());
        SetForegroundWindow(hwnd);
        let (_, old) = HELP.with(|h| h.replace((hwnd, font)));
        DeleteObject(old);
    }
}

/// Esc закрывает справку. `true` — сообщение обработано.
pub fn is_help_escape(msg: &MSG) -> bool {
    let (help, _) = HELP.with(Cell::get);
    let hit = !help.is_null() && msg.hwnd == help && msg.message == WM_KEYDOWN && msg.wParam == usize::from(VK_ESCAPE);
    if hit {
        unsafe { DestroyWindow(help) };
    }
    hit
}

pub fn remove() {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &base_data()) };
}

/// Меняет иконку и подсказку.
pub fn set_icon(enabled: bool) {
    notify(NIM_MODIFY, enabled);
}

/// Положить сообщение в очередь окна (из хука: сам хук ничего тяжёлого не делает).
pub fn post(message: u32) {
    unsafe { PostMessageW(window(), message, 0, 0) };
}

/// Всплывающее уведомление трея.
pub fn balloon(title: &str, text: &str) {
    let mut data = base_data();
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_INFO;
    fill(&mut data.szInfoTitle, title);
    fill(&mut data.szInfo, text);
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

fn base_data() -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window();
    data.uID = 1;
    data
}

/// Копирует строку в массив фиксированной длины, оставляя в конце нуль.
fn fill(dst: &mut [u16], s: &str) {
    let room = dst.len() - 1;
    for (d, unit) in dst.iter_mut().take(room).zip(s.encode_utf16()) {
        *d = unit;
    }
}

fn notify(op: u32, enabled: bool) -> bool {
    let mut data = base_data();
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = make_icon(enabled);
    let key = app::with(|app| app.config.toggle.to_string()).unwrap_or_default();
    let tip = if enabled { format!("Транслит включён. {key} — выключить") } else { format!("Транслит выключен. {key} — включить") };
    fill(&mut data.szTip, &tip);
    let ok = unsafe { Shell_NotifyIconW(op, &data) } != 0;
    unsafe { DestroyIcon(data.hIcon) }; // оболочка хранит свою копию
    ok
}

/// Плашка с белой буквой: серая «A» — выключено, зелёная «Я» — включено (видно и без цвета).
fn make_icon(enabled: bool) -> HICON {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let pixels = draw_icon(enabled, size);
    unsafe {
        let colors = CreateBitmap(size, size, 1, 32, pixels.as_ptr().cast());
        let mask = CreateBitmap(size, size, 1, 1, null());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: colors };
        let icon = CreateIconIndirect(&info);
        DeleteObject(colors);
        DeleteObject(mask);
        icon
    }
}

/// Пиксели ARGB сразу в нужном размере: фигуры заданы в сетке 32x32 и масштабируются.
fn draw_icon(enabled: bool, size: i32) -> Vec<u32> {
    const N: i32 = 8; // субпикселей на сторону: сглаживание краёв
    let color: u32 = if enabled { 0xFF2E_A043 } else { 0xFF6B_6B6B }; // ARGB
    let glyph_at = if enabled { in_ya } else { in_a };
    let scale = 32.0 / size as f32;
    let mut pixels = vec![0u32; (size * size) as usize];
    for y in 0..size {
        for x in 0..size {
            let (mut plate, mut glyph) = (0, 0);
            for sy in 0..N {
                for sx in 0..N {
                    let at = |pixel: i32, sub: i32| (pixel as f32 + (sub as f32 + 0.5) / N as f32) * scale;
                    let (fx, fy) = (at(x, sx), at(y, sy));
                    if in_plate(fx, fy) {
                        plate += 1;
                        glyph += i32::from(glyph_at(fx, fy));
                    }
                }
            }
            let total = N * N;
            if plate > 0 {
                let alpha = (plate * 255 / total) as u32;
                let white = (glyph * 255 / plate) as u32; // доля буквы внутри плашки
                let ch = |c: u32| (c * (255 - white) + 255 * white) / 255;
                let (r, g, b) = (ch((color >> 16) & 0xFF), ch((color >> 8) & 0xFF), ch(color & 0xFF));
                pixels[(y * size + x) as usize] = (alpha << 24) | (r << 16) | (g << 8) | b; // альфа без предумножения, как в .ico
            }
        }
    }
    pixels
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        let checked = |on: bool| if on { MF_CHECKED } else { 0 };
        let item = |id: u32, text: &str, flags| AppendMenuW(menu, MF_STRING | flags, id as usize, wide(text).as_ptr());
        let (on, toggle, convert) =
            app::with(|app| (app.enabled, app.config.toggle.to_string(), app.config.convert.to_string())).unwrap_or_default();
        // Текст после табуляции Windows ставит отдельной колонкой.
        item(ID_TOGGLE, &format!("{} транслит\t{toggle}", if on { "Выключить" } else { "Включить" }), 0);
        item(ID_CONVERT, &format!("Конвертировать выделенное\t{convert}"), 0);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        // Подменю уничтожается вместе с родителем (DestroyMenu).
        let submenu = CreatePopupMenu();
        let current = app::with(|app| PRESETS.map(|p| p.matches(&app.config))).unwrap_or_default();
        for (i, preset) in PRESETS.iter().enumerate() {
            AppendMenuW(submenu, MF_STRING | checked(current[i]), (ID_PRESET as usize) + i, wide(preset.name).as_ptr());
        }
        if !current.contains(&true) {
            let own = wide(&format!("Из файла настроек: {toggle} / {convert}"));
            AppendMenuW(submenu, MF_STRING | MF_CHECKED | MF_GRAYED, 0, own.as_ptr());
        }
        AppendMenuW(menu, MF_POPUP, submenu as usize, wide("Клавиша включения").as_ptr());
        item(ID_AUTOSTART, "Автозапуск с Windows", checked(autostart::is_enabled()));
        item(ID_SETTINGS, "Открыть настройки", 0);
        item(ID_RELOAD, "Перечитать настройки", 0);
        item(ID_HELP, "Справка по сочетаниям", 0);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        item(ID_EXIT, "Выход", 0);

        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // Без SetForegroundWindow меню не закрывается кликом мимо.
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY, at.x, at.y, 0, hwnd, null()) as u32;
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        // Справка и настройки открывают своё окно. Меню закрыли щелчком мимо — фокус уже там, куда щёлкнули.
        let opens_window = matches!(id, ID_HELP | ID_SETTINGS);
        if !opens_window && (id != 0 || GetForegroundWindow() == hwnd) {
            focus::restore(hwnd);
        }
        app::on_menu(id);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_TRAY => match lparam as u32 {
            WM_RBUTTONUP => show_menu(hwnd),
            WM_LBUTTONDBLCLK => DOUBLE_CLICK.with(|d| d.set(true)),
            WM_LBUTTONUP if !DOUBLE_CLICK.with(|d| d.replace(false)) => {
                focus::restore(hwnd);
                app::toggle();
            }
            _ => {}
        },
        app::WM_MODE => app::on_mode(),
        app::WM_CONVERT => app::on_convert(Duration::ZERO),
        // Вежливая просьба закрыться (`scripts/install.ps1`, `smoke.ps1`): выходим как через меню.
        WM_CLOSE => PostQuitMessage(0),
        WM_TIMER => app::on_tick(),
        // Проводник перезапустился: иконки исчезли, создаём заново.
        m if m != 0 && m == TASKBAR_CREATED.with(Cell::get) => {
            add_icon(app::enabled());
        }
        _ => return DefWindowProcW(hwnd, message, wparam, lparam),
    }
    0
}

/// Скруглённый квадрат 28x28 с отступом 2 и радиусом 7.
fn in_plate(x: f32, y: f32) -> bool {
    let (dx, dy) = ((x - 16.0).abs() - 7.0, (y - 16.0).abs() - 7.0); // расстояние до ядра 14x14
    let (dx, dy) = (dx.max(0.0), dy.max(0.0));
    dx * dx + dy * dy <= 49.0
}

/// Буква «Я»: стойка справа, петля сверху, ножка по диагонали.
fn in_ya(x: f32, y: f32) -> bool {
    let stem = (19.0..=23.0).contains(&x) && (8.0..=24.0).contains(&y);
    let bowl = (11.0..=23.0).contains(&x) && ((8.0..=11.5).contains(&y) || (14.5..=18.0).contains(&y));
    let side = (11.0..=14.5).contains(&x) && (8.0..=18.0).contains(&y);
    // ножка по диагонали вниз влево
    let leg = (11.0..=21.0).contains(&x) && (18.0..=24.0).contains(&y) && near((19.0, 18.0), (11.0, 24.0), 2.0, x, y);
    stem || bowl || side || leg
}

/// Буква «A»: две наклонные и перекладина.
fn in_a(x: f32, y: f32) -> bool {
    let sides = near((16.0, 8.5), (10.0, 25.0), 1.9, x, y) || near((16.0, 8.5), (22.0, 25.0), 1.9, x, y);
    let bar = (12.0..=20.0).contains(&x) && (17.0..=20.5).contains(&y);
    (8.0..=24.0).contains(&y) && (sides || bar)
}

/// Точка не дальше `half` от отрезка `a`-`b`.
fn near(a: (f32, f32), b: (f32, f32), half: f32, x: f32, y: f32) -> bool {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * vx + (y - a.1) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    let (px, py) = (a.0 + t * vx - x, a.1 + t * vy - y);
    px * px + py * py <= half * half
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_differ_by_shape_not_only_by_colour() {
        for size in [16, 20, 24, 32] {
            // Светлые пиксели — буква, цвет плашки не важен.
            let glyph = |on| draw_icon(on, size).iter().map(|p| p & 0xFF > 0xB0).collect::<Vec<_>>();
            let (off, on) = (glyph(false), glyph(true));
            let different = off.iter().zip(&on).filter(|(a, b)| a != b).count();
            assert!(different * 20 > off.len(), "{size}: отличаются только {different} пикселей");
        }
    }
}
