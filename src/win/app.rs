//! Состояние программы и цикл сообщений. Всё в одном потоке, поэтому `thread_local`, а не замки.

use super::{autostart, clipboard, hook, hook::Keys, input, measure, single, tray, wide};
use crate::config::{self, Config, PRESETS};
use crate::engine::Engine;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::SystemTime;
use windows_sys::w;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_SCROLL;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MessageBoxW, PostQuitMessage, IDYES, MB_ICONINFORMATION, MB_YESNO, MSG, SW_SHOWNORMAL, WM_APP,
};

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
    /// Идёт конвертация выделенного: повторное нажатие игнорируется.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    /// Время изменения файла конфига при последнем чтении (`None` — файла не было).
    static LOADED: Cell<Option<SystemTime>> = const { Cell::new(None) };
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
    if std::env::args().any(|arg| arg == "--measure") {
        measure::enable();
    }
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

    reload(false);

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
    }

    hook::uninstall(hooks);
    tray::remove();
    measure::report();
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
        tray::ID_HELP => on_help(),
        tray::ID_SETTINGS => on_open_settings(),
        tray::ID_RELOAD => on_reload_config(),
        tray::ID_AUTOSTART => autostart::set(!autostart::is_enabled()),
        tray::ID_EXIT => unsafe { PostQuitMessage(0) },
        id if (tray::ID_PRESET..tray::ID_PRESET + PRESETS.len() as u32).contains(&id) => {
            on_preset((id - tray::ID_PRESET) as usize);
        }
        _ => {}
    }
}

/// Конвертация выделенного через буфер обмена. Пока идёт, повторные просьбы игнорируются.
pub fn on_convert() {
    if BUSY.with(|b| b.replace(true)) {
        return;
    }
    if let Some(table) = with(|app| app.config.table.clone()) {
        clipboard::convert_selection(&table);
    }
    BUSY.with(|b| b.set(false));
}

/// `%APPDATA%\translit-tray\config.ini`; `None`, если `APPDATA` не задана.
fn config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("translit-tray").join("config.ini"))
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Справка: действующая таблица только для чтения; «Да» открывает файл настроек для правки.
fn on_help() {
    let Some(table) = with(|app| app.config.table.clone()) else { return };
    let text = format!(
        "{}\n\n«+» разделяет сочетания: s+h даёт «с» и «х», а не «ш». Backspace откатывает одну латинскую букву.\n\nОткрыть файл настроек, чтобы изменить таблицу?",
        crate::engine::help_text(&table)
    );
    let answer = unsafe { MessageBoxW(null_mut(), wide(&text).as_ptr(), w!("Справка: сочетания"), MB_YESNO | MB_ICONINFORMATION) };
    if answer == IDYES {
        on_open_settings();
    }
}

/// Открытие файла настроек; файл создаётся только здесь.
pub fn on_open_settings() {
    let Some(path) = config_path() else { return };
    if !path.exists() {
        let written = path.parent().is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
            && std::fs::write(&path, config::default_config_text()).is_ok();
        if !written {
            return tray::balloon("Настройки не открыты", "Не удалось создать файл конфигурации");
        }
    }
    let file = wide(&path.to_string_lossy());
    unsafe { ShellExecuteW(null_mut(), w!("open"), file.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

/// Выбор пресета клавиши: правит в файле только `toggle` и `convert` и применяет сразу (файл пишется только здесь, не в хуке).
fn on_preset(index: usize) {
    let (Some(path), Some(preset)) = (config_path(), PRESETS.get(index)) else { return };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => config::default_config_text(),
        Err(error) => return tray::balloon("Клавиша не изменена", &format!("файл не прочитан: {error}")),
    };
    let written = path.parent().is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
        && config::write_atomic(&path, &config::apply_preset(&text, preset)).is_ok();
    if !written {
        return tray::balloon("Клавиша не изменена", "Не удалось записать файл конфигурации");
    }
    reload(false);
    // Если конфиг не разобрался, reload уже показал ошибку: врать про клавишу не нужно.
    if with(|app| preset.matches(&app.config)) == Some(true) {
        tray::balloon("Клавиша включения", &format!("Включает: {}; конвертирует выделенное: {}", preset.toggle, preset.convert));
    }
}

/// Пункт меню: перечитать файл, даже если время изменения то же.
pub fn on_reload_config() {
    reload(true);
}

/// Раз в секунду: файл изменился с прошлого чтения?
pub fn on_tick() {
    if config_path().is_some_and(|path| modified(&path) != LOADED.with(Cell::get)) {
        reload(true);
    }
}

/// Читает файл конфига. Нет файла — конфиг по умолчанию; ошибка чтения или разбора оставляет прежний конфиг, о ней говорит уведомление.
/// `announce`: сказать «Настройки применены» (при старте молчим, если всё хорошо).
pub fn reload(announce: bool) {
    let Some(path) = config_path() else { return };
    let stamp = modified(&path);
    LOADED.with(|l| l.set(stamp));
    // `None`: ошибка, остаётся конфиг прошлого удачного чтения (до него — по умолчанию).
    let (config, problem) = match std::fs::read_to_string(&path) {
        Ok(text) => match config::parse(&text) {
            Ok(config) => (Some(config), None),
            Err(error) => (None, Some(error.to_string())),
        },
        Err(_) if stamp.is_none() => (Some(Config::default()), None),
        Err(error) => (None, Some(format!("файл не прочитан: {error}"))),
    };
    let sync_lamp = with(|app| {
        if let Some(config) = config {
            app.engine.set_table(config.table.clone());
            app.config = config;
        }
        app.config.toggle.vk == u32::from(VK_SCROLL) && input::scroll_lock_on() != app.enabled
    });
    if sync_lamp == Some(true) {
        input::tap_scroll_lock();
    }
    match problem {
        Some(reason) => tray::balloon("Конфиг не прочитан", &reason),
        None if announce && stamp.is_some() => tray::balloon("Настройки применены", "Конфиг перечитан"),
        None => {}
    }
}
