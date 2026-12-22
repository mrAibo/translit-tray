<!-- autopilot:start -->
# Translit Tray

Трей-программа для Windows (Rust): живой транслит translit.ru → кириллица в любом окне, Scroll Lock.

## Команды

| Команда | Что делает |
|---------|------------|
| `cargo build --release` | Собрать один exe |
| `cargo run --release` | Запустить |
| `powershell -ExecutionPolicy Bypass -File scripts\install.ps1` | Собрать, поставить в `%LOCALAPPDATA%\Programs`, запустить |
| `cargo clippy --all-targets -- -D warnings && cargo test` | Линтер и тесты |

## Как здесь работает Autopilot

Сборка ведётся навыком `/shopfloor`. Требования, спецификация и таски — в `.autopilot/`.
Требование из `manifest.md` может снять только пользователь.
## Устройство и ловушки

- Движок (`src/engine.rs`) и конфиг (`src/config.rs`) чистые, без Win32 — тесты идут на любой ОС. Слой Windows — `src/win/`; ввод пользователя нигде не пишется (ни диск, ни лог, ни сеть).
- `Feed::Edit{erase:0,text:""}` для `+` значит «клавишу проглотить», а не «ничего не делать».
- Свои нажатия хук отличает только по метке в `dwExtraInfo` (`input::MARK`), не по `LLKHF_INJECTED` — иначе теряется ввод из RDP.
- В хуке нет файлов, `Sleep` и ожиданий; тяжёлое (буфер обмена, конфиг) — через `PostMessage` в цикле окна. Запись `config.ini` — только из меню/таймера.
- Пока запущен `target\release\translit-tray.exe`, `cargo build --release` падает (файл занят): работать с копией из `scripts/install.ps1`.
- Конвертация выделенного идёт в своём потоке (`app::BUSY`): поток хуков ждать не должен, иначе Windows снимет хук. В потоке конвертации нет доступа к `app::with` (там `thread_local`).
- Модификаторы спрашиваем у системы (`Mods::from_system`), своего учёта нет: после Win+L он залипал.
- В браузерах и Excel перед стиранием печатается U+202F (`input::FILLER`), иначе Backspace съедает подсказку автодополнения.
- Клик по трею забирает фокус: действия над окном пользователя — после `focus::restore`.
- Раскладки немецкая и английская (США) обязаны работать обе: тест `german_and_english_layouts`.
- Автоповтор клавиши фильтрует `hook::Held`; без него удержание Scroll Lock рассинхронизирует лампочку и иконку.
- Автотестов слоя Windows нет: ручная проверка по `docs/manual-checklist.md`, дымовая — `scripts/smoke.ps1` (перезаписывает буфер обмена).
- Что не доделано и что решено: `.autopilot/PROGRESS.md`; почему так: `docs/adr/`.
<!-- autopilot:end -->
