//! Возврат фокуса. Щелчок по трею забирает его у окна, где печатает пользователь,
//! а «Конвертировать выделенное» должно сработать именно там.

use std::cell::Cell;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, IsWindow, SetForegroundWindow, EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS,
};

thread_local! {
    /// Последнее активное окно, кроме нашего и панели задач.
    static LAST: Cell<HWND> = const { Cell::new(null_mut()) };
}

/// Начать следить за сменой активного окна. События приходят в наш цикл сообщений.
pub fn watch() {
    unsafe {
        remember(GetForegroundWindow());
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            Some(on_foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
    }
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    remember(hwnd);
}

fn remember(hwnd: HWND) {
    if !hwnd.is_null() && !is_taskbar(hwnd) {
        LAST.with(|l| l.set(hwnd));
    }
}

/// Панель задач и всплывающая панель скрытых значков (Windows 10 и 11).
fn is_taskbar(hwnd: HWND) -> bool {
    let mut class = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) }.max(0) as usize;
    matches!(
        String::from_utf16_lossy(&class[..len]).as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland"
    )
}

/// Вернуть фокус окну пользователя, если он сейчас у `own` (нашего скрытого окна) или у панели задач.
/// Если пользователь успел перейти в другое окно, не мешаем.
pub fn restore(own: HWND) {
    let last = LAST.with(Cell::get);
    unsafe {
        let now = GetForegroundWindow();
        if (now.is_null() || now == own || is_taskbar(now)) && IsWindow(last) != 0 {
            SetForegroundWindow(last);
        }
    }
}
