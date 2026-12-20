//! Свой ввод: SendInput с меткой, лампочка Scroll Lock, символ клавиши по раскладке окна.

use std::mem::size_of;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, SendInput, ToUnicodeEx, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_SCROLL, VK_SHIFT,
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

/// Стереть `erase` символов Backspace-ами и напечатать `text`; всё одним вызовом.
/// `false` — система не приняла ввод (например, окно с повышенными правами).
pub fn send_edit(erase: usize, text: &str) -> bool {
    let mut events = Vec::with_capacity(erase * 2 + text.len() * 2);
    for _ in 0..erase {
        events.push(key_event(VK_BACK, 0, 0));
        events.push(key_event(VK_BACK, 0, KEYEVENTF_KEYUP));
    }
    for unit in text.encode_utf16() {
        events.push(key_event(0, unit, KEYEVENTF_UNICODE));
        events.push(key_event(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }
    send(&events)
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
pub fn char_for_key(vk: u32, scan: u32, shift: bool, foreground: HWND) -> Option<char> {
    unsafe {
        let thread = GetWindowThreadProcessId(foreground, null_mut());
        let layout = GetKeyboardLayout(thread);
        // Состояние клавиш собираем сами: Shift по нашим событиям, CapsLock — переключатель.
        let mut state = [0u8; 256];
        if shift {
            state[usize::from(VK_SHIFT)] = 0x80;
        }
        if GetKeyState(i32::from(VK_CAPITAL)) & 1 != 0 {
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
