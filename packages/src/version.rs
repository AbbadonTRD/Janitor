//! What a program says about its own version when Windows does not know it.

use std::path::Path;
use windows::core::{w, HSTRING};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};

/// winget has several words for a version that the program did not write down.
pub fn is_unknown(version: &str) -> bool {
    version.is_empty() || version.eq_ignore_ascii_case("unknown") || version.starts_with('<')
}

/// Whether the program in this folder is as new as `offered`, or newer. Roblox tells Windows no version, and winget
/// then offered one from half a year ago. A file counts if it is called like the program and its version begins with
/// the same number. Everything else is a guess, and then the offer stays.
pub fn is_there(name: &str, folder: &Path, offered: &str) -> bool {
    let Some(offered) = numbers(offered) else { return false };
    let first: String = name.chars().take_while(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    if first.chars().count() < 3 {
        return false;
    }
    let Ok(files) = folder.read_dir() else { return false };
    files.flatten().map(|f| f.path()).any(|path| {
        let named = path.file_name().is_some_and(|n| {
            let n = n.to_string_lossy().to_lowercase();
            n.starts_with(&first) && n.ends_with(".exe")
        });
        // The last number is only half there in the file.
        named && of_file(&path).is_some_and(|own| own[0] == offered[0] && (own[..3] > offered[..3] || own[..3] == offered[..3] && offered[3] == 0))
    })
}

fn numbers(version: &str) -> Option<[u32; 4]> {
    let mut all = [0; 4];
    for (i, part) in version.split('.').enumerate() {
        *all.get_mut(i)? = part.parse().ok()?;
    }
    Some(all)
}

fn of_file(path: &Path) -> Option<[u32; 4]> {
    let path = HSTRING::from(path);
    // SAFETY: the buffer is as large as Windows asks for, and what is read from it is copied before it goes.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut buffer = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, buffer.as_mut_ptr().cast()).ok()?;
        let (mut at, mut length) = (std::ptr::null_mut(), 0);
        let found = VerQueryValueW(buffer.as_ptr().cast(), w!("\\"), &mut at, &mut length).as_bool();
        if !found || at.is_null() || (length as usize) < size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        let info: VS_FIXEDFILEINFO = at.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        let halves = |n: u32| [n >> 16, n & 0xFFFF];
        let ([a, b], [c, d]) = (halves(info.dwFileVersionMS), halves(info.dwFileVersionLS));
        Some([a, b, c, d])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_of_the_program_itself_says_that_it_is_there() {
        let folder = tempfile::tempdir().unwrap();
        let system = std::env::var_os("SystemRoot").unwrap();
        let cmd = Path::new(&system).join(r"System32\cmd.exe");
        // Windows gives an old number for its own files in System32, but the real one for a copy.
        let copy = folder.path().join("SamplePlayerBeta.exe");
        std::fs::copy(cmd, &copy).unwrap();
        let [a, b, c, _] = of_file(&copy).unwrap();
        assert!(a > 0 && c > 1);
        let there = |name: &str, offered: &str| is_there(name, folder.path(), offered);
        let same = format!("{a}.{b}");
        for offered in [same.clone(), format!("{a}.{b}.1"), format!("{a}.{b}.{c}")] {
            assert!(there("Sample Player", &offered), "{offered}");
        }
        // Really newer, counted differently, or not to be compared at all.
        let newer = [format!("{a}.{b}.{}", c + 1), format!("{a}.{}", b + 1), format!("{}.0", a + 1), format!("{}.9", a - 1), format!("{same}.1-beta")];
        for offered in newer.iter().map(String::as_str).chain(["2026", "", "1.2.3.4.5"]) {
            assert!(!there("Sample Player", offered), "{offered}");
        }
        // The file of somebody else, or a name that says nothing.
        assert!(!there("Other Player", &same));
        assert!(!there("S", &same) && !there("", &same));
        assert!(!is_there("Sample Player", &folder.path().join("gone"), &same));
    }

    #[test]
    fn knows_every_word_for_no_version() {
        assert!(["", "Unknown", "unknown", "< 1.0"].into_iter().all(is_unknown));
        assert!(!is_unknown("0.726"));
    }
}
