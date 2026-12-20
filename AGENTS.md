<!-- autopilot:start -->
# Translit Tray

Трей-программа для Windows (Rust): живой транслит translit.ru → кириллица в любом окне, Scroll Lock.

## Команды

| Команда | Что делает |
|---------|------------|
| `cargo build --release` | Собрать один exe |
| `cargo run --release` | Запустить |
| `cargo clippy --all-targets -- -D warnings && cargo test` | Линтер и тесты |

## Как здесь работает Autopilot

Сборка ведётся навыком `/shopfloor`. Требования, спецификация и таски — в `.autopilot/`.
Требование из `manifest.md` может снять только пользователь.
<!-- autopilot:end -->
