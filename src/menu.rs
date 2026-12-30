//! The tray menu: open the bin, empty it, or Windows' own tools for cleaning up and optimizing drives. `show` returns the row that was picked.
use crate::{icons, win::*};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    UI::WindowsAndMessaging::*,
};

pub const OPEN: u32 = 1;
pub const EMPTY: u32 = 2;
pub const OPTIMIZE: u32 = 4;
pub const CLEAN: u32 = 5;
/// Not in the menu: the panel, from `--show`.
pub const PEEK: u32 = 3;
/// Not in the menu either: what `--quit` sends to the running copy, which may be version 1.0.0. So the number stays.
pub const EXIT: u32 = 15;

/// Popup menus follow Windows' dark mode only when a program asks: uxtheme's unnamed export 135, from Windows 10 1809 on.
pub fn allow_dark() {
    unsafe {
        let ux = LoadLibraryExW(wide("uxtheme.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if ux.is_null() || crate::app::windows_build() < 17763 {
            return;
        }
        if let Some(f) = GetProcAddress(ux, 135 as *const u8) {
            let f: extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            f(1);
        }
    }
}

/// Shows the menu at a screen position and waits for a choice; 0 when it was dismissed.
pub fn show(h: HWND, [open, empty, clean, optimize]: &[String; 4], can_empty: bool, x: i32, y: i32) -> u32 {
    icons::menus();
    unsafe {
        let m = CreatePopupMenu();
        AppendMenuW(m, MF_STRING, OPEN as usize, wide(&open.replace('&', "&&")).as_ptr());
        AppendMenuW(m, MF_STRING | if can_empty { 0 } else { MF_GRAYED }, EMPTY as usize, wide(&empty.replace('&', "&&")).as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, CLEAN as usize, wide(&clean.replace('&', "&&")).as_ptr());
        AppendMenuW(m, MF_STRING, OPTIMIZE as usize, wide(&optimize.replace('&', "&&")).as_ptr());
        SetMenuDefaultItem(m, OPEN, 0);
        SetForegroundWindow(h); // or the menu stays open when the user clicks elsewhere
        let right = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
        let id = TrackPopupMenuEx(m, right | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY, x, y, h, null());
        PostMessageW(h, WM_NULL, 0, 0);
        DestroyMenu(m);
        id as u32
    }
}
