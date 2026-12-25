//! The files Windows Installer keeps for a product. Its package names the parts, Windows knows where each lies.

use janitor_core::location::clean;
use windows::core::{h, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::ApplicationInstallationAndServicing::*;

const OK: u32 = ERROR_SUCCESS.0;

/// Only what belongs to this product alone. Empty if there is no package.
pub fn files_of(product: &str) -> Vec<String> {
    let wanted = HSTRING::from(product);
    let file = |part: &HSTRING| {
        // SAFETY: both texts live until the call returns, and the length says how much fits.
        let path = text(|to, length| unsafe {
            match MsiGetComponentPathW(&wanted, part, Some(to), Some(length)) {
                INSTALLSTATE_LOCAL => OK,
                _ => u32::MAX,
            }
        })?;
        // Registry keys look like `02:\Software\…`, and a folder ends with its separator.
        clean(&path).filter(|_| !path.ends_with('\\') && is_only_user(part, product))
    };
    let mut files: Vec<String> = parts(&wanted).iter().filter_map(file).collect();
    files.sort();
    files.dedup();
    files
}

/// Text of up to 1024 letters.
fn text(fill: impl FnOnce(PWSTR, *mut u32) -> u32) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    let code = fill(PWSTR(buffer.as_mut_ptr()), &mut length);
    (code == OK && length > 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
}

struct Handle(MSIHANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: we own the handle.
        unsafe { MsiCloseHandle(self.0) };
    }
}

fn opened(open: impl FnOnce(&mut MSIHANDLE) -> u32) -> Option<Handle> {
    let mut handle = MSIHANDLE::default();
    let code = open(&mut handle);
    (code == OK).then_some(Handle(handle))
}

/// The numbers of the parts, from the package that Windows kept.
fn parts(product: &HSTRING) -> Vec<HSTRING> {
    // SAFETY: all texts live until each call returns, and every handle is open.
    let read = || unsafe {
        let package = text(|to, length| MsiGetProductInfoW(product, h!("LocalPackage"), Some(to), Some(length)))?;
        // Without a name for the second one it is only read.
        let base = opened(|to| MsiOpenDatabaseW(&HSTRING::from(package), PCWSTR::null(), to))?;
        let view = opened(|to| MsiDatabaseOpenViewW(base.0, h!("SELECT `ComponentId` FROM `Component`"), to))?;
        if MsiViewExecute(view.0, MSIHANDLE::default()) != OK {
            return None;
        }
        let mut parts = Vec::new();
        while let Some(line) = opened(|to| MsiViewFetch(view.0, to)) {
            // Some have no number, Windows does not count those.
            parts.extend(text(|to, length| MsiRecordGetStringW(line.0, 1, Some(to), Some(length))).map(HSTRING::from));
        }
        Some(parts)
    };
    read().unwrap_or_default()
}

fn is_only_user(part: &HSTRING, product: &str) -> bool {
    let user = |i| {
        let mut code = [0u16; 39];
        // SAFETY: a product code always has 38 letters and a zero.
        let found = unsafe { MsiEnumClientsW(part, i, PWSTR(code.as_mut_ptr())) } == OK;
        found.then(|| String::from_utf16_lossy(&code[..38]))
    };
    user(0).is_some_and(|first| first.eq_ignore_ascii_case(product)) && user(1).is_none()
}
