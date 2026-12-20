# Интерфейсы и границы

## Правила проекта
- Rust 2021, стабильный toolchain. Зависимость одна: `windows-sys` в `[target.'cfg(windows)'.dependencies]`, только нужные features.
- `src/engine.rs` и `src/config.rs` не импортируют ничего из `windows-sys`/`std::os::windows` и не читают файлы/окружение: чистые функции.
- Ничего, что набрал пользователь, не пишется на диск, в лог, в stdout/stderr, не отправляется в сеть. Ни `println!`, ни `eprintln!`, ни `dbg!` с введёнными символами.
- Хук-коллбеки не делают файлового ввода-вывода, не ждут, не вызывают `Sleep`, не аллоцируют больше нескольких байт на нажатие.
- Код простой и читаемый, без обфускации; комментарии объясняют «почему».
- Релизный профиль: `lto`, `codegen-units = 1`, `strip`, `panic = "abort"`; `#![windows_subsystem = "windows"]` для Windows.
- Линтер: `cargo clippy --all-targets -- -D warnings` чисто; `cargo test` зелёный.

## Границы, решённые в спецификации

### engine (`src/engine.rs`, чистый)
Владеет: таблицей замен, историей единиц текущего слова, правилами регистра.
Открывает:
```rust
pub const DEFAULT_ENTRIES: &[(&str, &str)]; // латиница → кириллица, единственный источник таблицы
pub struct Table;            // Table::default() = translit.ru; Table::from_entries(impl IntoIterator<Item=(String,String)>) -> Table
pub struct Edit { pub erase: usize, pub text: String }   // стереть erase символов, напечатать text
pub enum Feed { Pass, Edit(Edit) }                       // Pass: клавишу не перехватывать (буфер сброшен)
pub struct Engine;
impl Engine {
    pub fn new(table: Table) -> Self;
    pub fn set_table(&mut self, table: Table);           // сбрасывает историю
    pub fn feed(&mut self, c: char) -> Feed;
    pub fn backspace(&mut self) -> Option<Edit>;         // None: история пуста — настоящий Backspace пропустить
    pub fn reset(&mut self);
}
pub fn convert(table: &Table, text: &str) -> String;    // для режима «выделенное»
```
Скрывает: структуру истории, нормализацию регистра.

### config (`src/config.rs`, чистый)
Владеет: форматом файла, разбором горячих клавиш, текстом конфига по умолчанию.
```rust
pub struct Hotkey { pub vk: u32, pub ctrl: bool, pub shift: bool, pub alt: bool, pub win: bool }
pub struct Config { pub toggle: Hotkey, pub convert: Hotkey, pub table: Table }
pub struct ConfigError { pub line: usize, pub message: String }   // Display: «строка N: …»
impl Config { pub fn default() -> Config }                         // Scroll Lock / Shift+Scroll Lock / таблица по умолчанию
pub fn parse(text: &str) -> Result<Config, ConfigError>
pub fn parse_hotkey(s: &str) -> Result<Hotkey, String>             // «Shift+ScrollLock», «F9», «Ctrl+Alt+T»
pub fn default_config_text() -> String                              // собирается из DEFAULT_ENTRIES
```
Скрывает: разбор строк, имена клавиш → VK.

### win (`src/win/*`, только Windows)
Модули: `app` (состояние, цикл сообщений, перечтение конфига), `hook` (WH_KEYBOARD_LL + WH_MOUSE_LL), `input` (SendInput, метка, лампочка), `tray` (окно, иконки, меню, уведомления), `clipboard` (снимок/восстановление, convert выделенного), `autostart` (HKCU\Run), `single` (мьютекс).
Швы: `win::run() -> i32` вызывается из `main`. Остальное — внутреннее.

## Швы для тестов
- `engine`, `config` — обычные юнит-тесты (`#[cfg(test)]`), запускаются везде.
- Слой Windows — вручную и скриптом PowerShell на этой машине (Блокнот); автотестов нет.

## Команды-генераторы
Нет.

## Проверка
Установка: не нужна (`cargo` скачает зависимость). Запуск: `cargo run --release`. Один тест: `cargo test <имя>`.
Полная проверка: `cargo clippy --all-targets -- -D warnings && cargo test`
Не трогать: `.autopilot/`, `.claude/`, `AGENTS.md`.
