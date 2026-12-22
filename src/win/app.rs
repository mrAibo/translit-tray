//! Состояние программы и цикл сообщений. Всё в одном потоке, поэтому `thread_local`, а не замки.

use super::{autostart, clipboard, focus, hook, hook::Keys, input, measure, single, tray, wide};
use crate::config::{self, Config, PRESETS};
use crate::engine::Engine;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};
use windows_sys::w;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_SCROLL;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostQuitMessage, TranslateMessage, MSG, SW_SHOWNORMAL, WM_APP,
};

/// Хук просит окно выполнить «Конвертировать выделенное» (тяжёлое — не в хуке).
pub const WM_CONVERT: u32 = WM_APP + 1;
/// Режим изменился в хуке: окно перерисует иконку и поставит или снимет хук мыши.
pub const WM_MODE: u32 = WM_APP + 2;

pub struct App {
    pub config: Config,
    pub engine: Engine,
    /// Режим транслита: наше булево, лампочка Scroll Lock лишь его отражает.
    pub enabled: bool,
    pub keys: Keys,
}

/// Идёт конвертация выделенного (в своём потоке): повторное нажатие игнорируется.
static BUSY: AtomicBool = AtomicBool::new(false);

/// После меню трея фокусу нужно время вернуться в окно пользователя.
const FOCUS_SETTLE: Duration = Duration::from_millis(150);

thread_local! {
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
    if measure::requested() {
        measure::enable();
    }
    if !single::is_first() {
        tray::alert("Translit Tray уже запущен: значок «A» или «Я» возле часов, возможно, под стрелкой «^».");
        return 0;
    }
    if !tray::create(false) {
        tray::alert("Translit Tray не запустился: не удалось создать окно программы.");
        return 1;
    }
    let Some(hooks) = hook::install() else {
        tray::remove();
        tray::alert("Translit Tray не запустился: Windows не дала поставить перехват клавиатуры. Возможно, его блокирует антивирус.");
        return 1;
    };
    focus::watch();
    // На старте режим выключен, лампочка должна с ним совпадать.
    if with(|app| app.config.toggle.vk == u32::from(VK_SCROLL)) == Some(true) && input::scroll_lock_on() {
        input::tap_scroll_lock();
    }

    reload(false);

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if tray::is_help_escape(&msg) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    hook::uninstall(hooks);
    tray::remove();
    // Конвертация не закончена: дать ей вернуть буфер обмена, но не ждать зависшую программу вечно.
    for _ in 0..30 {
        if !BUSY.load(Ordering::Acquire) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    measure::report();
    0
}

pub fn enabled() -> bool {
    with(|app| app.enabled).unwrap_or(false)
}

/// Переключение из меню или щелчком по иконке. Шлёт Scroll Lock с меткой, чтобы лампочка не разошлась.
pub fn toggle() {
    let Some(uses_scroll_lock) = with(|app| {
        app.enabled = !app.enabled;
        app.engine.reset();
        app.config.toggle.vk == u32::from(VK_SCROLL)
    }) else {
        return;
    };
    on_mode();
    if uses_scroll_lock {
        input::tap_scroll_lock();
    }
}

/// Привести иконку и хук мыши в соответствие с режимом.
pub fn on_mode() {
    let on = enabled();
    tray::set_icon(on);
    hook::watch_mouse(on);
}

pub fn on_menu(id: u32) {
    match id {
        tray::ID_TOGGLE => toggle(),
        tray::ID_CONVERT => on_convert(FOCUS_SETTLE),
        tray::ID_HELP => on_help(),
        tray::ID_SETTINGS => on_open_settings(),
        tray::ID_RELOAD => on_reload_config(),
        tray::ID_AUTOSTART => {
            if !autostart::set(!autostart::is_enabled()) {
                tray::balloon("Автозапуск не изменён", "Windows не дала изменить запись в реестре");
            }
        }
        tray::ID_EXIT => unsafe { PostQuitMessage(0) },
        id if (tray::ID_PRESET..tray::ID_PRESET + PRESETS.len() as u32).contains(&id) => {
            on_preset((id - tray::ID_PRESET) as usize);
        }
        _ => {}
    }
}

/// Конвертация выделенного через буфер обмена, в своём потоке. Пока идёт, повторные просьбы игнорируются.
pub fn on_convert(delay: Duration) {
    let Some(table) = with(|app| app.config.table.clone()) else { return };
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let started = std::thread::Builder::new().spawn(move || {
        std::thread::sleep(delay);
        clipboard::convert_selection(&table);
        BUSY.store(false, Ordering::Release);
    });
    if started.is_err() {
        BUSY.store(false, Ordering::Release);
    }
}

/// `%APPDATA%\translit-tray\config.ini`; `None`, если `APPDATA` не задана.
fn config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("translit-tray").join("config.ini"))
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Справка: действующая таблица только для чтения.
fn on_help() {
    let Some(table) = with(|app| app.config.table.clone()) else { return };
    tray::show_help(&format!(
        "{}\n\n+ разделяет сочетания: s+h даёт «сх», а не «ш».\nBackspace откатывает одну латинскую букву.\n\nИзменить таблицу: меню трея, «Открыть настройки».\nTranslit Tray {}",
        crate::engine::help_text(&table),
        env!("CARGO_PKG_VERSION")
    ));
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
    // Коды до 32 — ошибка: например, для .ini не назначена программа. Блокнот есть всегда.
    let opened = unsafe { ShellExecuteW(null_mut(), w!("open"), file.as_ptr(), null(), null(), SW_SHOWNORMAL) } as usize > 32;
    let quoted = wide(&format!("\"{}\"", path.display()));
    if !opened && unsafe { ShellExecuteW(null_mut(), null(), w!("notepad.exe"), quoted.as_ptr(), null(), SW_SHOWNORMAL) } as usize <= 32 {
        tray::balloon("Настройки не открыты", &format!("Откройте файл сами: {}", path.display()));
    }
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

/// Раз в секунду: иконка на месте? файл изменился с прошлого чтения?
pub fn on_tick() {
    tray::ensure_icon();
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
        let scroll = u32::from(VK_SCROLL);
        let had_lamp = app.config.toggle.vk == scroll;
        if let Some(config) = config {
            app.engine.set_table(config.table.clone());
            app.config = config;
        }
        // Клавишу сменили со Scroll Lock на другую: лампочка больше не наша, гасим.
        let has_lamp = app.config.toggle.vk == scroll;
        (had_lamp || has_lamp) && input::scroll_lock_on() != (app.enabled && has_lamp)
    });
    if sync_lamp == Some(true) {
        input::tap_scroll_lock();
    }
    tray::set_icon(enabled()); // в подсказке иконки названа клавиша
    match problem {
        Some(reason) => tray::balloon("Конфиг не прочитан", &reason),
        None if announce && stamp.is_some() => tray::balloon("Настройки применены", "Конфиг перечитан"),
        None => {}
    }
}
