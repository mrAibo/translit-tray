//! Single instance: именованный мьютекс сеанса.

use windows_sys::w;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// `true` для первого экземпляра. Дескриптор мьютекса намеренно не закрывается:
/// он держит имя занятым до выхода процесса.
pub fn is_first() -> bool {
    unsafe {
        CreateMutexW(std::ptr::null(), 0, w!("Local\\TranslitTray"));
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}
