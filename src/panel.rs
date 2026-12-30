//! The small panel beside the tray icon: what is in the bin, a big button that empties it and a small one that opens it.
use crate::{app::WM_DO, contents::{self, Kind, Row}, level, look::{self, Look}, menu, recycle::{self, State}, text::{self, Lang}, win::*};
use std::{cell::RefCell, collections::BTreeMap, ptr::{null, null_mut}, sync::mpsc::channel, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL},
    System::{Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize}, LibraryLoader::GetModuleHandleW},
    UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
use winrust_common::style::mix;

const CLASS: &str = "BarBinPanel";
const WM_ROWS: u32 = WM_APP + 1; // from the reading thread, wparam: the number of the reading, lparam: Box<Vec<Shown>>

// in logical pixels
const WIDTH: i32 = 320;
const PAD: i32 = 12;
const HEAD: i32 = 46;
const ROW: i32 = 32;
const BUTTON: i32 = 40;
const LINK: i32 = 28;
const OPEN: Rect = Rect { x: PAD, y: 0, w: 84, h: BUTTON };
const EMPTY: Rect = Rect { x: PAD + 84 + 8, y: 0, w: WIDTH - 2 * PAD - 84 - 8, h: BUTTON };
const HALF: i32 = (WIDTH - 2 * PAD - 8) / 2;
const CLEAN: Rect = Rect { x: PAD, y: BUTTON + 6, w: HALF, h: LINK };
const OPTIMIZE: Rect = Rect { x: PAD + HALF + 8, ..CLEAN };

#[derive(Clone, Copy)]
struct Rect { x: i32, y: i32, w: i32, h: i32 }

impl Rect {
    fn down(self, y: i32) -> Rect { Rect { y: self.y + y, ..self } }
    fn has(self, x: i32, y: i32) -> bool { (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y) }
}

/// A row with what Windows says about its type.
struct Shown { row: Row, icon: usize, name: String }

impl Drop for Shown {
    fn drop(&mut self) { if self.icon != 0 { unsafe { DestroyIcon(self.icon as HICON) }; } }
}

#[derive(Clone, Copy, PartialEq)]
enum Hit { Open, Empty, Clean, Optimize }

struct Panel {
    window: HWND,
    tray: HWND, // gets what a button does
    at: Option<POINT>,
    state: State,
    rows: Option<Vec<Shown>>, // `None`: still reading
    reading: usize,
    texts: BTreeMap<String, String>,
    lang: Lang,
    hot: Option<Hit>,
    key: Option<Hit>,
    closed: Option<Instant>, // by a click elsewhere
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

/// `None` as well when it is in use further up the stack: Windows delivers messages from others while a call waits.
fn with<R>(f: impl FnOnce(&mut Panel) -> R) -> Option<R> {
    PANEL.with(|p| p.try_borrow_mut().ok().and_then(|mut p| p.as_mut().map(f)))
}

impl Panel {
    fn text(&self, key: &str, args: &[&str]) -> String { text::text(&self.texts, self.lang, key, args) }
    fn lines(&self) -> i32 { self.rows.as_ref().map_or(1, |r| r.len().max(1)) as i32 }
    fn buttons(&self) -> i32 { HEAD + self.lines() * ROW + 10 }
    fn height(&self) -> i32 { self.buttons() + BUTTON + 6 + LINK + 6 }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        let y0 = self.buttons();
        if OPEN.down(y0).has(x, y) { Some(Hit::Open) } else if EMPTY.down(y0).has(x, y) && self.state.items > 0 { Some(Hit::Empty) } else if CLEAN.down(y0).has(x, y) { Some(Hit::Clean) } else if OPTIMIZE.down(y0).has(x, y) { Some(Hit::Optimize) } else { None }
    }
}

pub fn open() -> bool {
    with(|p| p.window).is_some_and(|h| unsafe { IsWindowVisible(h) != 0 })
}

pub fn hide() {
    if let Some(h) = with(|p| { (p.hot, p.key) = (None, None); p.window }) { unsafe { ShowWindow(h, SW_HIDE) }; }
}

pub fn redraw() {
    if let Some(h) = with(|p| p.window) { unsafe { InvalidateRect(h, null(), 0) }; }
}

/// `at`: where the tray icon was clicked.
pub unsafe fn toggle(tray: HWND, at: Option<POINT>, state: State, texts: BTreeMap<String, String>, lang: Lang) {
    // a click on the Windows taskbar has closed it a moment ago, before it got here
    let just = with(|p| p.closed.take()).flatten().is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    if open() { return hide(); }
    if just { return; }
    unsafe {
        let window = match with(|p| p.window) { Some(h) => h, None => make() };
        if window.is_null() { return; }
        let reading = with(|p| p.reading).unwrap_or(0);
        PANEL.set(Some(Panel { window, tray, at, state, rows: None, reading, texts, lang, hot: None, key: None, closed: None }));
        read(window);
        place(window);
        ShowWindow(window, SW_SHOW);
        SetForegroundWindow(window);
        InvalidateRect(window, null(), 0);
    }
}

/// The bin has changed while the panel is open.
pub fn refresh(tray: HWND, state: State) {
    if let Some(h) = with(|p| { (p.tray, p.state) = (tray, state); p.window }) {
        read(h);
        redraw();
    }
}

/// Reads the bin on another thread. When it is quick, the panel has everything from the start.
fn read(h: HWND) {
    let Some(number) = with(|p| { p.reading += 1; p.reading }) else { return };
    let (tx, rx) = channel();
    let w = h as usize;
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0; // for the icons
        let rows: Vec<Shown> = contents::rows(recycle::list()).into_iter().map(|row| {
            let (icon, name) = about(row.kind());
            Shown { row, icon, name }
        }).collect();
        if com { CoUninitialize(); }
        let p = Box::into_raw(Box::new(rows));
        if PostMessageW(w as HWND, WM_ROWS, number, p as LPARAM) == 0 { drop(Box::from_raw(p)); }
        _ = tx.send(());
    });
    if rx.recv_timeout(Duration::from_millis(150)).is_ok() {
        let mut m = MSG::default();
        unsafe { while PeekMessageW(&mut m, h, WM_ROWS, WM_ROWS, PM_REMOVE) != 0 { DispatchMessageW(&m); } }
    }
}

/// The icon and name Windows has for a type.
unsafe fn about(k: &Kind) -> (usize, String) {
    let (name, attributes) = match k {
        Kind::Folder => ("folder".to_string(), FILE_ATTRIBUTE_DIRECTORY),
        Kind::Ext(e) if !e.is_empty() => (format!("x.{e}"), FILE_ATTRIBUTE_NORMAL),
        _ => ("x".to_string(), FILE_ATTRIBUTE_NORMAL),
    };
    let mut i = SHFILEINFOW::default();
    unsafe { SHGetFileInfoW(wide(&name).as_ptr(), attributes, &mut i, size_of::<SHFILEINFOW>() as u32, SHGFI_USEFILEATTRIBUTES | SHGFI_ICON | SHGFI_SMALLICON | SHGFI_TYPENAME) };
    (i.hIcon as usize, { let t = i.szTypeName; from_wide(&t) })
}

unsafe fn make() -> HWND {
    unsafe {
        let class = wide(CLASS);
        let inst = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { style: CS_DROPSHADOW, lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..Default::default() });
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class.as_ptr(), wide("Bar Bin").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null())
    }
}

/// Beside the tray icon, or in the corner of the work area. The edge at the bar stays when the height changes.
unsafe fn place(h: HWND) {
    let Some((height, anchor)) = with(|p| (p.height(), p.at)) else { return };
    unsafe {
        let m = MonitorFromPoint(anchor.unwrap_or_default(), if anchor.is_some() { MONITOR_DEFAULTTONEAREST } else { MONITOR_DEFAULTTOPRIMARY });
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(m, &mut i);
        let (mut dpi, mut y) = (96, 96);
        GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut y);
        let px = |v: i32| v * dpi as i32 / 96;
        let (w, tall, gap, r) = (px(WIDTH), px(height), px(10), i.rcWork);
        let at = anchor.unwrap_or(POINT { x: r.right, y: r.bottom });
        let top = at.y < (i.rcMonitor.top + i.rcMonitor.bottom) / 2;
        // a bar that hides does not take from the work area: stay clear of the icon
        let y = if top { r.top.max(at.y.min(r.top + px(60)) + if at.y > r.top { px(16) } else { 0 }) + gap } else { r.bottom.min(if at.y < r.bottom { at.y - px(16) } else { r.bottom }) - gap - tall };
        let x = (at.x - w / 2).min(r.right - gap - w).max(r.left + gap);
        SetWindowPos(h, HWND_TOPMOST, x, y.max(r.top + gap), w, tall, SWP_NOACTIVATE);
        let l = look::now();
        for (attribute, value) in [(33, if l.square { 1 } else { 2 }), (34, l.line)] { // DWMWA_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR
            DwmSetWindowAttribute(h, attribute, (&raw const value).cast(), 4);
        }
    }
}

fn click(hit: Hit) {
    let Some(tray) = with(|p| p.tray) else { return };
    hide();
    unsafe { PostMessageW(tray, WM_DO, match hit { Hit::Open => menu::OPEN, Hit::Empty => menu::EMPTY, Hit::Clean => menu::CLEAN, Hit::Optimize => menu::OPTIMIZE } as usize, 0) };
}

fn key(k: u16) {
    match k {
        VK_ESCAPE => hide(),
        VK_TAB | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
            let back = matches!(k, VK_LEFT | VK_UP) || k == VK_TAB && unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
            with(|p| {
                let stops: &[Hit] = if p.state.items > 0 { &[Hit::Open, Hit::Empty, Hit::Clean, Hit::Optimize] } else { &[Hit::Open, Hit::Clean, Hit::Optimize] };
                let n = stops.len();
                p.key = Some(stops[match p.key.and_then(|k| stops.iter().position(|s| *s == k)) {
                    Some(i) => (i + if back { n - 1 } else { 1 }) % n,
                    None => if back { n - 1 } else { 0 },
                }]);
            });
            redraw();
        }
        VK_RETURN | VK_SPACE => if let Some(Some(hit)) = with(|p| p.key) { click(hit) },
        _ => {}
    }
}

fn under(h: HWND, l: LPARAM) -> Option<Hit> {
    let dpi = unsafe { GetDpiForWindow(h) }.max(96) as i32;
    with(|p| p.hit(l as i16 as i32 * 96 / dpi, (l >> 16) as i16 as i32 * 96 / dpi)).flatten()
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_ROWS => {
                let rows = *Box::from_raw(l as *mut Vec<Shown>);
                with(|p| if p.reading == w { p.rows = Some(rows) });
                place(h);
                redraw();
            }
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                with(|p| paint(dc, p, GetDpiForWindow(h).max(96) as i32));
                EndPaint(h, &p);
            }
            WM_ERASEBKGND => return 1,
            WM_ACTIVATE if w & 0xFFFF == WA_INACTIVE as usize => {
                if IsWindowVisible(h) != 0 {
                    hide();
                    with(|p| p.closed = Some(Instant::now()));
                }
            }
            WM_MOUSEMOVE => {
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
                let hot = under(h, l);
                if with(|p| std::mem::replace(&mut p.hot, hot) != hot) == Some(true) { redraw(); }
            }
            WM_MOUSELEAVE => {
                with(|p| p.hot = None);
                redraw();
            }
            WM_LBUTTONUP => if let Some(hit) = under(h, l) { click(hit) },
            WM_KEYDOWN => key(w as u16),
            WM_CLOSE => hide(),
            _ => return DefWindowProcW(h, m, w, l),
        }
        0
    }
}

/// A picture without transparency.
struct Canvas { dc: HDC, bitmap: HBITMAP, old: HGDIOBJ, bits: *mut u32, w: i32, h: i32, dpi: i32, look: Look }

const LEFT: u32 = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
const RIGHT: u32 = DT_RIGHT | DT_VCENTER | DT_SINGLELINE;
const CENTER: u32 = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;

impl Canvas {
    fn new(w: i32, h: i32, dpi: i32) -> Option<Canvas> {
        unsafe {
            let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(null_mut(), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() { return None; }
            let dc = CreateCompatibleDC(null_mut());
            Some(Canvas { dc, bitmap, old: SelectObject(dc, bitmap), bits: bits.cast(), w, h, dpi, look: look::now() })
        }
    }

    fn px(&self, v: i32) -> i32 { v * self.dpi / 96 }

    fn rect(&self, r: Rect) -> Rect {
        let (x, y) = (self.px(r.x), self.px(r.y));
        Rect { x, y, w: self.px(r.x + r.w) - x, h: self.px(r.y + r.h) - y }
    }

    fn fill(&mut self, r: Rect, radius: i32, color: u32) {
        unsafe { GdiFlush() }; // the text before this
        let r = self.rect(r);
        let px = unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) };
        let (hw, hh) = (r.w as f32 / 2.0, r.h as f32 / 2.0);
        let radius = if self.look.square { 0.0 } else { (radius * self.dpi / 96) as f32 }.min(hw).min(hh);
        for y in r.y.max(0)..(r.y + r.h).min(self.h) {
            for x in r.x.max(0)..(r.x + r.w).min(self.w) {
                // how far this pixel is outside of the edge
                let dx = ((x - r.x) as f32 + 0.5 - hw).abs() - hw + radius;
                let dy = ((y - r.y) as f32 + 0.5 - hh).abs() - hh + radius;
                let a = (0.5 - (dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius)).clamp(0.0, 1.0);
                if a > 0.0 {
                    let p = &mut px[(y * self.w + x) as usize];
                    let m = |s: u32, c: u32| ((c & 255) as f32 * a + (*p >> s & 255) as f32 * (1.0 - a)).round() as u32;
                    *p = m(16, color) << 16 | m(8, color >> 8) << 8 | m(0, color >> 16);
                }
            }
        }
    }

    /// Returns how wide the text is, in logical pixels.
    fn write(&self, t: &str, r: Rect, size: i32, weight: i32, color: u32, how: u32) -> i32 {
        let r = self.rect(r);
        let mut to = RECT { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h };
        let w: Vec<u16> = t.encode_utf16().collect();
        if w.is_empty() { return 0; }
        unsafe {
            let font = CreateFontW(-self.px(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(self.look.face).as_ptr());
            let old = SelectObject(self.dc, font);
            SetBkMode(self.dc, TRANSPARENT as i32);
            SetTextColor(self.dc, color);
            DrawTextW(self.dc, w.as_ptr(), w.len() as i32, &mut to, how | DT_NOPREFIX);
            let mut s = SIZE::default();
            GetTextExtentPoint32W(self.dc, w.as_ptr(), w.len() as i32, &mut s);
            SelectObject(self.dc, old);
            DeleteObject(font);
            s.cx * 96 / self.dpi + 1
        }
    }

    fn button(&mut self, r: Rect, t: &str, main: bool, on: bool, hot: bool, key: bool) {
        let l = self.look;
        let (fill, ink) = match (main, on) {
            (true, true) => (l.accent, l.on_accent),
            (_, true) => (mix(l.bg, l.text, 0.12), l.text),
            _ => (mix(l.bg, l.text, 0.08), mix(l.bg, l.text, 0.4)),
        };
        if key {
            self.fill(Rect { x: r.x - 3, y: r.y - 3, w: r.w + 6, h: r.h + 6 }, 10, l.text);
            self.fill(Rect { x: r.x - 1, y: r.y - 1, w: r.w + 2, h: r.h + 2 }, 8, l.bg);
        }
        self.fill(r, 7, if hot && on { mix(fill, ink, 0.12) } else { fill });
        self.write(t, r, if main { 15 } else { 13 }, 600, ink, CENTER);
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn paint(to: HDC, p: &Panel, dpi: i32) {
    let Some(mut c) = Canvas::new(WIDTH * dpi / 96, p.height() * dpi / 96, dpi) else { return };
    let l = c.look;
    c.fill(Rect { x: -20, y: -20, w: WIDTH + 40, h: p.height() + 40 }, 0, l.bg);
    let s = p.state;
    let size = level::size(s.bytes);
    let sum = match s.items { 0 => String::new(), 1 => p.text("SumOne", &[&size]), n => p.text("Sum", &[&n.to_string(), &size]) };
    let head = Rect { x: PAD + 4, y: 6, w: WIDTH - 2 * PAD - 8, h: HEAD - 12 };
    let used = c.write(&sum, head, 12, 400, l.dim, RIGHT);
    c.write(&p.text("Title", &[]), Rect { w: head.w - used - 8, ..head }, 15, 600, l.text, LEFT);

    let list = Rect { x: PAD, y: HEAD, w: WIDTH - 2 * PAD, h: p.lines() * ROW };
    c.fill(list, 8, l.card);
    match &p.rows {
        Some(rows) if !rows.is_empty() => for (i, r) in rows.iter().enumerate() {
            let y = HEAD + i as i32 * ROW;
            let i = c.rect(Rect { x: PAD + 10, y: y + 7, w: 18, h: 18 });
            unsafe { DrawIconEx(c.dc, i.x, i.y, r.icon as HICON, i.w, i.w, 0, null_mut(), DI_NORMAL) };
            let (name, right) = match &r.row {
                Row::One { name, bytes, .. } => (name.clone(), level::size(*bytes)),
                Row::Many { kind, count, bytes } => (match kind {
                    Kind::Folder => p.text("Folders", &[]),
                    Kind::Other => p.text("Other", &[]),
                    Kind::Ext(_) => r.name.clone(),
                }, format!("{count} · {}", level::size(*bytes))),
            };
            let line = Rect { x: PAD + 38, y, w: list.w - 38 - 10, h: ROW };
            let used = c.write(&right, line, 12, 400, l.dim, RIGHT);
            c.write(&name, Rect { w: line.w - used - 10, ..line }, 13, 400, l.text, LEFT);
        },
        rows => {
            let t = if s.items == 0 { p.text("Nothing", &[]) } else if rows.is_none() { p.text("Looking", &[]) } else { sum };
            c.write(&t, list, 13, 400, l.dim, CENTER);
        }
    }
    let y = p.buttons();
    c.button(OPEN.down(y), &p.text("OpenShort", &[]), false, true, p.hot == Some(Hit::Open), p.key == Some(Hit::Open));
    c.button(EMPTY.down(y), &p.text("EmptyShort", &[]), true, s.items > 0, p.hot == Some(Hit::Empty), p.key == Some(Hit::Empty));
    for (hit, r, name) in [(Hit::Clean, CLEAN.down(y), "Clean"), (Hit::Optimize, OPTIMIZE.down(y), "Optimize")] {
        let on = p.hot == Some(hit) || p.key == Some(hit);
        if on { c.fill(r, 6, mix(l.bg, l.text, 0.10)); }
        c.write(&p.text(name, &[]), r, 12, 400, if on { l.text } else { l.dim }, CENTER);
    }
    unsafe { BitBlt(to, 0, 0, c.w, c.h, c.dc, 0, 0, SRCCOPY) };
}
