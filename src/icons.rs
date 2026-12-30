//! Icons for the tray and their previews for the menu.
use crate::{config::Config, draw::{self, Look}, level::Level, win::*};
use std::{ffi::c_void, ptr::null_mut};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    System::Registry::HKEY_CURRENT_USER,
    UI::{HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi}, WindowsAndMessaging::*},
};

/// The edge of a tray icon in pixels.
pub fn tray_size() -> i32 {
    unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).max(16) }
}

fn theme_light(name: &str) -> bool {
    reg_dword(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", name) == Some(1)
}

/// The bar is light (Windows' setting for the taskbar).
pub fn bar_is_light() -> bool { theme_light("SystemUsesLightTheme") }

/// Menus are light (Windows' setting for programs).
fn menus_are_light() -> bool { theme_light("AppsUseLightTheme") }

/// A 32-bit bitmap, top row first, and its pixels.
unsafe fn bitmap(size: i32) -> Option<(HBITMAP, *mut u32)> {
    let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..Default::default() };
    let bi = BITMAPINFO { bmiHeader: head, ..Default::default() };
    let mut bits: *mut c_void = null_mut();
    let b = unsafe { CreateDIBSection(null_mut(), &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
    (!b.is_null() && !bits.is_null()).then_some((b, bits.cast()))
}

fn builtin(size: i32, level: Level, look: Look) -> HICON {
    unsafe {
        let Some((color, bits)) = bitmap(size) else { return null_mut() };
        let px = draw::render(size, level, look);
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits, px.len());
        // the mask is not used for an icon with an alpha channel, but it has to be there
        let mask = CreateBitmap(size, size, 1, 1, vec![0u8; ((size + 15) / 16 * 2 * size) as usize].as_ptr().cast());
        let icon = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        DeleteObject(mask);
        DeleteObject(color);
        icon
    }
}

fn look(c: &Config, light_bar: bool) -> Look {
    if c.color { Look::Color { light_bar } } else { Look::Mono { light_bar } }
}

/// The icon for a level: the user's file, or the built-in one when there is none or it cannot be read. The caller destroys it.
pub fn icon(c: &Config, level: Level, size: i32, light: bool) -> HICON {
    let file = &c.icons[level as usize];
    if !file.is_empty() {
        let h = unsafe { LoadImageW(null_mut(), wide(file).as_ptr(), IMAGE_ICON, size, size, LR_LOADFROMFILE) };
        if !h.is_null() {
            return h;
        }
    }
    builtin(size, level, look(c, light))
}

/// The same icon as a menu picture (premultiplied alpha). The caller deletes it after the menu.
pub fn preview(c: &Config, level: Level) -> HBITMAP {
    let size = tray_size();
    unsafe {
        let icon = icon(c, level, size, menus_are_light());
        if icon.is_null() {
            return null_mut();
        }
        let made = bitmap(size);
        if let Some((bmp, bits)) = made {
            let dc = CreateCompatibleDC(null_mut());
            let old = SelectObject(dc, bmp);
            DrawIconEx(dc, 0, 0, icon, size, size, 0, null_mut(), DI_NORMAL);
            GdiFlush();
            SelectObject(dc, old);
            DeleteDC(dc);
            // an old icon without an alpha channel leaves it at 0, which the menu would show as nothing
            let px = std::slice::from_raw_parts_mut(bits, (size * size) as usize);
            if px.iter().all(|p| p >> 24 == 0) {
                px.iter_mut().filter(|p| **p != 0).for_each(|p| *p |= 0xFF00_0000);
            }
        }
        DestroyIcon(icon);
        made.map_or(null_mut(), |(b, _)| b)
    }
}
