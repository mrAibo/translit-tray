#![cfg_attr(windows, windows_subsystem = "windows")]

// parse, convert, set_table пока не вызываются: их подключает таск конфига и буфера обмена, тогда allow снять.
#[cfg_attr(not(test), allow(dead_code))]
mod config;
#[cfg_attr(not(test), allow(dead_code))]
mod engine;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    std::process::exit(win::run());
}

#[cfg(not(windows))]
fn main() {}
