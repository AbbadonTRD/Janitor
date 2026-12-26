//! Copies folders and proves that every byte arrived. Links are left out, never followed.

use crate::guard::{final_path, hold, is_link, is_part, long, same, wide, Refusal};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;
use std::time::{Duration, SystemTime};
use windows::Win32::Foundation::*;
use windows::Win32::Security::{GetFileSecurityW, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::*;

/// Folders with these names hold only what a program can make again.
const CACHES: [&str; 11] = [
    "cache", "code cache", "gpucache", "dawncache", "shadercache", "crashpad", "logs",
    "grshadercache", "graphitedawncache", "dawngraphitecache", "dawnwebgpucache",
];

/// Why something could not be copied. Files are named without their folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fault {
    Locked(String),
    Changed(String),
    Space,
    Unreadable(String),
}

impl Fault {
    pub fn code(&self) -> String {
        match self {
            // Only a running program changes its files.
            Fault::Locked(name) | Fault::Changed(name) => format!("locked:{name}"),
            Fault::Space => "space".into(),
            Fault::Unreadable(_) => "unreadable".into(),
        }
    }

    fn reading(path: &Path, e: io::Error) -> Self {
        match code(&e) {
            Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => Fault::Locked(name(path)),
            Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => Fault::Changed(name(path)),
            _ => Fault::Unreadable(format!("{}: {e}", name(path))),
        }
    }

    pub fn writing(path: &Path, e: io::Error) -> Self {
        match code(&e) {
            Some(ERROR_DISK_FULL | ERROR_HANDLE_DISK_FULL | ERROR_DISK_QUOTA_EXCEEDED) => Fault::Space,
            _ => Fault::Unreadable(format!("{}: {e}", name(path))),
        }
    }
}

/// The plain number of Windows, also from an error that was a HRESULT before.
fn code(e: &io::Error) -> Option<WIN32_ERROR> {
    let code = e.raw_os_error()? as u32;
    Some(WIN32_ERROR(if code >> 16 == 0x8007 { code & 0xFFFF } else { code }))
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into()
}

/// Stops at a program that runs from here, or a library one has loaded. Windows would rename their folder all
/// the same, it only refuses to open such a file for writing. Nothing is written.
pub(crate) fn nothing_runs(path: &Path) -> Result<(), Fault> {
    // What cannot be listed cannot be moved either, and that says so itself.
    let files = match list_all(path) {
        Ok(all) if path.is_dir() => all.items.iter().filter(|i| !i.folder).map(|i| path.join(&i.path)).collect(),
        _ => vec![path.to_path_buf()],
    };
    match files.iter().find(|f| is_program(f) && is_busy(f)) {
        Some(file) => Err(Fault::Locked(name(file))),
        None => Ok(()),
    }
}

/// Whether others can run or load it, going by its name.
pub(crate) fn is_program(file: &Path) -> bool {
    let ending = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    ["exe", "dll", "scr", "com", "node", "pyd", "ocx"].contains(&ending.as_str())
}

/// Whether somebody has it open so that it cannot be written, and not just for a moment as virus scanners do.
pub(crate) fn is_busy(file: &Path) -> bool {
    let busy = || {
        let open = OpenOptions::new().write(true).share_mode(7).open(long(file));
        matches!(open.map_err(|e| code(&e)), Err(Some(ERROR_SHARING_VIOLATION | ERROR_USER_MAPPED_FILE)))
    };
    (0..5).all(|k| busy() && (k == 4 || { std::thread::sleep(Duration::from_millis(100)); true }))
}

/// What lies in a folder.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Listing {
    /// Sorted by path, so a folder always comes before what is in it.
    pub items: Vec<Item>,
    /// Links.
    pub skipped: Vec<String>,
    pub caches: Vec<String>,
}

/// Also what a manifest says about a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Item {
    pub path: String,
    pub folder: bool,
    pub size: u64,
    /// In the unit of Windows, 100 ns since 1601. Folders have none.
    pub modified: u64,
    pub attributes: u32,
    /// Empty until copied, and for folders.
    pub sha256: String,
}

impl Listing {
    pub fn bytes(&self) -> u64 {
        self.items.iter().map(|i| i.size).sum()
    }

    /// The first thing that is different in the other listing.
    pub fn difference(&self, other: &Listing) -> Option<String> {
        if self == other {
            return None;
        }
        let missing = |a: &Listing, b: &Listing| a.items.iter().find(|i| !b.items.contains(i)).map(|i| i.path.clone());
        let path = missing(self, other).or_else(|| missing(other, self)).unwrap_or_default();
        Some(name(Path::new(&path)))
    }
}

/// Everything but caches, which a program makes again.
pub(crate) fn list(top: &Path) -> Result<Listing, Fault> {
    look(top, &CACHES)
}

pub(crate) fn list_all(top: &Path) -> Result<Listing, Fault> {
    look(top, &[])
}

/// A single file, as if it were alone in its folder.
pub(crate) fn list_one(file: &Path) -> Result<Listing, Fault> {
    let data = std::fs::symlink_metadata(long(file)).map_err(|e| Fault::reading(file, e))?;
    if is_link(data.file_attributes()) {
        return Ok(Listing { skipped: vec![name(file)], ..Default::default() });
    }
    let (size, modified, attributes) = (data.file_size(), data.last_write_time(), data.file_attributes());
    let item = Item { path: name(file), folder: false, size, modified, attributes, sha256: String::new() };
    Ok(Listing { items: vec![item], ..Default::default() })
}

fn look(top: &Path, caches: &[&str]) -> Result<Listing, Fault> {
    let mut all = Listing::default();
    let mut open = vec![String::new()];
    while let Some(folder) = open.pop() {
        let place = if folder.is_empty() { top.to_path_buf() } else { top.join(&folder) };
        let held = hold(&place).map_err(|r| match r {
            Refusal::Link(_) | Refusal::Elsewhere => Fault::Changed(name(&place)),
            _ => Fault::Unreadable(name(&place)),
        })?;
        let reading = |e| Fault::reading(&place, e);
        for entry in std::fs::read_dir(long(held.path())).map_err(reading)? {
            let entry = entry.map_err(reading)?;
            let data = entry.metadata().map_err(reading)?;
            // A name that is no valid text could not be written down exactly.
            let own = entry.file_name().into_string().map_err(|n| Fault::Unreadable(n.to_string_lossy().into()))?;
            let path = if folder.is_empty() { own.clone() } else { format!(r"{folder}\{own}") };
            let attributes = data.file_attributes();
            let is_folder = attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
            if is_link(attributes) {
                all.skipped.push(path);
            } else if is_folder && caches.contains(&own.to_lowercase().as_str()) {
                all.caches.push(path);
            } else if !is_part(&own) {
                return Err(Fault::Unreadable(own));
            } else {
                let (size, modified) = if is_folder { (0, 0) } else { (data.file_size(), data.last_write_time()) };
                if is_folder {
                    open.push(path.clone());
                }
                all.items.push(Item { path, folder: is_folder, size, modified, attributes, sha256: String::new() });
            }
        }
    }
    all.items.sort_by(|a, b| a.path.cmp(&b.path));
    all.skipped.sort();
    all.caches.sort();
    Ok(all)
}

/// Copies everything in the listing into a new folder. Returns the items with their checksums. `copied` gets the
/// bytes as they are written. `live` also takes what others are writing to, as it is right now.
pub(crate) fn save(
    top: &Path,
    listing: &Listing,
    to: &Path,
    live: bool,
    copied: &mut dyn FnMut(u64),
) -> Result<Vec<Item>, Fault> {
    std::fs::create_dir(long(to)).map_err(|e| Fault::writing(to, e))?;
    let mut copy = |item: &Item| {
        let target = to.join(&item.path);
        if item.folder {
            std::fs::create_dir(long(&target)).map_err(|e| Fault::writing(&target, e))?;
            return Ok(Some(item.clone()));
        }
        let from = top.join(&item.path);
        match file(&from, &target, None, live, copied) {
            Ok(done) => Ok(Some(Item { path: item.path.clone(), ..done })),
            // Nobody may even look into some marks of a running program, and there is nothing in them.
            Err(Fault::Locked(_)) if live && item.size == 0 => {
                File::create_new(long(&target)).map_err(|e| Fault::writing(&target, e))?;
                Ok(Some(Item { sha256: format!("{:x}", Sha256::digest([])), ..item.clone() }))
            }
            Err(Fault::Changed(_)) if live && std::fs::symlink_metadata(long(&from)).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) => Ok(None),
            Err(fault) => Err(fault),
        }
    };
    listing.items.iter().filter_map(|item| copy(item).transpose()).collect()
}

/// The way back, with times and attributes. `like` is a folder whose access rights the new one gets.
pub(crate) fn put_back(from: &Path, items: &[Item], to: &Path, like: Option<&Path>) -> Result<(), Fault> {
    create_folder(to, like)?;
    for item in items {
        let target = to.join(&item.path);
        if item.folder {
            create_folder(&target, like.map(|l| l.join(&item.path)).as_deref())?;
            continue;
        }
        let done = file(&from.join(&item.path), &target, Some(item.modified), false, &mut |_| {})?;
        if (done.size, &done.sha256) != (item.size, &item.sha256) {
            return Err(Fault::Unreadable(format!("{}: damaged", name(&target))));
        }
    }
    // Folders last, and files only once nothing is written to them any more.
    let kept = FILE_ATTRIBUTE_READONLY
        | FILE_ATTRIBUTE_HIDDEN
        | FILE_ATTRIBUTE_SYSTEM
        | FILE_ATTRIBUTE_ARCHIVE
        | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED;
    for item in items.iter().rev() {
        let target = to.join(&item.path);
        let wanted = FILE_FLAGS_AND_ATTRIBUTES(item.attributes) & kept;
        if wanted.0 != 0 {
            let (_text, path) = wide(&target);
            // SAFETY: the text lives until the end of the block.
            unsafe { SetFileAttributesW(path, wanted) }.map_err(|e| Fault::writing(&target, e.into()))?;
        }
    }
    Ok(())
}

/// Copies one file into a new one and reads the copy again. While it is open, nobody can write to the source, except
/// if it is `live`. Then as much is copied as there was at the beginning.
fn file(from: &Path, to: &Path, modified: Option<u64>, live: bool, copied: &mut dyn FnMut(u64)) -> Result<Item, Fault> {
    let reading = |e| Fault::reading(from, e);
    let writing = |e| Fault::writing(to, e);
    let source = open_source(from, live).map_err(reading)?;
    let before = source.metadata().map_err(reading)?;
    if is_link(before.file_attributes()) || !same(&final_path(&source).map_err(reading)?, from) {
        return Err(Fault::Changed(name(from)));
    }
    let mut data = (&source).take(if live { before.file_size() } else { u64::MAX });
    let mut target = File::create_new(long(to)).map_err(writing)?;
    let (mut hash, mut size, mut buffer) = (Sha256::new(), 0, vec![0; 256 * 1024]);
    loop {
        let length = data.read(&mut buffer).map_err(reading)?;
        if length == 0 {
            break;
        }
        hash.update(&buffer[..length]);
        size += length as u64;
        target.write_all(&buffer[..length]).map_err(writing)?;
        copied(length as u64);
    }
    // 0 means that the file has no date. Windows does not take it back, today is close enough.
    if let Some(time) = modified.filter(|t| *t > 0) {
        target.set_modified(system_time(time)).map_err(writing)?;
    }
    // The program is removed right after this. The copy has to survive a power cut.
    target.sync_all().map_err(writing)?;
    drop(target);
    let sha256 = format!("{:x}", hash.finalize());
    let after = source.metadata().map_err(reading)?;
    if !live && (size != after.file_size() || before.last_write_time() != after.last_write_time()) {
        return Err(Fault::Changed(name(from)));
    }
    if checksum(to).map_err(writing)? != (size, sha256.clone()) {
        return Err(Fault::Unreadable(format!("{}: the copy is different", name(to))));
    }
    Ok(Item {
        path: String::new(),
        folder: false,
        size,
        modified: after.last_write_time(),
        attributes: after.file_attributes(),
        sha256,
    })
}

/// Waits a moment if a virus scanner looks at the file.
fn open_source(path: &Path, live: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    let share = if live { FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE } else { FILE_SHARE_READ };
    options.read(true).share_mode(share.0);
    options.custom_flags((FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_SEQUENTIAL_SCAN).0);
    for _ in 0..3 {
        match options.open(long(path)) {
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32) => {
                std::thread::sleep(Duration::from_millis(100));
            }
            done => return done,
        }
    }
    options.open(long(path))
}

fn checksum(path: &Path) -> io::Result<(u64, String)> {
    let (mut file, mut hash) = (File::open(long(path))?, Sha256::new());
    let size = io::copy(&mut file, &mut hash)?;
    Ok((size, format!("{:x}", hash.finalize())))
}

fn system_time(windows: u64) -> SystemTime {
    const TO_1970: u64 = 116_444_736_000_000_000;
    let span = |ticks: u64| Duration::new(ticks / 10_000_000, (ticks % 10_000_000) as u32 * 100);
    match windows.checked_sub(TO_1970) {
        Some(after) => SystemTime::UNIX_EPOCH + span(after),
        None => SystemTime::UNIX_EPOCH - span(TO_1970 - windows),
    }
}

/// Folders of Store apps have access rights of their own that a new folder would not get.
fn create_folder(path: &Path, like: Option<&Path>) -> Result<(), Fault> {
    let writing = |e| Fault::writing(path, e);
    let Some(like) = like.filter(|l| std::fs::symlink_metadata(long(l)).is_ok_and(|d| d.is_dir())) else {
        return std::fs::create_dir(long(path)).map_err(writing);
    };
    let (_from, from) = wide(like);
    let (_to, to) = wide(path);
    let mut size = 0;
    // SAFETY: the first call returns the size, the second fills a buffer of that size. All of it lives until the end.
    unsafe {
        let _ = GetFileSecurityW(from, DACL_SECURITY_INFORMATION.0, None, 0, &mut size);
        let mut rights = vec![0u64; (size as usize).div_ceil(8)];
        let descriptor = PSECURITY_DESCRIPTOR(rights.as_mut_ptr().cast());
        if !GetFileSecurityW(from, DACL_SECURITY_INFORMATION.0, Some(descriptor), size, &mut size).as_bool() {
            return Err(writing(io::Error::last_os_error()));
        }
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        CreateDirectoryW(to, Some(&attributes)).map_err(|e| writing(e.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (tempfile::TempDir, std::path::PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(temp.path()).unwrap();
        let base = real.to_str().unwrap().trim_start_matches(r"\\?\").into();
        (temp, base)
    }

    #[test]
    fn a_folder_swapped_for_a_link_after_the_look_is_not_followed() {
        let (_temp, base) = world();
        for folder in [r"App\Sub", "Victim"] {
            std::fs::create_dir_all(base.join(folder)).unwrap();
            std::fs::write(base.join(folder).join("a.txt"), folder).unwrap();
        }
        let listing = list(&base.join("App")).unwrap();
        std::fs::rename(base.join(r"App\Sub"), base.join("away")).unwrap();
        let mut link = std::process::Command::new("cmd");
        let done = link.args(["/c", "mklink", "/J"]).arg(base.join(r"App\Sub")).arg(base.join("Victim")).output().unwrap();
        assert!(done.status.success());
        let copied = save(&base.join("App"), &listing, &base.join("copy"), false, &mut |_| {});
        assert_eq!(copied, Err(Fault::Changed("a.txt".into())));
        assert!(!base.join(r"copy\Sub\a.txt").exists());
        assert_eq!(listing.difference(&list(&base.join("App")).unwrap()), Some("Sub".into()));
    }

    #[test]
    fn every_change_is_noticed() {
        let (_temp, base) = world();
        std::fs::write(base.join("a.txt"), "one").unwrap();
        let before = list(&base).unwrap();
        assert_eq!(before.difference(&list(&base).unwrap()), None);
        std::fs::write(base.join("a.txt"), "three").unwrap();
        assert_eq!(before.difference(&list(&base).unwrap()), Some("a.txt".into()));
        std::fs::write(base.join("b.txt"), "").unwrap();
        std::fs::remove_file(base.join("a.txt")).unwrap();
        assert!(before.difference(&list(&base).unwrap()).is_some());
    }

    #[test]
    fn a_damaged_copy_is_never_put_back_as_good() {
        let (_temp, base) = world();
        std::fs::create_dir(base.join("App")).unwrap();
        std::fs::write(base.join(r"App\a.txt"), "one").unwrap();
        let items = save(&base.join("App"), &list(&base.join("App")).unwrap(), &base.join("copy"), false, &mut |_| {}).unwrap();
        std::fs::write(base.join(r"copy\a.txt"), "two").unwrap();
        assert!(matches!(put_back(&base.join("copy"), &items, &base.join("back"), None), Err(Fault::Unreadable(_))));
    }

    #[test]
    fn times_survive_to_the_last_digit() {
        for time in [1, 116_444_736_000_000_000, 134_000_000_123_456_789] {
            let (_temp, base) = world();
            let file = std::fs::File::create(base.join("a")).unwrap();
            file.set_modified(system_time(time)).unwrap();
            if time > 1 {
                assert_eq!(file.metadata().unwrap().last_write_time(), time);
            }
            drop(file);
            super::file(&base.join("a"), &base.join("b"), Some(0), false, &mut |_| {}).unwrap();
        }
    }

    #[test]
    fn codes() {
        let coded = |code: WIN32_ERROR| Fault::reading(Path::new(r"C:\x\a.db"), io::Error::from_raw_os_error(code.0 as i32)).code();
        assert_eq!(coded(ERROR_SHARING_VIOLATION), "locked:a.db");
        assert_eq!(coded(ERROR_ACCESS_DENIED), "unreadable");
        assert_eq!(Fault::writing(Path::new("x"), io::Error::from_raw_os_error(112)).code(), "space");
        assert_eq!(Fault::writing(Path::new("x"), windows::core::Error::from(ERROR_DISK_FULL).into()).code(), "space");
    }
}
