//! «Конвертировать выделенное»: копируем выделение через буфер обмена, конвертируем, вставляем,
//! затем возвращаем пользователю прежнее содержимое буфера.

use super::{input, wide};
use crate::engine::{self, Table};
use std::ptr::{copy_nonoverlapping, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::Threading::Sleep;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MsgWaitForMultipleObjects, PeekMessageW, PostQuitMessage, MSG, PM_REMOVE, QS_ALLINPUT, WM_QUIT,
};

/// Сколько ждать отпускания Shift/Ctrl/Alt/Win горячей клавиши: человек отпускает за сотни мс,
/// дольше — клавиша, скорее всего, залипла, и мы отпускаем её сами.
const WAIT_MODIFIERS_MS: u64 = 700;
/// Шаг опроса: достаточно мелкий, чтобы не терять время, и достаточно крупный, чтобы не греть процессор.
const POLL_MS: u32 = 10;
/// Буфер может быть занят менеджером буфера на несколько мс; десять попыток по 10 мс.
const OPEN_RETRIES: u32 = 10;
/// Ждём, пока приложение отреагирует на Ctrl+C; нет реакции — ничего не выделено.
const COPY_TIMEOUT_MS: u64 = 500;
/// Пауза после Ctrl+V: приложение должно успеть прочитать буфер до восстановления.
const PASTE_SETTLE_MS: u64 = 200;

const CF_UNICODETEXT: u32 = 13;
const VK_C: u16 = 0x43;
const VK_V: u16 = 0x56;
/// LSHIFT, RSHIFT, LCTRL, RCTRL, LALT, RALT, LWIN, RWIN.
const MODIFIERS: [u16; 8] = [0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C];

/// Форматы, чьи данные не `HGLOBAL` (дескрипторы GDI) или привязаны к владельцу: их не снимаем.
fn is_snapshot_format(format: u32) -> bool {
    !matches!(format, 2 | 3 | 9 | 14 | 0x80..=0x83 | 0x8E | 0x300..=0x3FF)
}

/// Ждёт `ms`, но обрабатывает сообщения: хук работает в нашем потоке и застрянет, если поток спит.
pub fn pause(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    PostQuitMessage(msg.wParam as i32);
                    return;
                }
                DispatchMessageW(&msg);
            }
            let left = end.saturating_duration_since(Instant::now()).as_millis() as u32;
            if left == 0 {
                return;
            }
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, left.min(POLL_MS), QS_ALLINPUT);
        }
    }
}

/// Открытый буфер обмена; закрывается при выходе из области видимости.
struct Open;

impl Open {
    fn new() -> Option<Open> {
        for _ in 0..OPEN_RETRIES {
            if unsafe { OpenClipboard(null_mut()) } != 0 {
                return Some(Open);
            }
            unsafe { Sleep(POLL_MS) };
        }
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

/// Все форматы буфера в нашей памяти: (формат, байты).
fn snapshot() -> Option<Vec<(u32, Vec<u8>)>> {
    let _open = Open::new()?;
    let mut items = Vec::new();
    unsafe {
        let mut format = EnumClipboardFormats(0);
        while format != 0 {
            if is_snapshot_format(format) {
                let handle = GetClipboardData(format);
                if !handle.is_null() {
                    let size = GlobalSize(handle);
                    let ptr = GlobalLock(handle) as *const u8;
                    if size > 0 && !ptr.is_null() {
                        items.push((format, std::slice::from_raw_parts(ptr, size).to_vec()));
                    }
                    if !ptr.is_null() {
                        GlobalUnlock(handle);
                    }
                }
            }
            format = EnumClipboardFormats(format);
        }
    }
    Some(items)
}

/// Кладёт байты в открытый буфер. Память после успеха принадлежит системе.
fn put(format: u32, bytes: &[u8]) {
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
        if handle.is_null() {
            return;
        }
        let ptr = GlobalLock(handle) as *mut u8;
        if ptr.is_null() {
            GlobalFree(handle);
            return;
        }
        copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        GlobalUnlock(handle);
        if SetClipboardData(format, handle).is_null() {
            GlobalFree(handle);
        }
    }
}

fn restore(items: &[(u32, Vec<u8>)]) {
    if let Some(_open) = Open::new() {
        unsafe { EmptyClipboard() };
        for (format, bytes) in items {
            put(*format, bytes);
        }
    }
}

fn read_text() -> Option<String> {
    let _open = Open::new()?;
    unsafe {
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            return None;
        }
        let ptr = GlobalLock(handle) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let max = GlobalSize(handle) / 2;
        let units = std::slice::from_raw_parts(ptr, max);
        let text = String::from_utf16_lossy(&units[..units.iter().position(|&u| u == 0).unwrap_or(max)]);
        GlobalUnlock(handle);
        Some(text)
    }
}

/// Ждём отпускания модификаторов; оставшиеся зажатыми отпускаем сами, иначе Ctrl+C станет Ctrl+Shift+C.
fn release_modifiers() {
    let down = |vk: u16| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
    let end = Instant::now() + Duration::from_millis(WAIT_MODIFIERS_MS);
    while MODIFIERS.iter().any(|&vk| down(vk)) && Instant::now() < end {
        pause(u64::from(POLL_MS));
    }
    for vk in MODIFIERS.into_iter().filter(|&vk| down(vk)) {
        input::key_up(vk);
    }
}

/// Заменяет выделенный текст его конвертацией. Ничего не выделено или нечего менять — буфер как был.
pub fn convert_selection(table: &Table) {
    release_modifiers();
    // Не смогли снять снимок — буфер трогать нельзя: потеряем чужие данные.
    let Some(saved) = snapshot() else { return };
    match Open::new() {
        Some(_open) => unsafe { EmptyClipboard() },
        None => return restore(&saved),
    };
    let before = unsafe { GetClipboardSequenceNumber() };
    input::ctrl_combo(VK_C);

    let end = Instant::now() + Duration::from_millis(COPY_TIMEOUT_MS);
    while Instant::now() < end
        && (unsafe { GetClipboardSequenceNumber() } == before || unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } == 0)
    {
        pause(u64::from(POLL_MS));
    }
    let converted = read_text().map(|text| (engine::convert(table, &text), text));
    let Some((new, _)) = converted.filter(|(new, old)| new != old) else {
        return restore(&saved);
    };

    let Some(_open) = Open::new() else { return restore(&saved) };
    unsafe { EmptyClipboard() };
    let bytes: Vec<u8> = new.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
    put(CF_UNICODETEXT, &bytes);
    // Не пускать нашу временную запись в историю Win+V, облако и мониторы буфера.
    for name in ["ExcludeClipboardContentFromMonitorProcessing", "CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"] {
        let format = unsafe { RegisterClipboardFormatW(wide(name).as_ptr()) };
        put(format, &0u32.to_le_bytes());
    }
    drop(_open);
    input::ctrl_combo(VK_V);
    pause(PASTE_SETTLE_MS);
    restore(&saved);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gdi_and_owner_display_formats_are_skipped() {
        for skipped in [2, 3, 9, 14, 0x80, 0x82, 0x8E, 0x300, 0x3FF] {
            assert!(!is_snapshot_format(skipped), "{skipped:#x}");
        }
        for kept in [1, 7, 13, 15, 16, 17, 0x200, 0x400, 0xC000] {
            assert!(is_snapshot_format(kept), "{kept:#x}");
        }
    }
}
