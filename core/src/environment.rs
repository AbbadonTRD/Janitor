//! What this PC and this account look like.

use std::path::PathBuf;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Globalization::{GetUserDefaultLocaleName, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Shell::{FOLDERID_Documents, FOLDERID_LocalAppData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

/// Folder for the database and the WebView profile. `JANITOR_DATA` replaces it in tests.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("JANITOR_DATA").filter(|d| !d.is_empty()) {
        return dir.into();
    }
    known_folder(&FOLDERID_LocalAppData)
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Janitor")
}

/// The `winget` of this account, if it is installed.
pub fn winget() -> Option<String> {
    let file = format!(r"{}\Microsoft\WindowsApps\winget.exe", known_folder(&FOLDERID_LocalAppData)?);
    // It is a link that only Windows can follow, so `exists` would say no.
    std::fs::symlink_metadata(&file).is_ok().then_some(file)
}

/// The documents of this account, wherever it keeps them. OneDrive often moves them.
pub fn documents() -> Option<PathBuf> {
    known_folder(&FOLDERID_Documents).map(PathBuf::from)
}

/// Puts the values in for names such as `%USERPROFILE%`.
pub fn expand(text: &str) -> String {
    let source = HSTRING::from(text);
    // SAFETY: the first call returns the length, the second fills a buffer of that length.
    unsafe {
        let mut buffer = vec![0u16; ExpandEnvironmentStringsW(&source, None) as usize];
        ExpandEnvironmentStringsW(&source, Some(&mut buffer));
        first_text(&buffer)
    }
}

pub(crate) fn known_folder(id: &windows::core::GUID) -> Option<String> {
    // SAFETY: Windows allocates the text, we copy it and free it exactly once.
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let text = raw.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(raw.0 as _));
        text
    }
}

/// Language of the Windows interface, such as `de-CH`.
pub fn display_language() -> String {
    let (mut count, mut length) = (0, 0);
    // SAFETY: the first call returns the length, the second fills a buffer of that length.
    unsafe {
        let _ = GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut length);
        let mut buffer = vec![0u16; length as usize];
        let target = Some(PWSTR(buffer.as_mut_ptr()));
        match GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, target, &mut length) {
            Ok(()) => first_text(&buffer),
            Err(_) => String::new(),
        }
    }
}

/// Region for numbers and dates, such as `de-CH`. Often differs from the language.
pub fn region() -> String {
    let mut buffer = [0u16; 85];
    // SAFETY: Windows writes at most the length of the buffer.
    unsafe { GetUserDefaultLocaleName(&mut buffer) };
    first_text(&buffer)
}

fn first_text(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// The language of the app for a language of Windows.
pub fn language_for(display: &str) -> &'static str {
    let start = display.split('-').next().unwrap_or("").to_ascii_lowercase();
    crate::storage::LANGUAGES.into_iter().find(|l| *l == start).unwrap_or("en")
}
