//! The hidden window behind the tray icon, and what a click on it does.
use crate::{config::{self, Config}, icons, level, menu, panel, recycle::{self, State, Watch}, setup, text::{self, Lang}, win::*};
use std::{cell::{Cell, RefCell}, path::{Path, PathBuf}, ptr::{null, null_mut}, sync::mpsc::{Sender, channel}, time::SystemTime};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Registry::HKEY_LOCAL_MACHINE, SystemInformation::GetTickCount},
    UI::{Input::KeyboardAndMouse::GetDoubleClickTime, Shell::*, WindowsAndMessaging::*},
};

const CLASS: &str = "BarBinTray";
const ID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 1;
const WM_STATE: u32 = WM_APP + 2; // from the watching thread, lparam: Box<State>
const WM_EMPTIED: u32 = WM_APP + 3; // from the emptying thread
pub const WM_DO: u32 = WM_APP + 4; // from a second copy of the program, wparam: a number from `menu`
const NIN_KEYSELECT: u32 = WM_USER + 1;

pub struct App {
    pub config: Config,
    pub state: State,
    pub emptying: bool,
    lang: Lang,
    file: PathBuf,
    saved: Option<SystemTime>, // the settings file as last read
    icon: HICON,
    shown: Option<(level::Level, icons::Ground, i32)>, // level, bar, size of `icon`
    watcher: Sender<Watch>,
}

thread_local! {
    static DOUBLE: Cell<u32> = const { Cell::new(0) }; // when the last double click was
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// `None` as well when the app is in use further up the stack: while Shell_NotifyIcon waits for the bar, Windows delivers
/// messages sent by others (a changed setting, a new taskbar) to this thread. The next look at the bin catches up.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

pub fn windows_build() -> u32 {
    let mut b = [0u16; 16];
    let mut n = size_of_val(&b) as u32;
    unsafe {
        use windows_sys::Win32::System::Registry::{RRF_RT_REG_SZ, RegGetValueW};
        RegGetValueW(HKEY_LOCAL_MACHINE, wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").as_ptr(), wide("CurrentBuildNumber").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr().cast(), &mut n);
    }
    from_wide(&b).parse().unwrap_or(0)
}

fn modified(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl App {
    pub fn text(&self, key: &str, args: &[&str]) -> String {
        text::text(&self.config.texts, self.lang, key, args)
    }

    fn save(&mut self) -> Result<(), String> {
        let texts = text::defaults(self.lang);
        let texts: Vec<_> = texts.iter().map(|(k, v)| (*k, v.as_str())).collect();
        _ = self.file.parent().map(std::fs::create_dir_all);
        let r = std::fs::write(&self.file, config::write(&self.config, &texts));
        self.saved = modified(&self.file);
        r.map_err(|e| self.text("NotSaved", &[&format!("{}\n{e}", self.file.display())]))
    }

    /// Reads the settings file again when somebody else changed it.
    fn reload(&mut self) {
        let now = modified(&self.file);
        if now != self.saved && let Ok(t) = std::fs::read_to_string(&self.file) {
            self.saved = now;
            self.config = config::parse(&t);
            self.shown = None;
            self.look_now();
        }
    }

    fn look_now(&self) {
        _ = self.watcher.send(Watch { every: self.config.every, full_mb: self.config.full_mb });
    }

    fn tip(&self) -> String {
        let s = self.state;
        let (size, percent) = (level::size(s.bytes), s.percent.to_string());
        match s.items {
            0 => self.text("TipEmpty", &[]),
            1 => self.text("TipOne", &[&size, &percent]),
            n => self.text("Tip", &[&n.to_string(), &size, &percent]),
        }
    }

    /// Tells whether that is something new.
    unsafe fn show_state(&mut self, h: HWND, s: State) -> bool {
        let new = std::mem::replace(&mut self.state, s) != s;
        unsafe { self.show(h, false) };
        new
    }

    /// Puts the icon and its tooltip in the tray. A tray that does not know the icon yet (sign-in, a restarted bar) gets it anew.
    unsafe fn show(&mut self, h: HWND, new: bool) {
        let want = (level::level(self.state.percent), icons::bar(), icons::tray_size());
        if self.shown != Some(want) {
            let icon = icons::icon(&self.config, want.0, want.2, want.1);
            if !icon.is_null() {
                let old = std::mem::replace(&mut self.icon, icon);
                self.shown = Some(want);
                if !old.is_null() { unsafe { DestroyIcon(old) }; }
            }
        }
        let mut n = notify(h);
        (n.uFlags, n.uCallbackMessage, n.hIcon) = (NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP, WM_TRAY, self.icon);
        let room = n.szTip.len() - 1;
        for (d, s) in n.szTip.iter_mut().zip(self.tip().encode_utf16().take(room)) { *d = s; }
        unsafe {
            if (new || Shell_NotifyIconW(NIM_MODIFY, &n) == 0) && Shell_NotifyIconW(NIM_ADD, &n) != 0 {
                n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                Shell_NotifyIconW(NIM_SETVERSION, &n);
            }
        }
    }
}

fn notify(h: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: ID, ..Default::default() }
}

unsafe fn empty(h: HWND) {
    let Some(Some(c)) = with(|a| (!std::mem::replace(&mut a.emptying, true)).then(|| a.config.clone())) else { return };
    unsafe { SetForegroundWindow(h) }; // Windows' question comes to the front with it
    let w = h as usize;
    std::thread::spawn(move || unsafe {
        recycle::empty(w as HWND, &c);
        PostMessageW(w as HWND, WM_EMPTIED, 0, 0);
    });
}

/// A tray message's place on the screen.
fn point(w: WPARAM) -> POINT { POINT { x: w as i16 as i32, y: (w >> 16) as i16 as i32 } }

/// Shows the panel, or closes it.
unsafe fn peek(h: HWND, at: Option<POINT>) {
    if let Some((state, texts, lang)) = with(|a| (a.state, a.config.texts.clone(), a.lang)) { unsafe { panel::toggle(h, at, state, texts, lang) } }
}

unsafe fn peek_again(h: HWND) {
    if let Some(state) = with(|a| a.state) { panel::refresh(h, state) }
}

unsafe fn command(h: HWND, id: u32) {
    unsafe {
        match id {
            menu::OPEN => recycle::open_bin(),
            menu::EMPTY => empty(h),
            // for the Windows drive, and as admin: only then does it list old updates and other leftovers of Windows
            menu::CLEAN => { open_as_admin("cleanmgr.exe", Some(&format!("/d {}", std::env::var("SystemDrive").unwrap_or("C:".into())))); }
            menu::OPTIMIZE => { open("dfrgui.exe", None); }
            menu::EXIT => { DestroyWindow(h); }
            _ => {}
        }
    }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    thread_local! { static CREATED: u32 = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }; }
    unsafe {
        match m {
            WM_TRAY => match l as u32 & 0xFFFF {
                // One click shows what is in the bin. Windows sends another button-up after a double click, the WinRust bar does not.
                WM_LBUTTONUP => if GetTickCount().wrapping_sub(DOUBLE.get()) > GetDoubleClickTime() {
                    peek(h, Some(point(w)));
                },
                WM_LBUTTONDBLCLK => {
                    panel::hide();
                    DOUBLE.set(GetTickCount());
                    command(h, menu::EMPTY);
                }
                NIN_KEYSELECT => peek(h, Some(point(w))),
                WM_CONTEXTMENU => {
                    let POINT { x, y } = point(w);
                    panel::hide(); // the menu would open behind it
                    // the menu runs its own message loop, which needs the app too: it gets only what it shows
                    let Some((texts, can)) = with(|a| (["Open", "Empty", "Clean", "Optimize"].map(|k| a.text(k, &[])), a.state.items > 0 && !a.emptying)) else { return 0 };
                    let id = menu::show(h, &texts, can, x, y);
                    command(h, id);
                }
                _ => {}
            },
            WM_STATE => {
                let s = *Box::from_raw(l as *mut State);
                let new = with(|a| {
                    a.reload();
                    a.show_state(h, s)
                });
                if new == Some(true) && panel::open() { peek_again(h) }
            }
            WM_EMPTIED => { with(|a| { a.emptying = false; a.look_now() }); }
            WM_DO if w as u32 == menu::PEEK => peek(h, None),
            WM_DO => command(h, w as u32),
            WM_SETTINGCHANGE | WM_DISPLAYCHANGE => { with(|a| a.show(h, false)); }
            WM_DESTROY => {
                Shell_NotifyIconW(NIM_DELETE, &notify(h));
                PostQuitMessage(0);
            }
            _ if m == winrust_common::style::msg() => {
                winrust_common::style::reload();
                panel::redraw();
                with(|a| a.show(h, false));
            }
            _ if m == CREATED.with(|c| *c) && m != 0 => { with(|a| a.show(h, true)); }
            _ => return DefWindowProcW(h, m, w, l),
        }
        0
    }
}

pub fn run() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let has = |a: &str| args.iter().any(|x| x.eq_ignore_ascii_case(a));
    unsafe {
        let running = FindWindowW(wide(CLASS).as_ptr(), null());
        if has("--uninstall") {
            if !running.is_null() { PostMessageW(running, WM_DO, menu::EXIT as usize, 0); }
            setup::set_start_with_windows(false);
            setup::set_commands(false);
            return;
        }
        let id = if has("--open") { menu::OPEN } else if has("--empty") { menu::EMPTY } else if has("--quit") { menu::EXIT } else if has("--show") { menu::PEEK } else { 0 };
        if !running.is_null() {
            if id != 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(running, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(running, WM_DO, id as usize, 0);
            }
            return;
        }
        let file = setup::settings_file();
        let first = !file.is_file();
        let config = std::fs::read_to_string(&file).map(|t| config::parse(&t)).unwrap_or_default();
        match id {
            menu::OPEN => return recycle::open_bin(),
            menu::EMPTY => { recycle::empty(null_mut(), &config); return }
            menu::EXIT => return,
            _ => {}
        }
        if setup::started_again_as_user(&args) { return; }

        let class = wide(CLASS);
        let inst = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class.as_ptr(), hIcon: LoadIconW(inst, std::ptr::without_provenance(1)), ..Default::default() });
        // a normal hidden window: a message-only one would miss TaskbarCreated
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), wide("Bar Bin").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
        if h.is_null() {
            return;
        }
        let (tx, rx) = channel();
        let watch = Watch { every: config.every, full_mb: config.full_mb };
        let state = recycle::look(config.full_mb).unwrap_or_default();
        let saved = modified(&file);
        APP.set(Some(App { config, state, emptying: false, lang: setup::language(), file, saved, icon: null_mut(), shown: None, watcher: tx }));
        with(|a| a.show(h, true));
        let win = h as usize;
        std::thread::spawn(move || recycle::watch(win, WM_STATE, watch, rx));
        setup::refresh();
        if first {
            // the file is there from now on, so this is asked once
            if let Some(Err(e)) = with(App::save) { say(h, &e, MB_ICONWARNING); }
            let q = with(|a| a.text("Welcome", &[])).unwrap_or_default();
            if !has("--quiet") && say(h, &q, MB_YESNO | MB_ICONQUESTION) == IDYES {
                setup::set_start_with_windows(true);
                if setup::has_winrust() { setup::set_commands(true); }
            }
        }
        if id == menu::PEEK { peek(h, None) }
        let mut m = MSG::default();
        loop {
            match GetMessageW(&mut m, null_mut(), 0, 0) {
                0 => break,
                -1 => continue, // a UAC prompt can fail one call
                _ => { TranslateMessage(&m); DispatchMessageW(&m); }
            }
        }
    }
}
