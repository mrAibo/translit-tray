//! Свой ввод: SendInput с меткой, лампочка Scroll Lock, символ клавиши по раскладке окна.

use std::mem::size_of;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, SendInput, ToUnicodeEx, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    HKL, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_SCROLL, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

/// Метка в `dwExtraInfo` всех наших событий: хук по ней узнаёт «своё» и пропускает.
pub const MARK: usize = 0x5452_4C54; // «TRLT»

fn key_event(vk: u16, unit: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: MARK },
        },
    }
}

fn send(events: &[INPUT]) -> bool {
    if events.is_empty() {
        return true;
    }
    let sent = unsafe { SendInput(events.len() as u32, events.as_ptr(), size_of::<INPUT>() as i32) };
    sent as usize == events.len()
}

/// Узкий пробел: им снимаем подсказку автодополнения перед стиранием.
const FILLER: &str = "\u{202F}";

/// Стереть `erase` символов Backspace-ами и напечатать `text`; всё одним вызовом.
/// `false` — система не приняла ввод (например, окно с повышенными правами).
/// `autocomplete`: программа могла дописать и выделить хвост слова, тогда первый Backspace снял бы
/// его, а не нашу букву. Печатаем поверх выделения пробел-заглушку и стираем её вместе с буквой.
pub fn send_edit(erase: usize, text: &str, autocomplete: bool) -> bool {
    send(&edit_events(erase, text, autocomplete))
}

fn edit_events(mut erase: usize, text: &str, autocomplete: bool) -> Vec<INPUT> {
    let mut events = Vec::with_capacity(erase * 2 + text.len() * 2 + 4);
    if autocomplete && erase > 0 {
        type_text(&mut events, FILLER);
        erase += 1;
    }
    for _ in 0..erase {
        events.push(key_event(VK_BACK, 0, 0));
        events.push(key_event(VK_BACK, 0, KEYEVENTF_KEYUP));
    }
    type_text(&mut events, text);
    events
}

fn type_text(events: &mut Vec<INPUT>, text: &str) {
    for unit in text.encode_utf16() {
        events.push(key_event(0, unit, KEYEVENTF_UNICODE));
        events.push(key_event(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }
}

/// Отпустить клавишу с меткой (залипший модификатор).
pub fn key_up(vk: u16) {
    send(&[key_event(vk, 0, KEYEVENTF_KEYUP)]);
}

/// Ctrl+клавиша с меткой.
pub fn ctrl_combo(vk: u16) {
    send(&[
        key_event(VK_CONTROL, 0, 0),
        key_event(vk, 0, 0),
        key_event(vk, 0, KEYEVENTF_KEYUP),
        key_event(VK_CONTROL, 0, KEYEVENTF_KEYUP),
    ]);
}

/// Горит ли лампочка Scroll Lock.
pub fn scroll_lock_on() -> bool {
    unsafe { GetKeyState(i32::from(VK_SCROLL)) & 1 != 0 }
}

/// Нажать и отпустить Scroll Lock с меткой: лампочка переключается, наш хук не реагирует.
pub fn tap_scroll_lock() {
    send(&[key_event(VK_SCROLL, 0, 0), key_event(VK_SCROLL, 0, KEYEVENTF_KEYUP)]);
}

/// Символ, который клавиша даёт в раскладке окна с фокусом. `None` — не ровно один символ
/// (мёртвая клавиша, нет символа, лигатура): такую клавишу не трогаем.
pub fn char_for_key(vk: u32, scan: u32, shift: bool, focus: HWND) -> Option<char> {
    unsafe {
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(focus, null_mut()));
        let caps = GetKeyState(i32::from(VK_CAPITAL)) & 1 != 0;
        char_in_layout(vk, scan, shift, caps, layout)
    }
}

fn char_in_layout(vk: u32, scan: u32, shift: bool, caps: bool, layout: HKL) -> Option<char> {
    unsafe {
        // Состояние клавиш собираем сами: Shift по нашим событиям, CapsLock — переключатель.
        let mut state = [0u8; 256];
        if shift {
            state[usize::from(VK_SHIFT)] = 0x80;
        }
        if caps {
            state[usize::from(VK_CAPITAL)] = 1;
        }
        let mut buf = [0u16; 8];
        // Флаг 4: не менять состояние мёртвых клавиш системы.
        let n = ToUnicodeEx(vk, scan, state.as_ptr(), buf.as_mut_ptr(), buf.len() as i32, 4, layout);
        if n <= 0 {
            return None;
        }
        let mut chars = char::decode_utf16(buf[..n as usize].iter().copied());
        match (chars.next(), chars.next()) {
            (Some(Ok(c)), None) => Some(c),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{convert, Table};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayoutList, LoadKeyboardLayoutW, MapVirtualKeyExW, UnloadKeyboardLayout, KLF_NOTELLSHELL, MAPVK_VK_TO_VSC,
    };

    /// Настоящая раскладка Windows; выгружается, только если её не было у пользователя.
    fn with_layout(id: &str, f: impl Fn(HKL)) {
        unsafe {
            let mut before = [null_mut(); 64];
            let n = GetKeyboardLayoutList(before.len() as i32, before.as_mut_ptr()) as usize;
            let layout = LoadKeyboardLayoutW(super::super::wide(id).as_ptr(), KLF_NOTELLSHELL);
            assert!(!layout.is_null(), "раскладка {id} не загрузилась");
            f(layout);
            if !before[..n].contains(&layout) {
                UnloadKeyboardLayout(layout);
            }
        }
    }

    /// Клавиши (vk, Shift) → то, что увидит пользователь.
    fn typed(layout: HKL, keys: &[(u32, bool)]) -> String {
        let latin: String = keys
            .iter()
            .map(|&(vk, shift)| {
                let scan = unsafe { MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC, layout) };
                char_in_layout(vk, scan, shift, false, layout).unwrap_or_else(|| panic!("клавиша {vk:#x} без символа"))
            })
            .collect();
        convert(&Table::default(), &latin)
    }

    fn letters(word: &str) -> Vec<(u32, bool)> {
        word.chars().map(|c| (c.to_ascii_uppercase() as u32, c.is_ascii_uppercase())).collect()
    }

    // Один тест на обе раскладки: загрузка раскладок общая на процесс.
    #[test]
    fn german_and_english_layouts() {
        for id in ["00000407", "00000409"] {
            with_layout(id, |layout| {
                for (word, want) in [("Zhenya", "Женя"), ("zyb", "зыб"), ("shhuka", "щука"), ("qbloko", "яблоко")] {
                    assert_eq!(typed(layout, &letters(word)), want, "{id}: {word}");
                }
            });
        }
        let word = |a: &str, key: (u32, bool), b: &str| [letters(a), vec![key], letters(b)].concat();
        // Немецкая: # и ' на одной клавише (0xBF), + без Shift (0xBB).
        with_layout("00000407", |de| {
            assert_eq!(typed(de, &word("ob", (0xBF, false), "yom")), "объём");
            assert_eq!(typed(de, &word("den", (0xBF, true), "")), "день");
            assert_eq!(typed(de, &word("s", (0xBB, false), "hema")), "схема");
            assert_eq!(char_in_layout(0xDD, 0x0D, false, false, de), None, "мёртвая клавиша ´");
        });
        // Английская США: # на Shift+3, ' отдельно (0xDE), + на Shift+=.
        with_layout("00000409", |us| {
            assert_eq!(typed(us, &word("ob", (0x33, true), "yom")), "объём");
            assert_eq!(typed(us, &word("den", (0xDE, false), "")), "день");
            assert_eq!(typed(us, &word("s", (0xBB, true), "hema")), "схема");
        });
    }

    #[test]
    fn autocomplete_filler_is_typed_and_erased() {
        let down = |events: &[INPUT]| -> Vec<(u16, u16)> {
            let ki = |e: &INPUT| unsafe { e.Anonymous.ki };
            events.iter().map(ki).filter(|k| k.dwFlags & KEYEVENTF_KEYUP == 0).map(|k| (k.wVk, k.wScan)).collect()
        };
        let sh = 'ш' as u16;
        assert_eq!(down(&edit_events(1, "ш", false)), [(VK_BACK, 0), (0, sh)]);
        assert_eq!(down(&edit_events(1, "ш", true)), [(0, 0x202F), (VK_BACK, 0), (VK_BACK, 0), (0, sh)]);
        assert_eq!(down(&edit_events(0, "ш", true)), [(0, sh)], "стирать нечего: заглушка не нужна");
    }
}
