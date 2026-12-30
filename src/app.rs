//! The hidden window behind the tray icon, and what the menu rows do.
use crate::{config::{self, Config}, icons, level::{self, ALL}, menu, recycle::{self, State, Watch}, setup, text::{self, Lang}, win::*};
use std::{cell::RefCell, path::{Path, PathBuf}, ptr::{null, null_mut}, sync::mpsc::{Sender, channel}, time::SystemTime};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Registry::HKEY_LOCAL_MACHINE},
    UI::{Controls::Dialogs::*, Shell::*, WindowsAndMessaging::*},
};

const CLASS: &str = "BarBinTray";
const ID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 1;
const WM_STATE: u32 = WM_APP + 2; // from the watching thread, lparam: Box<State>
const WM_EMPTIED: u32 = WM_APP + 3; // from the emptying thread, wparam: 1 when it worked
const WM_DO: u32 = WM_APP + 4; // from a second copy of the program, wparam: a menu number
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

/// Changes a setting, saves it and shows the result.
unsafe fn change(h: HWND, f: impl FnOnce(&mut Config)) {
    let failed = with(|a| {
        f(&mut a.config);
        let r = a.save();
        a.shown = None;
        a.look_now();
        unsafe { a.show(h, false) };
        r.err()
    });
    if let Some(Some(e)) = failed {
        say(h, &e, MB_ICONWARNING);
    }
}

/// Asks for an .ico file. The dialog runs its own message loop, so the app must not be borrowed here.
unsafe fn pick_icon(h: HWND, title: &str) -> Option<String> {
    let mut path = [0u16; 1024];
    let filter = wide("Icons (*.ico)\0*.ico\0");
    let title = wide(title);
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: h,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
        ..Default::default()
    };
    (unsafe { GetOpenFileNameW(&mut o) } != 0).then(|| from_wide(&path))
}

/// Every icon of the folder the picked file is in.
fn theme(picked: &str) -> Option<[String; 5]> {
    let dir = Path::new(picked).parent()?;
    let names: Vec<String> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let found = config::theme_files(&names);
    found.iter().any(Option::is_some).then(|| found.map(|i| i.map(|i| dir.join(&names[i]).to_string_lossy().into_owned()).unwrap_or_default()))
}

unsafe fn empty(h: HWND) {
    let Some(Some(c)) = with(|a| (!std::mem::replace(&mut a.emptying, true)).then(|| a.config.clone())) else { return };
    unsafe { SetForegroundWindow(h) }; // Windows' question comes to the front with it
    let w = h as usize;
    std::thread::spawn(move || unsafe {
        let ok = recycle::empty(w as HWND, &c);
        PostMessageW(w as HWND, WM_EMPTIED, ok as usize, 0);
    });
}

unsafe fn command(h: HWND, id: u32) {
    let t = |k: &str| with(|a| a.text(k, &[])).unwrap_or_default();
    unsafe {
        match id {
            menu::OPEN => recycle::open_bin(),
            menu::EMPTY => empty(h),
            menu::DOUBLE_OPENS => change(h, |c| c.double_empties = false),
            menu::DOUBLE_EMPTIES => change(h, |c| c.double_empties = true),
            menu::CONFIRM => change(h, |c| c.confirm = !c.confirm),
            menu::PROGRESS => change(h, |c| c.progress = !c.progress),
            menu::SOUND => change(h, |c| c.sound = !c.sound),
            menu::STARTUP => setup::set_start_with_windows(!setup::starts_with_windows()),
            menu::SEARCH => setup::set_commands(!setup::has_commands()),
            menu::SETTINGS => {
                change(h, |_| ()); // the file may not be there yet
                with(|a| open("notepad.exe", Some(&format!("\"{}\"", a.file.display()))));
            }
            menu::THEME => {
                let Some(p) = pick_icon(h, &t("Theme")) else { return };
                match theme(&p) {
                    Some(i) => change(h, |c| c.icons = i),
                    None => { say(h, &t("NoTheme"), MB_ICONINFORMATION); }
                }
            }
            menu::LOOK_AUTO | menu::LOOK_COLOR => change(h, |c| (c.icons, c.color) = (Default::default(), id == menu::LOOK_COLOR)),
            menu::ABOUT => {
                say(h, concat!("Bar Bin ", env!("CARGO_PKG_VERSION"), "\n\nhttps://github.com/rix1337/winrust-bar-bin\nMIT / Apache-2.0"), MB_ICONINFORMATION);
            }
            menu::EXIT => { DestroyWindow(h); }
            _ if (menu::ICON..menu::ICON + ALL.len() as u32).contains(&id) => {
                if let Some(p) = pick_icon(h, &t("Icons")) {
                    change(h, |c| c.icons[(id - menu::ICON) as usize] = p);
                }
            }
            _ => {
                if let Some(s) = id.checked_sub(menu::FULL).and_then(|i| menu::SIZES.get(i as usize)) {
                    change(h, |c| c.full_mb = *s);
                } else if let Some(s) = id.checked_sub(menu::EVERY).and_then(|i| menu::SPEEDS.get(i as usize)) {
                    change(h, |c| c.every = *s);
                }
            }
        }
    }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    thread_local! { static CREATED: u32 = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }; }
    unsafe {
        match m {
            WM_TRAY => match l as u32 & 0xFFFF {
                WM_LBUTTONDBLCLK => {
                    let id = with(|a| if a.config.double_empties { menu::EMPTY } else { menu::OPEN });
                    command(h, id.unwrap_or(0));
                }
                WM_CONTEXTMENU | NIN_KEYSELECT => {
                    // The menu runs its own message loop, which needs the app too: it gets a copy.
                    let (x, y) = (w as u16 as i16 as i32, (w >> 16) as u16 as i16 as i32);
                    let Some(copy) = with(|a| App { config: a.config.clone(), state: a.state, emptying: a.emptying, lang: a.lang, file: PathBuf::new(), saved: None, icon: null_mut(), shown: None, watcher: a.watcher.clone() }) else { return 0 };
                    let id = menu::show(h, &copy, x, y);
                    command(h, id);
                }
                _ => {}
            },
            WM_STATE => {
                let s = *Box::from_raw(l as *mut State);
                with(|a| {
                    a.state = s;
                    a.reload();
                    a.show(h, false);
                });
            }
            WM_EMPTIED => {
                let text = with(|a| {
                    a.emptying = false;
                    a.look_now();
                    (w == 0).then(|| a.text("Failed", &[]))
                });
                if let Some(Some(t)) = text {
                    say(h, &t, MB_ICONWARNING);
                }
            }
            WM_DO => command(h, w as u32),
            WM_SETTINGCHANGE | WM_DISPLAYCHANGE => { with(|a| a.show(h, false)); }
            WM_DESTROY => {
                Shell_NotifyIconW(NIM_DELETE, &notify(h));
                PostQuitMessage(0);
            }
            _ if m == winrust_common::style::msg() => {
                winrust_common::style::reload();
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
        let id = if has("--open") { menu::OPEN } else if has("--empty") { menu::EMPTY } else if has("--quit") { menu::EXIT } else { 0 };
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
            change(h, |_| ()); // writes the file, so this is asked once
            let q = with(|a| a.text("Welcome", &[])).unwrap_or_default();
            if !has("--quiet") && say(h, &q, MB_YESNO | MB_ICONQUESTION) == IDYES {
                setup::set_start_with_windows(true);
                if setup::has_winrust() { setup::set_commands(true); }
            }
        }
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
