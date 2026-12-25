//! The key of a service lies where Windows keeps the passwords of this account. The page gives it away once and
//! never gets it back.

use crate::Service;
use std::fmt;
use windows::core::{HRESULT, HSTRING, PWSTR};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::*;

/// Never shows what is in it.
pub struct Key(String);

impl Key {
    /// `None` if it cannot be one, for example because half of a page was copied with it.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let fits = (1..=500).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_graphic());
        fits.then(|| Self(text.into()))
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Key(…)")
    }
}

/// Says nothing more, so that no part of the key gets into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyError;

/// `None` for the one that runs on this PC and needs no key.
fn target(service: Service) -> Option<&'static str> {
    match service {
        Service::Ollama => None,
        Service::Claude => Some("Janitor/claude"),
        Service::ChatGpt => Some("Janitor/chatGpt"),
    }
}

/// Replaces the one that was there.
pub fn save_key(service: Service, key: &str) -> Result<(), KeyError> {
    let key = Key::new(key).ok_or(KeyError)?;
    write(target(service).ok_or(KeyError)?, &key)
}

pub fn has_key(service: Service) -> bool {
    read(service).is_some()
}

/// Also fine if there was none.
pub fn delete_key(service: Service) -> Result<(), KeyError> {
    target(service).map_or(Ok(()), remove)
}

pub(crate) fn read(service: Service) -> Option<Key> {
    load(target(service)?)
}

/// For this account on this PC. It does not travel to other PCs.
fn write(target: &str, key: &Key) -> Result<(), KeyError> {
    let target = HSTRING::from(target);
    let entry = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr().cast_mut()),
        CredentialBlobSize: key.0.len() as u32,
        CredentialBlob: key.0.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: Windows only reads the entry, and its texts live until the end of the call.
    unsafe { CredWriteW(&entry, 0) }.map_err(|_| KeyError)
}

fn load(target: &str) -> Option<Key> {
    let mut entry = std::ptr::null_mut();
    // SAFETY: Windows allocates the entry, we copy the key and free it exactly once.
    unsafe {
        CredReadW(&HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut entry).ok()?;
        let (from, size) = ((*entry).CredentialBlob, (*entry).CredentialBlobSize as usize);
        let bytes = if from.is_null() { &[] } else { std::slice::from_raw_parts(from, size) };
        let key = std::str::from_utf8(bytes).ok().and_then(Key::new);
        CredFree(entry.cast());
        key
    }
}

fn remove(target: &str) -> Result<(), KeyError> {
    // SAFETY: plain call with a valid text.
    match unsafe { CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None) } {
        Err(e) if e.code() != HRESULT::from_win32(ERROR_NOT_FOUND.0) => Err(KeyError),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cleans up even when the test fails.
    struct Own(String);
    impl Drop for Own {
        fn drop(&mut self) {
            let _ = remove(&self.0);
        }
    }

    /// With a name of its own, so that a real key is never touched.
    #[test]
    fn a_key_is_kept_by_windows_until_it_is_deleted() {
        let own = Own(format!("Janitor-test/{}", std::process::id()));
        assert!(load(&own.0).is_none());
        for text in ["sk-first", "sk-second-and-longer"] {
            assert_eq!(write(&own.0, &Key::new(text).unwrap()), Ok(()));
            assert_eq!(load(&own.0).unwrap().text(), text);
        }
        assert_eq!(remove(&own.0), Ok(()));
        assert!(load(&own.0).is_none());
        assert_eq!(remove(&own.0), Ok(()));
    }

    #[test]
    fn only_what_can_be_a_key_is_one() {
        assert_eq!(Key::new(" sk-1 \r\n").unwrap().text(), "sk-1");
        for bad in ["", "  ", "sk 1", "sk\r\nX-Other: 1", "schlüssel"] {
            assert!(Key::new(bad).is_none(), "{bad:?}");
        }
        assert!(Key::new(&"a".repeat(501)).is_none());
        assert_eq!(save_key(Service::Claude, "two words"), Err(KeyError));
    }

    #[test]
    fn ollama_needs_none() {
        assert_eq!(save_key(Service::Ollama, "sk-1"), Err(KeyError));
        assert!(!has_key(Service::Ollama));
        assert_eq!(delete_key(Service::Ollama), Ok(()));
    }

    #[test]
    fn a_key_never_shows_itself() {
        assert_eq!(format!("{:?} {KeyError:?}", Key::new("sk-1")), "Some(Key(…)) KeyError");
    }
}
