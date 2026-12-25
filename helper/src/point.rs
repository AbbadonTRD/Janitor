//! A restore point of Windows, as an extra on top of our own backup.

use janitor_core::run::RestorePoint;
use windows::core::{s, w, BOOL};
use windows::Win32::Foundation::{FreeLibrary, ERROR_SERVICE_DISABLED};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Restore::*;

type Set = unsafe extern "system" fn(*const RESTOREPOINTINFOW, *mut STATEMGRSTATUS) -> BOOL;

/// What Windows said: whether it worked, its code, and the number of the point.
#[derive(Debug, Clone, Copy)]
pub struct Said {
    pub worked: bool,
    pub code: u32,
    pub number: i64,
}

/// Needs administrator rights. May take a minute. `None` if this Windows has no restore points.
pub fn ask(name: &str) -> Option<Said> {
    let mut text = [0u16; 256];
    // The last one stays zero.
    name.encode_utf16().take(255).enumerate().for_each(|(i, c)| text[i] = c);
    let info = RESTOREPOINTINFOW {
        dwEventType: BEGIN_SYSTEM_CHANGE,
        dwRestorePtType: APPLICATION_UNINSTALL,
        llSequenceNumber: 0,
        szDescription: text,
    };
    let mut status = STATEMGRSTATUS::default();
    // SAFETY: the function has this shape since Windows XP, and both structures live until it returns.
    let worked = unsafe {
        // Windows Server has no such file, so it must not be needed to start.
        let library = LoadLibraryExW(w!("srclient.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let worked = GetProcAddress(library, s!("SRSetRestorePointW")).map(|found| {
            let set: Set = std::mem::transmute(found);
            set(&info, &mut status).as_bool()
        });
        let _ = FreeLibrary(library);
        worked?
    };
    let (code, number) = (status.nStatus.0, status.llSequenceNumber);
    Some(Said { worked, code, number })
}

pub fn make(name: &str) -> RestorePoint {
    match ask(name) {
        None => RestorePoint::Off,
        Some(said) if said.code == ERROR_SERVICE_DISABLED.0 => RestorePoint::Off,
        Some(said) if !said.worked => RestorePoint::Failed,
        // Within 24 hours of the last one Windows says yes and makes none. Windows 11 names the last one again,
        // which is from before the removal as well. Zero is what its documentation leaves open.
        Some(said) if said.number == 0 => RestorePoint::Exists,
        Some(_) => RestorePoint::Made,
    }
}
