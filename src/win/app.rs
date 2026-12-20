//! Состояние программы и цикл сообщений. Всё в одном потоке, поэтому `thread_local`, а не замки.

use super::{autostart, hook, hook::Keys, input, single, tray};
use crate::config::Config;
use crate::engine::Engine;
use std::cell::RefCell;
use std::ptr::null_mut;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_SCROLL;
use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, PostQuitMessage, MSG, WM_APP};

/// Хук просит окно выполнить «Конвертировать выделенное» (тяжёлое — не в хуке).
pub const WM_CONVERT: u32 = WM_APP + 1;
/// Режим изменился в хуке: окно перерисует иконку.
pub const WM_MODE: u32 = WM_APP + 2;

pub struct App {
    pub config: Config,
    pub engine: Engine,
    /// Режим транслита: наше булево, лампочка Scroll Lock лишь его отражает.
    pub enabled: bool,
    pub keys: Keys,
}

thread_local! {
    static APP: RefCell<App> = RefCell::new({
        let config = Config::default();
        let engine = Engine::new(config.table.clone());
        App { config, engine, enabled: false, keys: Keys::new() }
    });
}

/// Доступ к состоянию. `None`, если оно уже занято: хук может вызваться посреди нашей работы,
/// и тогда он пропускает клавишу, а не падает.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|app| app.try_borrow_mut().ok().map(|mut app| f(&mut app)))
}

/// Возвращает код выхода процесса.
pub fn run() -> i32 {
    if !single::is_first() {
        return 0;
    }
    if !tray::create(false) {
        return 1;
    }
    let Some(hooks) = hook::install() else {
        tray::remove();
        return 1;
    };
    // На старте режим выключен, лампочка должна с ним совпадать.
    if with(|app| app.config.toggle.vk == u32::from(VK_SCROLL)) == Some(true) && input::scroll_lock_on() {
        input::tap_scroll_lock();
    }

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
    }

    hook::uninstall(hooks);
    tray::remove();
    0
}

pub fn enabled() -> bool {
    with(|app| app.enabled).unwrap_or(false)
}

/// Переключение из меню или по двойному клику. Шлёт Scroll Lock с меткой, чтобы лампочка не разошлась.
pub fn toggle() {
    let Some((on, uses_scroll_lock)) = with(|app| {
        app.enabled = !app.enabled;
        app.engine.reset();
        (app.enabled, app.config.toggle.vk == u32::from(VK_SCROLL))
    }) else {
        return;
    };
    tray::set_icon(on);
    if uses_scroll_lock {
        input::tap_scroll_lock();
    }
}

pub fn on_menu(id: u32) {
    match id {
        tray::ID_TOGGLE => toggle(),
        tray::ID_CONVERT => on_convert(),
        tray::ID_SETTINGS => on_open_settings(),
        tray::ID_RELOAD => on_reload_config(),
        tray::ID_AUTOSTART => autostart::set(!autostart::is_enabled()),
        tray::ID_EXIT => unsafe { PostQuitMessage(0) },
        _ => {}
    }
}

/// Конвертация выделенного через буфер обмена. Заполняет следующий таск.
pub fn on_convert() {}

/// Открытие файла настроек. Заполняет следующий таск.
pub fn on_open_settings() {}

/// Перечтение конфига. Заполняет следующий таск.
pub fn on_reload_config() {}
