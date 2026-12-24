//! Files that programs leave behind and nobody misses. Looks only at places known by name, never searches the disk.

use crate::guard::is_link;
use serde::{Deserialize, Serialize};
use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_LocalAppDataLow, SHEmptyRecycleBinW, SHGetKnownFolderPath, SHQueryRecycleBinW,
    KF_FLAG_DEFAULT, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHQUERYRBINFO,
};

/// Windows itself waits just as long before it calls a temporary file old.
const OLD: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Temp,
    BrowserCaches,
    Updaters,
    Crashes,
    Shaders,
    Bin,
}

const KINDS: [Kind; 6] = [Kind::Temp, Kind::BrowserCaches, Kind::Updaters, Kind::Crashes, Kind::Shaders, Kind::Bin];

impl Kind {
    /// Selected from the start. Without shaders games stutter for a while, and the bin belongs to the person.
    fn usual(self) -> bool {
        !matches!(self, Kind::Shaders | Kind::Bin)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Junk {
    pub id: Kind,
    pub kb: u64,
    pub files: u64,
    pub usual: bool,
    /// Open programs whose files stay.
    pub open: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleaned {
    pub kb: u64,
    pub files: u64,
    /// In use or not allowed.
    pub kept: u64,
}

#[derive(Debug, Clone)]
pub struct Places {
    pub local: PathBuf,
    pub local_low: PathBuf,
    /// Tests must not empty the real one.
    pub bin: bool,
}

impl Places {
    pub fn system() -> Option<Self> {
        let folder = |id| {
            // SAFETY: the text belongs to us and is freed after it was copied.
            unsafe {
                let text = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
                let path = text.to_string().ok().map(PathBuf::from);
                windows::Win32::System::Com::CoTaskMemFree(Some(text.0.cast()));
                path.filter(|p| p.is_absolute())
            }
        };
        Some(Self { local: folder(&FOLDERID_LocalAppData)?, local_low: folder(&FOLDERID_LocalAppDataLow)?, bin: true })
    }
}

/// Folder with the data, its program, its name and whether it is built like Firefox.
const BROWSERS: &[(&str, &str, &str, bool)] = &[
    (r"Google\Chrome\User Data", "chrome.exe", "Chrome", false),
    (r"Microsoft\Edge\User Data", "msedge.exe", "Edge", false),
    (r"BraveSoftware\Brave-Browser\User Data", "brave.exe", "Brave", false),
    (r"Vivaldi\User Data", "vivaldi.exe", "Vivaldi", false),
    (r"Opera Software\Opera Stable", "opera.exe", "Opera", false),
    (r"Mozilla\Firefox\Profiles", "firefox.exe", "Firefox", true),
    (r"zen\Profiles", "zen.exe", "Zen", true),
];

const SHADERS: &[&str] = &[
    "D3DSCache", r"AMD\DxCache", r"AMD\DxcCache", r"AMD\VkCache", r"AMD\GLCache", r"NVIDIA\DXCache", r"NVIDIA\GLCache",
];

/// One thing that goes as a whole or file by file.
enum Target {
    /// Everything in this folder, the folder itself stays.
    Inside(PathBuf),
    /// A file or a folder. Stays whole if a single file in it is in use.
    Whole(PathBuf),
}

/// `running`: file names of all open programs. What has nothing to offer is left out.
pub fn find(places: &Places, running: &[String]) -> Vec<Junk> {
    let one = |id: Kind| {
        if id == Kind::Bin {
            let (kb, files) = places.bin.then(bin).flatten()?;
            return Some(Junk { id, kb, files, usual: false, open: vec![] });
        }
        let (targets, open) = targets(id, places, running);
        let mut files = Vec::new();
        for target in targets {
            match target {
                Target::Inside(path) | Target::Whole(path) => list(&path, &mut files),
            }
        }
        let bytes: u64 = files.iter().map(|(_, size)| size).sum();
        Some(Junk { id, kb: bytes.div_ceil(1024), files: files.len() as u64, usual: id.usual(), open })
    };
    KINDS.into_iter().filter_map(one).filter(|j| j.kb > 0 || !j.open.is_empty()).collect()
}

/// Looks again instead of trusting what the page has shown. Cannot be undone.
pub fn clean(places: &Places, running: &[String], kinds: &[Kind]) -> Cleaned {
    let mut done = Cleaned::default();
    for kind in KINDS.into_iter().filter(|k| kinds.contains(k)) {
        if kind == Kind::Bin {
            let before = places.bin.then(bin).flatten().unwrap_or_default();
            // SAFETY: plain call for all drives, without a window of its own.
            let emptied = places.bin
                && unsafe {
                    SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND)
                }
                .is_ok();
            if emptied {
                done.kb += before.0;
                done.files += before.1;
            } else {
                done.kept += before.1;
            }
            continue;
        }
        let mut bytes = 0;
        for target in targets(kind, places, running).0 {
            match target {
                Target::Inside(folder) => empty(&folder, &mut bytes, &mut done),
                Target::Whole(path) => whole(&path, &mut bytes, &mut done),
            }
        }
        done.kb += bytes.div_ceil(1024);
    }
    done
}

fn targets(kind: Kind, places: &Places, running: &[String]) -> (Vec<Target>, Vec<String>) {
    let local = &places.local;
    let inside = |paths: Vec<PathBuf>| paths.into_iter().filter(|p| is_folder(p)).map(Target::Inside).collect();
    match kind {
        Kind::Temp => (children(&local.join("Temp")).into_iter().filter(|p| is_old(p)).map(Target::Whole).collect(), vec![]),
        Kind::Crashes => {
            let reports = local.join(r"Microsoft\Windows\WER");
            (inside(vec![local.join("CrashDumps"), reports.join("ReportArchive"), reports.join("ReportQueue")]), vec![])
        }
        Kind::Shaders => {
            let mut folders: Vec<_> = SHADERS.iter().map(|s| local.join(s)).collect();
            folders.push(places.local_low.join(r"Intel\ShaderCache"));
            (inside(folders), vec![])
        }
        Kind::Updaters => {
            let folders = children(local).into_iter().filter(|p| is_updater(p));
            (folders.map(Target::Inside).collect(), vec![])
        }
        Kind::BrowserCaches => {
            let (mut folders, mut open) = (vec![], vec![]);
            for (data, file, name, gecko) in BROWSERS {
                let found: Vec<_> = caches(&local.join(data), *gecko).into_iter().filter(|p| is_folder(p)).collect();
                if found.is_empty() {
                } else if running.iter().any(|r| r.eq_ignore_ascii_case(file)) {
                    open.push(name.to_string());
                } else {
                    folders.extend(found);
                }
            }
            (inside(folders), open)
        }
        Kind::Bin => (vec![], vec![]),
    }
}

/// Only copies of pages and pictures. Cookies, history and what sites store themselves lie elsewhere.
fn caches(data: &Path, gecko: bool) -> Vec<PathBuf> {
    if gecko {
        return children(data).into_iter().map(|profile| profile.join("cache2")).collect();
    }
    let name = |p: &PathBuf| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut profiles: Vec<_> = children(data)
        .into_iter()
        .filter(|p| name(p) == "Default" || name(p).starts_with("Profile ") || name(p) == "Guest Profile")
        .collect();
    profiles.push(data.into());
    profiles.iter().flat_map(|p| ["Cache", "Code Cache", "GPUCache"].map(|c| p.join(c))).collect()
}

/// Many apps keep the installer of their last update in a folder of its own. Anything else in it and it stays.
fn is_updater(path: &Path) -> bool {
    let known = |p: &PathBuf| {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        matches!(name.as_str(), "installer.exe" | "current.blockmap") && !is_folder(p) || name == "pending" && is_folder(p)
    };
    let inside = children(path);
    path.to_string_lossy().ends_with("-updater") && is_folder(path) && !inside.is_empty() && inside.iter().all(known)
}

/// The entries of a folder without links. Empty if it is a link itself or cannot be read.
fn children(folder: &Path) -> Vec<PathBuf> {
    if !is_folder(folder) {
        return vec![];
    }
    let Ok(entries) = std::fs::read_dir(folder) else { return vec![] };
    entries.filter_map(|e| Some(e.ok()?.path())).filter(|p| look(p).is_some()).collect()
}

/// `None` for links and for what is gone.
fn look(path: &Path) -> Option<Metadata> {
    std::fs::symlink_metadata(path).ok().filter(|d| !is_link(d.file_attributes()))
}

fn is_folder(path: &Path) -> bool {
    look(path).is_some_and(|d| d.is_dir())
}

fn list(path: &Path, files: &mut Vec<(PathBuf, u64)>) {
    match look(path) {
        Some(data) if data.is_dir() => children(path).iter().for_each(|p| list(p, files)),
        Some(data) => files.push((path.into(), data.file_size())),
        None => {}
    }
}

/// Nothing in it was made or changed lately. In doubt it counts as new.
fn is_old(path: &Path) -> bool {
    let long_ago = |time: std::io::Result<SystemTime>| time.is_ok_and(|t| t.elapsed().is_ok_and(|e| e > OLD));
    let Some(data) = look(path) else { return false };
    if !long_ago(data.modified()) || !long_ago(data.created()) {
        return false;
    }
    if !data.is_dir() {
        return true;
    }
    // A link inside or a folder that cannot be read: leave it alone.
    let Ok(entries) = std::fs::read_dir(path) else { return false };
    entries.into_iter().all(|e| e.is_ok_and(|e| is_old(&e.path())))
}

fn empty(folder: &Path, bytes: &mut u64, done: &mut Cleaned) {
    for path in children(folder) {
        let Some(data) = look(&path) else { continue };
        if data.is_dir() {
            empty(&path, bytes, done);
            let _ = std::fs::remove_dir(&path);
        } else if std::fs::remove_file(&path).is_ok() {
            *bytes += data.file_size();
            done.files += 1;
        } else {
            done.kept += 1;
        }
    }
}

/// Renaming fails while anything in it is open, so nothing is ever half gone.
fn whole(path: &Path, bytes: &mut u64, done: &mut Cleaned) {
    let mut files = Vec::new();
    list(path, &mut files);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".janitor");
    let aside = path.with_file_name(name);
    if look(&aside).is_some() || std::fs::rename(path, &aside).is_err() {
        done.kept += files.len() as u64;
        return;
    }
    let folder = is_folder(&aside);
    let gone = if folder { std::fs::remove_dir_all(&aside) } else { std::fs::remove_file(&aside) };
    if gone.is_ok() {
        *bytes += files.iter().map(|(_, size)| size).sum::<u64>();
        done.files += files.len() as u64;
    } else {
        // For example read-only files. What is left goes back to its name.
        let _ = std::fs::rename(&aside, path);
        let mut left = Vec::new();
        list(path, &mut left);
        let sum = |files: &[(PathBuf, u64)]| files.iter().map(|(_, size)| size).sum::<u64>();
        *bytes += sum(&files).saturating_sub(sum(&left));
        done.files += (files.len() - left.len().min(files.len())) as u64;
        done.kept += left.len() as u64;
    }
}

/// KB and number of files of all drives together.
fn bin() -> Option<(u64, u64)> {
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // SAFETY: the structure carries its own length.
    unsafe { SHQueryRecycleBinW(None, &mut info) }.ok()?;
    let (size, count) = (info.i64Size, info.i64NumItems);
    Some((u64::try_from(size).ok()?.div_ceil(1024), u64::try_from(count).ok()?))
}
