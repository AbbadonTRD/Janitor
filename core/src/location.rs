//! Normalizes install folders and recognizes folders that never belong to one program.

use crate::command::split;
use crate::environment::known_folder;
use windows::Win32::UI::Shell::*;

/// Absolute path without quotes, `..` and trailing separator. `None` for everything else.
pub fn clean(raw: &str) -> Option<String> {
    let path = raw.trim_matches(|c: char| c.is_whitespace() || c == '"').replace('/', "\\");
    if path.starts_with(r"\\") {
        let path = path.trim_end_matches('\\');
        return (path.len() > 2).then(|| path.to_string());
    }
    let mut parts = path.split('\\');
    let drive = parts.next().filter(|d| is_drive(d))?;
    if !path[drive.len()..].starts_with('\\') {
        return None;
    }
    let mut folders = Vec::new();
    for part in parts {
        match part {
            "" | "." => {}
            ".." => {
                folders.pop()?;
            }
            _ => folders.push(part),
        }
    }
    Some(format!(r"{drive}\{}", folders.join("\\")))
}

/// `X:` for a path on a drive letter.
pub fn drive_letter(path: &str) -> Option<char> {
    path.get(..2).filter(|d| is_drive(d))?.chars().next().map(|c| c.to_ascii_uppercase())
}

fn is_drive(text: &str) -> bool {
    matches!(text.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic())
}

/// True if `path` is `folder` or lies inside it. Compares whole names: `Git` never matches `GitHub`.
pub fn is_inside(path: &str, folder: &str) -> bool {
    let with_end = |p: &str| format!(r"{}\", p.trim_end_matches('\\').to_lowercase());
    with_end(path).starts_with(&with_end(folder))
}

/// Where a program lies. Not every entry says it, but the uninstaller mostly lies there too.
pub fn folder_of(location: Option<&str>, command: Option<&str>) -> Option<String> {
    let beside = || Some(clean(&split(command?)?.file)?.rsplit_once('\\')?.0.to_string());
    location.and_then(clean).or_else(beside)
}

/// Folders that many programs share.
#[derive(Debug, Clone, Default)]
pub struct Protected {
    /// Only the folder itself and everything above it.
    pub folders: Vec<String>,
    /// The folder and everything in it.
    pub trees: Vec<String>,
}

impl Protected {
    pub fn system() -> Self {
        let folders = [
            FOLDERID_ProgramFiles,
            FOLDERID_ProgramFilesX86,
            FOLDERID_ProgramFilesCommon,
            FOLDERID_ProgramFilesCommonX86,
            FOLDERID_ProgramData,
            FOLDERID_Profile,
            FOLDERID_LocalAppData,
            FOLDERID_RoamingAppData,
            FOLDERID_LocalAppDataLow,
            FOLDERID_UserProgramFiles,
            FOLDERID_Desktop,
            FOLDERID_Documents,
            FOLDERID_Downloads,
            FOLDERID_Pictures,
            FOLDERID_Videos,
            FOLDERID_Music,
        ];
        Self {
            folders: folders.iter().filter_map(known_folder).collect(),
            trees: known_folder(&FOLDERID_Windows).into_iter().collect(),
        }
    }

    /// Also nothing in the places where programs put what others use too.
    pub fn with_shared(mut self) -> Self {
        let common = [FOLDERID_ProgramFilesCommon, FOLDERID_ProgramFilesCommonX86];
        let cache = [FOLDERID_ProgramData, FOLDERID_LocalAppData];
        self.trees.extend(common.iter().filter_map(known_folder));
        self.trees.extend(cache.iter().filter_map(known_folder).map(|f| format!(r"{f}\Package Cache")));
        self
    }
}

pub fn is_program_folder(path: &str, protected: &Protected) -> bool {
    let Some(path) = clean(path) else { return false };
    let is_drive_root = path.len() == 3;
    !is_drive_root
        && !protected.folders.iter().chain(&protected.trees).any(|f| is_inside(f, &path))
        && !protected.trees.iter().any(|t| is_inside(&path, t))
}
