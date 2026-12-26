//! Makes the surroundings safe before anything is started: variables and the temp folder both
//! belong to the account that clicked, and any of its programs can change them.

use crate::{trust, KEPT};
use janitor_safety::guard::Held;
use std::ffi::{c_void, OsString};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{Owned, GUID, HSTRING};
use windows::Win32::Foundation::HLOCAL;
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{CreateDirectoryW, GetShortPathNameW};
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows::Win32::UI::Shell::*;

/// Only administrators may even look into it.
const CLOSED: &str = "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

/// Everybody may look, only administrators may change something.
const READABLE: &str = "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";

/// Whatever is older was left by a helper that is long gone.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);

/// Our own temp folder. It goes when the helper goes.
pub struct Temp {
    pub path: PathBuf,
    _held: Vec<Held>,
}

impl Temp {
    /// Next to the program. In `%ProgramData%` any account could make the folder first, and then the
    /// helper would never start again.
    pub fn new(base: &Path) -> io::Result<Self> {
        let mut held = Vec::new();
        let mut path = base.to_path_buf();
        for name in ["Temp".to_string(), format!("{:032x}", GUID::new()?.to_u128())] {
            path.push(name);
            create(&path, CLOSED)?;
            held.push(trust::hold_folder(&path).map_err(|e| io::Error::other(e.to_string()))?);
        }
        sweep(path.parent().unwrap_or(base), OLD);
        Ok(Self { path, _held: held })
    }

    pub fn clear(&mut self) {
        self._held.clear();
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Where leftovers of the whole PC wait, in case somebody wants them back. Next to the program for the same
/// reason as the temp folder.
pub fn kept(base: &Path) -> io::Result<Held> {
    let path = base.join(KEPT);
    create(&path, READABLE)?;
    trust::hold_folder(&path).map_err(|e| io::Error::other(e.to_string()))
}

/// Removes the folders in it that nobody has touched for so long.
pub fn sweep(folder: &Path, old: Duration) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let age = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|age| age >= old) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// With its rules from the first moment on. One that exists already is checked afterwards.
fn create(path: &Path, rules: &str) -> io::Result<()> {
    let mut raw = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the description lives until the folder exists and is freed once.
    let made = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(rules), SDDL_REVISION_1, &mut raw, None)?;
        let _free = Owned::new(HLOCAL(raw.0));
        let who = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: raw.0,
            bInheritHandle: false.into(),
        };
        CreateDirectoryW(&HSTRING::from(path), Some(&who))
    };
    match made {
        Err(_) if path.is_dir() => Ok(()),
        made => Ok(made?),
    }
}

fn known(id: &GUID) -> Option<String> {
    // SAFETY: Windows allocates the text, we copy it and free it exactly once.
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let text = raw.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(raw.0 as _));
        text
    }
}

/// The variables of the PC without those of the account. Some of them make programs load a file of
/// one's choice, and everything started from here inherits them.
pub fn variables() -> io::Result<Vec<(String, String)>> {
    let mut block: *mut c_void = std::ptr::null_mut();
    let mut found = Vec::new();
    // SAFETY: the block is a list of texts, each ends with a zero and the list with another one.
    unsafe {
        CreateEnvironmentBlock(&mut block, None, false)?;
        let mut at = block as *const u16;
        while *at != 0 {
            let length = (0..).take_while(|&i| *at.add(i) != 0).count();
            let line = String::from_utf16_lossy(std::slice::from_raw_parts(at, length));
            if let Some((name, value)) = line.split_once('=').filter(|(name, _)| !name.is_empty()) {
                found.push((name.to_string(), value.to_string()));
            }
            at = at.add(length + 1);
        }
        let _ = DestroyEnvironmentBlock(block);
    }
    for (name, folder) in [
        ("USERPROFILE", &FOLDERID_Profile),
        ("APPDATA", &FOLDERID_RoamingAppData),
        ("LOCALAPPDATA", &FOLDERID_LocalAppData),
    ] {
        found.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        found.extend(known(folder).map(|value| (name.to_string(), value)));
    }
    Ok(found)
}

/// Call it before anything else runs in this process.
pub fn clean_variables(temp: &Path) -> io::Result<()> {
    let fresh = variables()?;
    for (name, _) in std::env::vars_os() {
        if !name.is_empty() && !name.to_string_lossy().contains('=') {
            std::env::remove_var(name);
        }
    }
    for (name, value) in fresh {
        std::env::set_var(name, value);
    }
    let temp = without_spaces(temp);
    for name in ["TEMP", "TMP"] {
        std::env::set_var(name, &temp);
    }
    Ok(())
}

/// The same path in the short form of Windows, as far as it has one. Some installers pass the path of their temp
/// folder on without quotes, and in `Program Files` half of it gets lost then.
pub fn without_spaces(path: &Path) -> PathBuf {
    let long = HSTRING::from(path);
    let mut buffer = [0u16; 1024];
    // SAFETY: Windows writes at most the length of the buffer.
    let length = unsafe { GetShortPathNameW(&long, Some(&mut buffer)) } as usize;
    match buffer.get(..length).map(OsString::from_wide) {
        Some(short) if length > 0 => short.into(),
        _ => path.into(),
    }
}
