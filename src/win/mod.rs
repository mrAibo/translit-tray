//! Слой Windows: хук, ввод, трей, автозапуск. Всё работает в одном потоке сообщений, кроме конвертации выделенного.
//! Ничего из набранного не пишется на диск, в лог и в сеть: ни в хуке, ни в наборе символов нет ни записи в файлы, ни сокетов, ни println!.

mod app;
mod autostart;
mod clipboard;
mod focus;
mod hook;
mod input;
mod measure;
mod single;
mod tray;

pub use app::run;

/// Строка в UTF-16 с нулём в конце, как ждёт Win32.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
