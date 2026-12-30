//! Small Win32 helpers: wide strings, registry values, message boxes.
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::HWND,
    System::Registry::{HKEY, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW},
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn from_wide(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())])
}

pub fn reg_dword(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut v).cast(), &mut n) };
    (r == 0).then_some(v)
}

/// A text value under HKEY_CURRENT_USER.
pub fn user_text(key: &str, name: &str) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr().cast(), &mut n) };
    (r == 0).then(|| from_wide(&b))
}

pub fn set_user_text(key: &str, name: &str, value: &str) -> bool {
    let v = wide(value);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32) == 0 }
}

pub fn delete_user_value(key: &str, name: &str) {
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr()) };
}

pub fn say(owner: HWND, text: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(owner, wide(text).as_ptr(), wide("Bar Bin").as_ptr(), flags | MB_SETFOREGROUND) }
}

/// Opens a file, folder or shell address the way a double click would. `args`: for a program.
pub fn open(target: &str, args: Option<&str>) -> bool { run(None, target, args) }

/// The same with admin rights. Windows asks for them first.
pub fn open_as_admin(target: &str, args: Option<&str>) -> bool { run(Some("runas"), target, args) }

fn run(verb: Option<&str>, target: &str, args: Option<&str>) -> bool {
    let (v, a) = (verb.map(wide), args.map(wide));
    let r = unsafe { ShellExecuteW(null_mut(), v.as_ref().map_or(null(), |v| v.as_ptr()), wide(target).as_ptr(), a.as_ref().map_or(null(), |a| a.as_ptr()), null(), SW_SHOWNORMAL) };
    r as isize > 32
}
