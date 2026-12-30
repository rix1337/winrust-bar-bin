//! Bar Bin: a Recycle Bin for the WinRust bar and the Windows tray.
#![windows_subsystem = "windows"]
#![cfg_attr(not(windows), allow(dead_code))]

mod config;
mod draw;
mod level;
mod text;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod icons;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod recycle;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Bar Bin runs on Windows.");
}
