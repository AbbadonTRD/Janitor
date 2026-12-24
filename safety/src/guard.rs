//! The one place that decides whether a path may be touched at all.

use janitor_core::location::{clean, is_inside};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::UI::Shell::*;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("not a full path")]
    Invalid,
    #[error("not on a local drive")]
    Network,
    #[error("does not exist or cannot be opened")]
    Missing,
    #[error("a whole drive")]
    Drive,
    #[error("protected: {0}")]
    Protected(String),
    #[error("belongs to another program too: {0}")]
    OtherProgram(String),
    #[error("a link: {}", .0.display())]
    Link(PathBuf),
    /// Short names, substituted drives, or somebody swapped it.
    #[error("leads somewhere else")]
    Elsewhere,
}

#[derive(Debug, Clone, Default)]
pub struct Protected {
    /// Only the folder itself and everything above it.
    pub folders: Vec<String>,
    /// The folder, everything in it and everything above it.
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
            FOLDERID_StartMenu,
            FOLDERID_Programs,
            FOLDERID_Startup,
            FOLDERID_CommonStartMenu,
            FOLDERID_CommonPrograms,
            FOLDERID_CommonStartup,
        ];
        let trees = [
            FOLDERID_Windows,
            FOLDERID_Documents,
            FOLDERID_Desktop,
            FOLDERID_Pictures,
            FOLDERID_Videos,
            FOLDERID_Music,
            FOLDERID_Downloads,
            FOLDERID_SkyDrive,
            FOLDERID_Public,
        ];
        let mut folders: Vec<String> = folders.iter().filter_map(known_folder).collect();
        let mut trees: Vec<String> = trees.iter().filter_map(known_folder).collect();
        let below = |id, names: &[&str]| -> Vec<String> {
            let parent = known_folder(&id);
            parent.iter().flat_map(|p| names.iter().map(move |n| format!(r"{p}\{n}"))).collect()
        };
        folders.extend(below(FOLDERID_LocalAppData, &["Microsoft", "Packages", "Programs", "Temp"]));
        folders.extend(below(FOLDERID_RoamingAppData, &["Microsoft"]));
        folders.extend(below(FOLDERID_ProgramData, &["Microsoft", "Package Cache"]));
        trees.extend(below(FOLDERID_ProgramFiles, &["WindowsApps"]));
        // The usual places too, in case one was moved and the old folder still holds files.
        let own = ["Documents", "Desktop", "Pictures", "Videos", "Music", "Downloads", "OneDrive"];
        trees.extend(below(FOLDERID_Profile, &own));
        trees.extend(["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(|n| std::env::var(n).ok()));
        Self { folders, trees }
    }
}

pub(crate) fn known_folder(id: &GUID) -> Option<String> {
    // SAFETY: Windows allocates the text, we copy it and free it exactly once.
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let text = raw.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(raw.0 as _));
        text
    }
}

/// Every find and every removal goes through here. Returns the path as Windows spells it.
pub fn check(path: &Path, protected: &Protected, other_programs: &[String]) -> Result<PathBuf, Refusal> {
    examine(path, protected, other_programs, false)
}

/// The same for a place that something will be put back to. It may be missing.
pub fn check_target(path: &Path, protected: &Protected, other_programs: &[String]) -> Result<PathBuf, Refusal> {
    examine(path, protected, other_programs, true)
}

fn examine(path: &Path, protected: &Protected, others: &[String], may_miss: bool) -> Result<PathBuf, Refusal> {
    let path = plain(path)?;
    allowed(&path, protected)?;
    for other in others.iter().filter_map(|o| clean(o)) {
        for other in with_real(&other) {
            let counts = allowed(&other, protected).is_ok();
            if counts && (is_inside(&other, &path) || is_inside(&path, &other)) {
                return Err(Refusal::OtherProgram(other));
            }
        }
    }
    let mut existing = Path::new(&path);
    while may_miss && matches!(std::fs::symlink_metadata(long(existing)), Err(e) if e.kind() == io::ErrorKind::NotFound) {
        existing = existing.parent().ok_or(Refusal::Missing)?;
    }
    let file = open(existing, false)?;
    let real = final_path(&file).map_err(|_| Refusal::Missing)?;
    let rest = &path[existing.as_os_str().len()..];
    Ok(PathBuf::from(format!("{}{rest}", real.display())))
}

/// Rules that need only the path.
fn allowed(path: &str, protected: &Protected) -> Result<(), Refusal> {
    if path.len() <= 3 {
        return Err(Refusal::Drive);
    }
    let known = |list: &[String]| -> Vec<String> { list.iter().filter_map(|f| clean(f)).flat_map(|f| with_real(&f)).collect() };
    let trees = known(&protected.trees);
    let above = known(&protected.folders).into_iter().chain(trees.clone()).find(|f| is_inside(f, path));
    match above.or_else(|| trees.into_iter().find(|t| is_inside(path, t))) {
        Some(folder) => Err(Refusal::Protected(folder)),
        None => Ok(()),
    }
}

/// The path and, if links lead elsewhere, the place behind them.
fn with_real(path: &str) -> Vec<String> {
    let mut all = vec![path.to_string()];
    if path.starts_with(r"\\") {
        return all; // Never wake a network.
    }
    let real = std::fs::canonicalize(path).ok().map(|p| shown(&p.to_string_lossy()));
    all.extend(real.filter(|r| !r.eq_ignore_ascii_case(path)));
    all
}

/// Full path on a drive letter with nothing Windows would read differently.
fn plain(path: &Path) -> Result<String, Refusal> {
    let text = path.to_str().ok_or(Refusal::Invalid)?.replace('/', r"\");
    let text = match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.get(1..3) == Some(r":\") => rest,
        _ if text.starts_with(r"\\") => return Err(Refusal::Network),
        _ => &text,
    };
    if text.get(1..2) != Some(":") {
        return Err(Refusal::Invalid);
    }
    let fine = |part: &str| matches!(part, "" | "." | "..") || (is_part(part) && !part.ends_with(['.', ' ']));
    if !text[2..].split('\\').all(fine) {
        return Err(Refusal::Invalid);
    }
    clean(text).ok_or(Refusal::Invalid)
}

/// One name of a file or folder, never a path.
pub(crate) fn is_part(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains(|c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c))
}

/// A folder or file that cannot be moved, deleted or swapped while this exists.
#[derive(Debug)]
pub struct Held {
    _file: File,
    path: PathBuf,
}

impl Held {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Opens a checked path for use. Refuses if it is, or leads through, a link by now.
pub fn hold(checked: &Path) -> Result<Held, Refusal> {
    let file = open(checked, true)?;
    let path = final_path(&file).map_err(|_| Refusal::Missing)?;
    Ok(Held { _file: file, path })
}

/// Opens the path itself, not what a link points to, and proves that no link lies above.
fn open(path: &Path, hold: bool) -> Result<File, Refusal> {
    // Windows only keeps others away from handles that read more than attributes.
    let (access, share) = match hold {
        true => (FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY, FILE_SHARE_READ | FILE_SHARE_WRITE),
        false => (FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE),
    };
    let mut above: Vec<&Path> = path.ancestors().filter(|a| a.parent().is_some()).collect();
    above.reverse();
    for part in above {
        let data = std::fs::symlink_metadata(long(part)).map_err(|_| Refusal::Missing)?;
        if is_link(data.file_attributes()) {
            return Err(Refusal::Link(part.into()));
        }
    }
    let file = OpenOptions::new()
        .access_mode(access.0)
        .share_mode(share.0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(long(path))
        .map_err(|_| Refusal::Missing)?;
    if is_link(file.metadata().map_err(|_| Refusal::Missing)?.file_attributes()) {
        return Err(Refusal::Link(path.into()));
    }
    let real = final_path(&file).map_err(|_| Refusal::Missing)?;
    if !same(&real, path) {
        return Err(Refusal::Elsewhere);
    }
    Ok(file)
}

/// Junctions, symbolic links, and files that only exist in a cloud.
pub(crate) fn is_link(attributes: u32) -> bool {
    attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
}

/// Where an open file really lies.
pub(crate) fn final_path(file: &File) -> io::Result<PathBuf> {
    let mut buffer = vec![0u16; 32 * 1024];
    // SAFETY: the handle is open, Windows writes at most the length of the buffer.
    let length = unsafe { GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), &mut buffer, FILE_NAME_NORMALIZED) };
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    let text = buffer.get(..length as usize).and_then(|b| String::from_utf16(b).ok());
    text.map(|t| shown(&t).into()).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// The same place, whatever the case. `\\?\` and a separator at the end do not count.
pub(crate) fn same(a: &Path, b: &Path) -> bool {
    let text = |p: &Path| shown(&p.to_string_lossy()).trim_end_matches('\\').to_lowercase();
    text(a) == text(b)
}

/// Without the prefix for long paths.
fn shown(path: &str) -> String {
    match path.strip_prefix(r"\\?\") {
        Some(rest) if rest.get(1..2) == Some(":") => rest.into(),
        _ => path.into(),
    }
}

/// With the prefix that lifts the limit of 260 characters and takes every name literally.
pub(crate) fn long(path: &Path) -> PathBuf {
    let text = path.as_os_str().to_string_lossy();
    match path.is_absolute() && !text.starts_with(r"\\") {
        true => {
            let mut long = std::ffi::OsString::from(r"\\?\");
            long.push(path);
            long.into()
        }
        false => path.into(),
    }
}

/// For functions of Windows that take text. Keep the vector alive while the pointer is used.
pub(crate) fn wide(path: &Path) -> (Vec<u16>, PCWSTR) {
    let text: Vec<u16> = long(path).as_os_str().encode_wide().chain([0]).collect();
    let pointer = PCWSTR(text.as_ptr());
    (text, pointer)
}
