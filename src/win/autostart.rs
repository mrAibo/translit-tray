//! Автозапуск: значение `TranslitTray` в HKCU\...\Run, путь к exe в кавычках.

use super::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "TranslitTray";

/// Есть ли запись в реестре (галочка в меню берётся из факта, а не из памяти).
pub fn is_enabled() -> bool {
    unsafe {
        let mut key: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), 0, KEY_QUERY_VALUE, &mut key) != 0 {
            return false;
        }
        let found = RegQueryValueExW(key, wide(VALUE).as_ptr(), null(), null_mut(), null_mut(), null_mut()) == 0;
        RegCloseKey(key);
        found
    }
}

/// Ставит или снимает запись. Вызывается только из цикла сообщений, не из хука.
pub fn set(enabled: bool) {
    unsafe {
        let mut key: HKEY = null_mut();
        let opened = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        );
        if opened != 0 {
            return;
        }
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let data = wide(&format!("\"{}\"", exe.display()));
                RegSetValueExW(key, wide(VALUE).as_ptr(), 0, REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32);
            }
        } else {
            RegDeleteValueW(key, wide(VALUE).as_ptr());
        }
        RegCloseKey(key);
    }
}
