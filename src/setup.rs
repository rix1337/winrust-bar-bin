//! Where the settings live, starting with Windows, and the commands in WinRust's search card. All of it per user.
use crate::win::*;
use std::path::{Path, PathBuf};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "Bar Bin";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| "bar-bin.exe".into())
}

fn appdata() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default()
}

/// `bar-bin.ini` next to the program when it is there (portable), else in the user's profile.
pub fn settings_file() -> PathBuf {
    let portable = exe().with_file_name("bar-bin.ini");
    if portable.is_file() { portable } else { appdata().join(r"Bar Bin\bar-bin.ini") }
}

/// The Windows language, or the one picked in WinRust.
pub fn language() -> crate::text::Lang {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    let winrust = std::env::var_os("ProgramData").and_then(|p| std::fs::read_to_string(Path::new(&p).join(r"WinRust\lang.txt")).ok()).filter(|s| !s.trim().is_empty());
    crate::text::Lang::from_code(&winrust.unwrap_or_else(|| {
        let mut b = [0u16; 85];
        unsafe { GetUserDefaultLocaleName(b.as_mut_ptr(), b.len() as i32) };
        from_wide(&b)
    }))
}

fn quoted() -> String {
    format!("\"{}\"", exe().display())
}

pub fn starts_with_windows() -> bool {
    user_text(RUN, NAME).is_some()
}

pub fn set_start_with_windows(on: bool) {
    if on { set_user_text(RUN, NAME, &quoted()); } else { delete_user_value(RUN, NAME); }
}

fn commands_file() -> PathBuf {
    appdata().join(r"WinRust\mods\bar-bin.txt")
}

pub fn has_winrust() -> bool {
    appdata().join("WinRust").is_dir()
}

pub fn has_commands() -> bool {
    commands_file().is_file()
}

/// A WinRust command mod: rows in the search card that call this program.
pub fn set_commands(on: bool) {
    let file = commands_file();
    if !on {
        _ = std::fs::remove_file(file);
        return;
    }
    let q = quoted();
    let text = format!(
        "# name: Bar Bin\n# author: rix1337\n# github: https://github.com/rix1337/winrust-bar-bin\n# description: a Recycle Bin in the tray that shows how full it is\n\
         command Bar Bin: start = {q}\ncommand Bar Bin: open Recycle Bin = {q} --open\ncommand Bar Bin: empty Recycle Bin = {q} --empty\ncommand Bar Bin: close = {q} --quit\n"
    );
    _ = file.parent().map(std::fs::create_dir_all);
    _ = std::fs::write(file, text);
}

/// The program may have been moved since: what was switched on points to where it is now.
pub fn refresh() {
    if starts_with_windows() { set_start_with_windows(true); }
    if has_commands() { set_commands(true); }
}
