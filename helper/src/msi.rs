//! What Windows Installer knows about a product. Every account can register products for itself, and
//! those would win against the one of the whole PC.

use crate::trust;
use janitor_safety::guard::Held;
use std::path::Path;
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, ERROR_UNKNOWN_PRODUCT};
use windows::Win32::System::ApplicationInstallationAndServicing::*;

const ACCOUNTS: u32 = (MSIINSTALLCONTEXT_USERMANAGED.0 | MSIINSTALLCONTEXT_USERUNMANAGED.0) as u32;

/// Only administrators may look at the products of all accounts.
fn known_to_an_account(product: &HSTRING) -> bool {
    let everybody = HSTRING::from("S-1-1-0");
    let who = if trust::is_administrator() { PCWSTR(everybody.as_ptr()) } else { PCWSTR::null() };
    // SAFETY: both texts live until the call returns, nothing else is filled.
    let code = unsafe { MsiEnumProductsExW(product, who, ACCOUNTS, 0, None, None, None, None) };
    // An error means that nobody knows, and that is not good enough.
    code != ERROR_NO_MORE_ITEMS.0 && code != ERROR_UNKNOWN_PRODUCT.0
}

/// The package Windows keeps for the whole PC. `None` if there is none, or an account has its own.
pub fn package(product: &str) -> Option<Held> {
    let product = HSTRING::from(product);
    if known_to_an_account(&product) {
        return None;
    }
    let mut text = [0u16; 1024];
    let mut length = text.len() as u32;
    // SAFETY: the length says how much fits.
    let code = unsafe {
        MsiGetProductInfoExW(
            &product,
            PCWSTR::null(),
            MSIINSTALLCONTEXT_MACHINE,
            &HSTRING::from("LocalPackage"),
            Some(PWSTR(text.as_mut_ptr())),
            Some(&mut length),
        )
    };
    if code != ERROR_SUCCESS.0 || length == 0 {
        return None;
    }
    trust::hold(Path::new(&String::from_utf16_lossy(&text[..length as usize]))).ok()
}
