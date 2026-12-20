#![cfg_attr(windows, windows_subsystem = "windows")]

mod config;
mod engine;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    std::process::exit(win::run());
}

#[cfg(not(windows))]
fn main() {}
