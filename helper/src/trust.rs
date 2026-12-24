//! Whether a normal account could swap a file. Such a file must never run with administrator rights.

use janitor_safety::guard::{self, Held};
use std::ffi::c_void;
use std::path::Path;
use windows::core::{Owned, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW,
    SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The file, or the folder it lies in. A new file next to a program can be loaded by it.
    Itself,
    /// A folder further up. New ones in it swap nothing.
    Above,
}

#[derive(Debug, thiserror::Error)]
pub enum Unsafe {
    #[error("{0}")]
    Path(#[from] guard::Refusal),
    #[error("not on a drive of this PC")]
    Drive,
    #[error("a normal account may change it: {0}")]
    Changeable(String),
}

/// System, administrators, and the services of Windows, above all its own installer.
fn trusted(sid: &str) -> bool {
    matches!(sid, "S-1-5-18" | "S-1-5-32-544") || sid.starts_with("S-1-5-80-")
}

const WRITE: u32 = 0x4000_0000;
const ALL: u32 = 0x1000_0000;
const DELETE: u32 = 0x1_0000;
const RULES: u32 = 0x4_0000;
const OWNER: u32 = 0x8_0000;
/// Deletes what lies in a folder, whatever its own rules say.
const DELETE_CHILD: u32 = 0x40;
/// Content of a file, or new files and folders in a folder.
const CONTENT: u32 = 0x2 | 0x4;
/// Only for what will lie in the folder, not for the folder itself.
const INHERIT_ONLY: u8 = 0x8;

impl Part {
    fn changes(self) -> u32 {
        let any = WRITE | ALL | DELETE | RULES | OWNER | DELETE_CHILD;
        if self == Part::Itself { any | CONTENT } else { any }
    }
}

/// Local memory of Windows, freed once.
struct Local(*mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: Windows allocated it for us and nobody else frees it.
        unsafe { drop(Owned::new(HLOCAL(self.0))) }
    }
}

fn text(sid: PSID) -> Option<String> {
    let mut text = windows::core::PWSTR::null();
    // SAFETY: the caller has a valid id, the text is copied before it is freed.
    unsafe {
        ConvertSidToStringSidW(sid, &mut text).ok()?;
        let _free = Local(text.0.cast());
        text.to_string().ok()
    }
}

/// The same for a description as text, for tests.
pub fn others_may_change(description: &str, part: Part) -> bool {
    let mut raw = PSECURITY_DESCRIPTOR::default();
    let text = HSTRING::from(description);
    // SAFETY: the result is freed after the last look at it.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(&text, SDDL_REVISION_1, &mut raw, None).is_err() {
            return true;
        }
        let _free = Local(raw.0);
        changeable(raw, part)
    }
}

/// Whatever is not understood counts as changeable.
///
/// # Safety
/// `description` must be valid.
unsafe fn changeable(description: PSECURITY_DESCRIPTOR, part: Part) -> bool {
    let (mut owner, mut preset) = (PSID::default(), Default::default());
    let owned = GetSecurityDescriptorOwner(description, &mut owner, &mut preset).is_ok()
        && !owner.is_invalid()
        && text(owner).is_some_and(|sid| trusted(&sid));
    let (mut present, mut list) = (Default::default(), std::ptr::null_mut::<ACL>());
    let read = GetSecurityDescriptorDacl(description, &mut present, &mut list, &mut preset).is_ok();
    // Without a list everybody may do everything.
    if !owned || !read || !present.as_bool() || list.is_null() {
        return true;
    }
    (0..u32::from((*list).AceCount)).any(|i| {
        let mut entry = std::ptr::null_mut();
        if GetAce(list, i, &mut entry).is_err() {
            return true;
        }
        let head = &*(entry as *const ACE_HEADER);
        const ALLOWED: u8 = 0;
        const DENIED: u8 = 1;
        const ALLOWED_IF: u8 = 9;
        const DENIED_IF: u8 = 10;
        match head.AceType {
            DENIED | DENIED_IF => false,
            _ if head.AceFlags & INHERIT_ONLY != 0 => false,
            // Both begin the same way.
            ALLOWED | ALLOWED_IF => {
                let entry = &*(entry as *const ACCESS_ALLOWED_ACE);
                let sid = PSID((&raw const entry.SidStart).cast_mut().cast());
                entry.Mask & part.changes() != 0 && !text(sid).is_some_and(|sid| trusted(&sid))
            }
            _ => true,
        }
    })
}

fn check(path: &Path, part: Part) -> Result<(), Unsafe> {
    let mut raw = PSECURITY_DESCRIPTOR::default();
    let name = HSTRING::from(path);
    // SAFETY: the result is freed after the last look at it.
    let changeable = unsafe {
        let wanted = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
        let read = GetNamedSecurityInfoW(&name, SE_FILE_OBJECT, wanted, None, None, None, None, &mut raw);
        let _free = (!raw.is_invalid()).then(|| Local(raw.0));
        read.is_err() || changeable(raw, part)
    };
    if changeable { Err(Unsafe::Changeable(path.display().to_string())) } else { Ok(()) }
}

/// Proves that only administrators can change this file, its folder, or the way there. As long as the
/// result lives, nobody can swap it.
pub fn hold(file: &Path) -> Result<Held, Unsafe> {
    let held = guard::hold(file)?;
    let path = held.path().to_path_buf();
    const FIXED: u32 = 3;
    let drive = path.ancestors().last().map(HSTRING::from).unwrap_or_default();
    // SAFETY: plain call.
    if unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr())) } != FIXED {
        return Err(Unsafe::Drive);
    }
    for (depth, part) in path.ancestors().enumerate() {
        check(part, if depth < 2 { Part::Itself } else { Part::Above })?;
    }
    Ok(held)
}

/// The same for a folder that will hold something of ours.
pub fn hold_folder(folder: &Path) -> Result<Held, Unsafe> {
    let held = guard::hold(folder)?;
    let path = held.path().to_path_buf();
    for (depth, part) in path.ancestors().enumerate() {
        check(part, if depth == 0 { Part::Itself } else { Part::Above })?;
    }
    Ok(held)
}

/// Whether this process has administrator rights right now.
pub fn is_administrator() -> bool {
    let mut raw = HANDLE::default();
    let mut elevation = TOKEN_ELEVATION::default();
    let mut length = 0;
    // SAFETY: the structure and its length belong together, the token is closed once.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw).is_err() {
            return false;
        }
        let token = Owned::new(raw);
        let size = size_of::<TOKEN_ELEVATION>() as u32;
        GetTokenInformation(*token, TokenElevation, Some((&raw mut elevation).cast()), size, &mut length).is_ok()
            && elevation.TokenIsElevated != 0
    }
}
