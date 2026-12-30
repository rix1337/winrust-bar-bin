//! The Recycle Bin itself: what is in it, how much it may hold, opening and emptying it.
use crate::{config::Config, level, win::*};
use std::{ptr::{null, null_mut}, sync::mpsc::{Receiver, RecvTimeoutError}, time::Duration};
use windows_sys::Win32::{
    Foundation::{HWND, S_OK},
    Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeNameForVolumeMountPointW},
    System::{Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize}, Registry::HKEY_CURRENT_USER},
    UI::{Shell::*, WindowsAndMessaging::PostMessageW},
};

const ADDRESS: &str = "shell:RecycleBinFolder";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State { pub items: u64, pub bytes: u64, pub percent: u32 }

/// Everything this user has in the bins of all drives. `None` when Windows does not say, for example during sign-in.
fn query() -> Option<(u64, u64)> {
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    let r = unsafe { SHQueryRecycleBinW(null(), &mut i) };
    let (items, bytes) = (i.i64NumItems, i.i64Size); // a copy: the struct is packed on x86
    (r == S_OK).then_some((items.max(0) as u64, bytes.max(0) as u64))
}

/// What the bins of all fixed drives may hold together, in bytes.
fn capacity() -> u64 {
    const FIXED: u32 = 3; // DRIVE_FIXED
    let drives = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| drives >> i & 1 == 1).map(|i| {
        let root = wide(&format!("{}:\\", (b'A' + i) as char));
        if unsafe { GetDriveTypeW(root.as_ptr()) } != FIXED {
            return 0;
        }
        let mut vol = [0u16; 64];
        if unsafe { GetVolumeNameForVolumeMountPointW(root.as_ptr(), vol.as_mut_ptr(), vol.len() as u32) } != 0 {
            let name = from_wide(&vol); // \\?\Volume{guid}\
            if let Some(guid) = name.strip_prefix(r"\\?\Volume").map(|g| g.trim_end_matches('\\')) {
                let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{guid}");
                if reg_dword(HKEY_CURRENT_USER, &key, "NukeOnDelete") == Some(1) {
                    return 0; // this drive deletes at once
                }
                if let Some(mb) = reg_dword(HKEY_CURRENT_USER, &key, "MaxCapacity") {
                    return (mb as u64) << 20;
                }
            }
        }
        let mut total = 0u64;
        unsafe { GetDiskFreeSpaceExW(root.as_ptr(), null_mut(), &mut total, null_mut()) };
        level::default_capacity(total)
    }).sum()
}

pub fn look(full_mb: u64) -> Option<State> {
    let (items, bytes) = query()?;
    let cap = if full_mb > 0 { full_mb.saturating_mul(1 << 20) } else { capacity() };
    Some(State { items, bytes, percent: level::percent(items, bytes, cap) })
}

/// What the watching thread is told: look now, with these settings.
#[derive(Clone, Copy)]
pub struct Watch { pub every: u32, pub full_mb: u64 }

/// Looks at the bin again and again on its own thread (a bin with many files takes a while) and posts each result as a
/// `Box<State>` in `lparam`. Ends when the sender is gone.
pub fn watch(h: usize, msg: u32, mut w: Watch, rx: Receiver<Watch>) {
    loop {
        if let Some(s) = look(w.full_mb) {
            let p = Box::into_raw(Box::new(s));
            if unsafe { PostMessageW(h as HWND, msg, 0, p as isize) } == 0 {
                drop(unsafe { Box::from_raw(p) });
            }
        }
        match rx.recv_timeout(Duration::from_secs(w.every as u64)) {
            Ok(n) => w = rx.try_iter().last().unwrap_or(n),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Opens the bin in rust-explorer when it replaces Explorer (as the bar itself does), else in Windows Explorer.
pub fn open_bin() {
    if reg_dword(HKEY_CURRENT_USER, r"Software\rs-shell", "ReplaceExplorer") == Some(1)
        && let Some(exe) = std::env::var_os("ProgramFiles").map(|p| std::path::Path::new(&p).join(r"rust-explorer\rust-explorer.exe")).filter(|p| p.is_file())
        && open(&exe.to_string_lossy(), Some(ADDRESS))
    {
        return;
    }
    open(ADDRESS, None);
}

/// Empties the bins of all drives. Blocks while Windows asks and works, so never call it on the window's thread.
/// `false`: something is still in the bin although the user did not say no.
pub fn empty(owner: HWND, c: &Config) -> bool {
    if query().is_some_and(|(items, _)| items == 0) {
        return true; // Windows reports an error for an empty bin
    }
    let mut flags = 0;
    if !c.confirm { flags |= SHERB_NOCONFIRMATION; }
    if !c.progress { flags |= SHERB_NOPROGRESSUI; }
    if !c.sound { flags |= SHERB_NOSOUND; }
    unsafe {
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let r = SHEmptyRecycleBinW(owner, null(), flags);
        if com { CoUninitialize(); }
        // "No" in Windows' question gives an error code as well: only an unasked failure is worth a message
        r == S_OK || c.confirm || query().is_none_or(|(items, _)| items == 0)
    }
}
