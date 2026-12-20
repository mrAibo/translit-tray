#![cfg_attr(windows, windows_subsystem = "windows")]

// dead_code снять, когда слой Windows начнёт использовать модули.
#[cfg_attr(not(test), allow(dead_code))]
mod config;
#[cfg_attr(not(test), allow(dead_code))]
mod engine;

fn main() {}
