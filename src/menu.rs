//! The tray menu. Every row has a number; `show` returns the one that was picked.
use crate::{app::App, config::ICON_KEYS, icons, level, setup, win::*};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{DeleteObject, HBITMAP},
    System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    UI::WindowsAndMessaging::*,
};

pub const OPEN: u32 = 1;
pub const EMPTY: u32 = 2;
pub const DOUBLE_OPENS: u32 = 3;
pub const DOUBLE_EMPTIES: u32 = 4;
pub const CONFIRM: u32 = 5;
pub const PROGRESS: u32 = 6;
pub const SOUND: u32 = 7;
pub const STARTUP: u32 = 8;
pub const SEARCH: u32 = 9;
pub const SETTINGS: u32 = 10;
pub const THEME: u32 = 11;
pub const LOOK_AUTO: u32 = 12;
pub const LOOK_COLOR: u32 = 13;
pub const ABOUT: u32 = 14;
pub const EXIT: u32 = 15;
pub const ICON: u32 = 100; // + index in level::ALL
pub const EVERY: u32 = 200; // + index in SPEEDS
pub const FULL: u32 = 300; // + index in SIZES

pub const SPEEDS: [u32; 7] = [1, 2, 5, 10, 15, 30, 60];
pub const SIZES: [u64; 7] = [0, 512, 1024, 5120, 10240, 25600, 51200]; // MB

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

struct Menu(HMENU);

impl Menu {
    fn new() -> Self { Self(unsafe { CreatePopupMenu() }) }

    fn row(&self, id: u32, text: &str, checked: bool, enabled: bool) {
        let f = MF_STRING | if checked { MF_CHECKED } else { 0 } | if enabled { 0 } else { MF_GRAYED };
        unsafe { AppendMenuW(self.0, f, id as usize, wide(&text.replace('&', "&&")).as_ptr()) };
    }

    fn radio(&self, id: u32, text: &str, on: bool) {
        self.row(id, text, false, true);
        if on {
            unsafe { CheckMenuRadioItem(self.0, id, id, id, MF_BYCOMMAND) };
        }
    }

    fn sub(&self, text: &str, m: Menu) {
        unsafe { AppendMenuW(self.0, MF_POPUP, m.0 as usize, wide(&text.replace('&', "&&")).as_ptr()) };
    }

    fn line(&self) {
        unsafe { AppendMenuW(self.0, MF_SEPARATOR, 0, null()) };
    }

    fn picture(&self, id: u32, b: HBITMAP) {
        let i = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_BITMAP, hbmpItem: b, ..Default::default() };
        unsafe { SetMenuItemInfoW(self.0, id, 0, &i) };
    }
}

/// Shows the menu at a screen position and waits for a choice; 0 when it was dismissed.
pub fn show(h: HWND, a: &App, x: i32, y: i32) -> u32 {
    let c = &a.config;
    let t = |k: &str| a.text(k, &[]);
    let main = Menu::new();
    main.row(OPEN, &t("Open"), false, true);
    main.row(EMPTY, &t("Empty"), false, a.state.items > 0 && !a.emptying);
    unsafe { SetMenuDefaultItem(main.0, if c.double_empties { EMPTY } else { OPEN }, 0) };
    main.line();

    let conf = Menu::new();
    let double = Menu::new();
    double.radio(DOUBLE_OPENS, &t("DoubleOpens"), !c.double_empties);
    double.radio(DOUBLE_EMPTIES, &t("DoubleEmpties"), c.double_empties);
    conf.sub(&t("DoubleClick"), double);
    conf.row(CONFIRM, &t("Confirm"), c.confirm, true);
    conf.row(PROGRESS, &t("Progress"), c.progress, true);
    conf.row(SOUND, &t("Sound"), c.sound, true);
    conf.line();
    let every = Menu::new();
    for (i, s) in SPEEDS.iter().enumerate() {
        every.radio(EVERY + i as u32, &a.text("Seconds", &[&s.to_string()]), c.every == *s);
    }
    conf.sub(&t("Update"), every);
    let full = Menu::new();
    for (i, mb) in SIZES.iter().enumerate() {
        full.radio(FULL + i as u32, &if *mb == 0 { t("FullAuto") } else { level::size(mb << 20) }, c.full_mb == *mb);
    }
    conf.sub(&t("FullAt"), full);
    conf.line();
    conf.row(STARTUP, &t("Startup"), setup::starts_with_windows(), true);
    if setup::has_winrust() {
        conf.row(SEARCH, &t("Search"), setup::has_commands(), true);
    }
    conf.row(SETTINGS, &t("Settings"), false, true);
    main.sub(&t("Configure"), conf);

    let ground = icons::menus();
    let ic = Menu::new();
    let mut pictures = Vec::new();
    for (i, l) in level::ALL.into_iter().enumerate() {
        let name = match i { 0 => t("IconEmpty"), 4 => t("IconFull"), _ => format!("{} %", ICON_KEYS[i]) };
        let b = icons::preview(c, l, ground);
        ic.row(ICON + i as u32, &format!("{name}…"), false, true);
        ic.picture(ICON + i as u32, b);
        pictures.push(b);
    }
    ic.line();
    ic.row(THEME, &t("Theme"), false, true);
    let own = c.icons.iter().any(|i| !i.is_empty());
    ic.radio(LOOK_AUTO, &t("LookAuto"), !own && !c.color);
    ic.radio(LOOK_COLOR, &t("LookColor"), !own && c.color);
    main.sub(&t("Icons"), ic);
    main.line();
    main.row(ABOUT, &t("About"), false, true);
    main.row(EXIT, &t("Exit"), false, true);

    unsafe {
        SetForegroundWindow(h); // or the menu stays open when the user clicks elsewhere
        let right = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
        let id = TrackPopupMenuEx(main.0, right | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY, x, y, h, null());
        PostMessageW(h, WM_NULL, 0, 0);
        DestroyMenu(main.0); // and its submenus
        for b in pictures {
            if !b.is_null() { DeleteObject(b); }
        }
        id as u32
    }
}
