//! What a removed program left behind, with a reason for each find. Only looks. Being generous is right for a
//! backup, here it would be wrong: a similar name never proves anything.

use crate::backup::Error;
use crate::guard::{self, is_link, is_part, Refusal};
use crate::search::{self, simple, Names, Places, Source, GENERIC};
use crate::{copy, msi, tree};
use janitor_core::location::{clean, folder_of, is_inside};
use janitor_core::model::{Kind as Installer, Program, Removal, Root};
use janitor_core::registry::Branch;
use janitor_core::traits::{command_file, shortcut_target};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::io::ErrorKind::NotFound;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;

/// Only programs have these.
const PROGRAM_FILES: [&str; 25] = [
    "exe", "dll", "sys", "msi", "msp", "mst", "pak", "asar", "ocx", "ax", "cpl", "drv", "inf", "cat", "pdb", "mui", "pyd",
    "node", "winmd", "log", "etl", "dmp", "mdmp", "hdmp", "tmp",
];

/// What people make themselves. Outside of the places for programs a folder with one of these is out of reach.
const PERSONAL: [&str; 44] = [
    "jpg", "jpeg", "png", "heic", "heif", "tif", "tiff", "raw", "cr2", "cr3", "nef", "arw", "dng", "psd", "ai", "mp4",
    "mov", "mkv", "avi", "wmv", "webm", "m4v", "mp3", "wav", "flac", "m4a", "ogg", "doc", "docx", "xls", "xlsx", "ppt",
    "pptx", "odt", "ods", "odp", "pdf", "rtf", "one", "pst", "kdbx", "blend", "prproj", "epub",
];

/// More would not help anybody, and a backup has to stay readable.
const MOST_FILES: usize = 20_000;

/// What only the program could tell about itself. Collected before it goes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Traces {
    /// The folder its entry named.
    pub home: Option<String>,
    /// Folders the program named itself, such as the one its updates come through.
    pub named: Vec<String>,
    /// What Windows Installer put there for this program alone.
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Folder,
    File,
    Key,
    Autostart,
    Shortcut,
    /// The uninstall entry itself.
    Entry,
}

/// How sure it is. Only `Sure` is ever chosen from the start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Sure,
    /// Settings and sign-ins. Only a person decides about them.
    Settings,
    Unclear,
    /// Shown, but nobody can choose it.
    Untouched,
}

/// What it is for the one who clears it away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    Path(PathBuf),
    Key(Branch),
    Value(Branch, String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Find {
    pub kind: Kind,
    pub path: String,
    pub kb: u64,
    pub group: Group,
    /// `home`, `named`, `installer`, `installerFolder`, `starts:<file>`, `name` or `similar`.
    pub why: String,
    /// Why it is not chosen: `other:<file>`, `personal:<file>`, `link:<name>`, `vendor:<folder>`, `common`,
    /// `shared:<program>`, `unreadable` or `rights`.
    pub but: Option<String>,
    /// Only administrators may move it.
    pub machine: bool,
    #[serde(skip)]
    pub(crate) target: Target,
}

impl Find {
    /// Names it in a list that is made anew. Never a path, nobody could do anything with it.
    pub fn mark(&self) -> String {
        let text = format!("{:?} {}", self.kind, self.path.to_lowercase());
        Sha256::digest(text)[..8].iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Names of files in it, the ones at the top first. Says a lot about a folder and nothing about what is in them.
    pub fn names(&self, most: usize) -> Vec<String> {
        let mut names = Vec::new();
        let mut folders = VecDeque::from_iter((self.kind == Kind::Folder).then(|| PathBuf::from(&self.path)));
        while let Some(folder) = folders.pop_front() {
            let entries = std::fs::read_dir(&folder).into_iter().flatten().flatten();
            for entry in entries {
                // Never through a link: `file_type` does not follow it.
                match entry.file_type() {
                    Ok(t) if t.is_file() => names.push(entry.file_name().to_string_lossy().into_owned()),
                    Ok(t) if t.is_dir() => folders.push_back(entry.path()),
                    _ => {}
                }
                if names.len() == most {
                    return names;
                }
            }
        }
        names
    }

    /// Only to look at, with a code that says why.
    pub fn out_of_reach(self, but: &str) -> Self {
        Self { group: Group::Untouched, but: Some(but.into()), ..self }
    }
}

impl Traces {
    /// Before the program goes.
    pub fn of(program: &Program, places: &Places) -> Self {
        if program.id.root == Root::Store {
            return Self::default();
        }
        // Where the entry names no folder, a missing uninstaller still says where it was.
        let beside = || {
            let missing = program.removal == Removal::NoUninstaller;
            let own = |f: &String| missing && places.is_for_programs(f) && !places.is_shared(f);
            folder_of(None, program.command.as_deref()).filter(own)
        };
        let home = program.location.as_deref().and_then(clean).or_else(beside);
        let named = home.iter().filter_map(|h| updates_folder(Path::new(h), places)).collect();
        let files = if program.kind == Installer::Msi { msi::files_of(&program.id.name) } else { vec![] };
        Self { home, named, files: files.into_iter().take(MOST_FILES).collect() }
    }

    /// Whether this file was one of the program.
    fn had(&self, file: &str) -> bool {
        let named = || self.files.iter().any(|f| f.eq_ignore_ascii_case(file));
        self.home.as_ref().is_some_and(|h| is_inside(file, h)) || named()
    }
}

/// Programs made with Electron name the folder their updates come through.
fn updates_folder(home: &Path, places: &Places) -> Option<String> {
    let text = std::fs::read_to_string(home.join(r"resources\app-update.yml")).ok()?;
    let name = text.lines().find_map(|l| l.strip_prefix("updaterCacheDirName:"))?.trim().trim_matches(['"', '\'']);
    let folder = places.local.join(name);
    let own = is_part(name) && !GENERIC.contains(&simple(name).as_str()) && places.local.is_absolute();
    (own && guard::check_target(&folder, &places.protected, &[]).is_ok()).then(|| folder.to_string_lossy().into_owned())
}

/// Sorted by how sure it is. Only for programs that are gone.
pub fn find(program: &Program, traces: &Traces, others: &[Program], places: &Places) -> Vec<Find> {
    let homes = others.iter().flat_map(|o| folders_of(o).into_iter().map(|f| (f, o.name.as_str()))).collect();
    let look = Look { traces, others, homes, places };
    let home = traces.home.as_deref().and_then(clean);
    let names = Names::of(program, places);
    let mut found: Vec<Find> = home.iter().filter_map(|h| look.folder(Path::new(h), "home")).collect();
    for find in &mut found {
        // Nobody named this one, so it is a hint and no proof.
        if program.location.is_none() && program.removal == Removal::NoUninstaller {
            (find.group, find.why) = (find.group.max(Group::Unclear), "installerFolder".into());
        }
        // Launchers name the folder of their vendor, and its other programs lie there too.
        if find.group == Group::Sure && names.is_vendor(last(&find.path)) {
            (find.group, find.but) = (Group::Unclear, Some(format!("vendor:{}", last(&find.path))));
        }
    }
    for folder in &traces.named {
        // The program named it for its own files, so whatever is in it is one of those.
        found.extend(look.folder(Path::new(folder), "named").map(|f| match f.group {
            Group::Unclear => Find { group: Group::Sure, but: None, ..f },
            _ => f,
        }));
    }
    found.extend(look.installed());
    found.extend(look.autostart());
    found.extend(places.menus.iter().flat_map(|menu| look.dead_in(menu, 0).0));
    found.extend(look.settings(program, home.as_deref()));
    let mut once: Vec<Find> = Vec::new();
    for find in found {
        // Nothing twice, and nothing inside of something else.
        let covers = |f: &Find| match (&f.target, &find.target) {
            (Target::Path(a), Target::Path(b)) => is_inside(&b.to_string_lossy(), &a.to_string_lossy()),
            (a, b) => a == b,
        };
        if !once.iter().any(covers) {
            once.push(find);
        }
    }
    for find in &mut once {
        let common = |p: &PathBuf| places.common.iter().any(|c| is_inside(&p.to_string_lossy(), &c.to_string_lossy()));
        if matches!(&find.target, Target::Path(path) if find.group == Group::Sure && common(path)) {
            (find.group, find.but) = (Group::Unclear, Some("common".into()));
        }
    }
    once.sort_by(|a, b| (a.group, &a.path).cmp(&(b.group, &b.path)));
    once
}

/// The same as `find`, but proves first that the program is gone. `all` is the list of programs as it is now.
pub fn of_removed(program: &Program, traces: &Traces, all: &[Program], places: &Places) -> Result<Vec<Find>, Error> {
    // Its folder is no leftover while anything could still remove or use it.
    if all.iter().any(|p| p.id == program.id && p.removal != Removal::EntryOnly) {
        return Err(Error::StillThere);
    }
    let others: Vec<Program> = all.iter().filter(|p| p.id != program.id).cloned().collect();
    Ok(find(program, traces, &others, places))
}

/// Where a program lies, also if its entry does not say so.
fn folders_of(program: &Program) -> Vec<String> {
    let above = |file: String| Some(file.rsplit_once('\\')?.0.to_string());
    let picture = |text: &str| clean(text.rsplit_once(',').map_or(text, |(file, _)| file).trim_matches('"'));
    let command = program.command.as_deref().and_then(command_file).and_then(above);
    let icon = program.icon_source.as_deref().and_then(picture).and_then(above);
    program.location.as_deref().and_then(clean).into_iter().chain(command).chain(icon).collect()
}

struct Look<'a> {
    traces: &'a Traces,
    others: &'a [Program],
    /// Folders of the others, with their names.
    homes: Vec<(String, &'a str)>,
    places: &'a Places,
}

impl Look<'_> {
    fn find(&self, kind: Kind, target: Target, why: impl Into<String>) -> Find {
        let hive = |b: &Branch| if b.machine { "HKLM" } else { "HKCU" };
        let (path, machine) = match &target {
            Target::Path(path) => {
                let path = path.to_string_lossy().into_owned();
                let machine = self.places.machine.iter().any(|m| is_inside(&path, &m.to_string_lossy()));
                (path, machine)
            }
            Target::Key(key) => (format!(r"{}\{}", hive(key), key.path), key.machine),
            Target::Value(key, name) => (format!(r"{}\{}\{name}", hive(key), key.path), key.machine),
        };
        Find { kind, path, kb: 0, group: Group::Sure, why: why.into(), but: None, machine, target }
    }

    fn check(&self, path: &Path) -> Result<PathBuf, Refusal> {
        let homes: Vec<String> = self.homes.iter().map(|(h, _)| h.clone()).collect();
        guard::check(path, &self.places.protected, &homes)
    }

    /// A folder something hard points to. `None` if it is not there or no place of its own.
    fn folder(&self, folder: &Path, why: &str) -> Option<Find> {
        let find = |path: &Path| self.find(Kind::Folder, Target::Path(path.into()), why);
        match self.check(folder) {
            Ok(path) if path.is_dir() => {
                let (group, but) = self.judge(&path);
                Some(Find { kb: size_kb(&path), group, but, ..find(&path) })
            }
            Err(Refusal::OtherProgram(other)) if folder.is_dir() => {
                let name = self.homes.iter().find(|(h, _)| h.eq_ignore_ascii_case(&other)).map_or(other.as_str(), |(_, n)| n);
                Some(Find { group: Group::Untouched, but: Some(format!("shared:{name}")), ..find(folder) })
            }
            _ => None,
        }
    }

    /// What lies in the folder decides whether it is only the program.
    fn judge(&self, folder: &Path) -> (Group, Option<String>) {
        let Ok(all) = copy::list(folder) else { return (Group::Untouched, Some("unreadable".into())) };
        let top = folder.to_string_lossy();
        let files = || all.items.iter().filter(|i| !i.folder).map(|i| i.path.as_str());
        let personal = |path: &&str| PERSONAL.contains(&ending(path).as_str());
        if let Some(path) = files().find(personal).filter(|_| !self.places.is_for_programs(&top)) {
            return (Group::Untouched, Some(format!("personal:{}", last(path))));
        }
        if let Some(link) = all.skipped.first() {
            return (Group::Unclear, Some(format!("link:{}", last(link))));
        }
        let own = |path: &str| {
            let full = format!(r"{top}\{path}");
            PROGRAM_FILES.contains(&ending(path).as_str())
                || is_inno(last(path))
                || self.traces.files.iter().any(|f| f.eq_ignore_ascii_case(&full))
        };
        match files().find(|path| !own(path)) {
            Some(path) => (Group::Unclear, Some(format!("other:{}", last(path)))),
            None => (Group::Sure, None),
        }
    }

    /// Files Windows Installer forgot, and the folder it had filled if the entry named none.
    fn installed(&self) -> Vec<Find> {
        let shared = tree::numbers(&self.places.shared_files);
        let file = |file: &String| {
            let path = self.check(Path::new(file)).ok()?;
            let data = std::fs::symlink_metadata(&path).ok()?;
            let users = shared.iter().find(|(name, _)| name.eq_ignore_ascii_case(file)).map_or(0, |(_, n)| *n);
            let kb = data.len().div_ceil(1024);
            (data.is_file() && users < 2).then(|| Find { kb, ..self.find(Kind::File, Target::Path(path), "installer") })
        };
        let folder = common_folder(&self.traces.files).filter(|f| self.traces.home.is_none() && self.places.is_for_programs(f));
        let hint = folder.and_then(|f| self.folder(Path::new(&f), "installerFolder"));
        let hint = hint.map(|f| Find { group: f.group.max(Group::Unclear), ..f });
        hint.into_iter().chain(self.traces.files.iter().filter_map(file)).collect()
    }

    /// The file it would start was one of the program and is missing.
    fn is_dead(&self, file: &str) -> bool {
        self.traces.had(file) && matches!(std::fs::symlink_metadata(file), Err(e) if e.kind() == NotFound)
    }

    fn autostart(&self) -> Vec<Find> {
        let mut found = Vec::new();
        for run in &self.places.runs {
            for (name, command) in tree::texts(run) {
                if let Some(file) = command_file(&command).filter(|f| self.is_dead(f)) {
                    let why = format!("starts:{}", last(&file));
                    found.push(self.find(Kind::Autostart, Target::Value(run.clone(), name), why));
                }
            }
        }
        found
    }

    /// The dead shortcuts in a folder of the start menu, and whether there is nothing else in it.
    fn dead_in(&self, folder: &Path, depth: u8) -> (Vec<Find>, bool) {
        let (mut found, mut only) = (Vec::new(), depth > 0);
        let Ok(entries) = std::fs::read_dir(folder) else { return (found, false) };
        for entry in entries {
            let Some((path, data)) = entry.ok().and_then(|e| Some((e.path(), e.metadata().ok()?))) else {
                only = false;
                continue;
            };
            let attributes = data.file_attributes();
            if is_link(attributes) {
                only = false;
            } else if attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
                let (below, all) = if depth < 3 { self.dead_in(&path, depth + 1) } else { (vec![], false) };
                let own = guard::check(&path, &self.places.protected, &[]).is_ok();
                match below.first().filter(|_| all && own).map(|f| f.why.clone()) {
                    Some(why) => found.push(self.find(Kind::Folder, Target::Path(path), why)),
                    None => {
                        only = false;
                        found.extend(below);
                    }
                }
            } else {
                let link = path.to_str().filter(|p| ending(p) == "lnk").and_then(shortcut_target);
                match link.and_then(|t| clean(&t)).filter(|t| self.is_dead(t)) {
                    Some(target) => {
                        let why = format!("starts:{}", last(&target));
                        found.push(self.find(Kind::Shortcut, Target::Path(path), why));
                    }
                    None => only = false,
                }
            }
        }
        (found, only)
    }

    /// Never sure: they may hold what somebody still wants, or belong to somebody else.
    fn settings(&self, program: &Program, home: Option<&str>) -> Vec<Find> {
        let store = program.id.root == Root::Store;
        let names = Names::of(program, self.places);
        let others: Vec<(Names, &str)> = self.others.iter().map(|o| (Names::of(o, self.places), o.name.as_str())).collect();
        let mut found = Vec::new();
        for (path, source) in search::settings_with_names(program, self.places) {
            let find = match source {
                Source::Folder(folder) => {
                    let text = folder.to_string_lossy().into_owned();
                    let overlaps = home.is_some_and(|h| is_inside(&text, h) || is_inside(h, &text));
                    let whole = guard::check(&folder, &self.places.protected, &[]).ok().filter(|_| !overlaps);
                    let Some(folder) = whole else { continue };
                    Find { kb: size_kb(&folder), ..self.find(Kind::Folder, Target::Path(folder), "") }
                }
                Source::Key(path) => self.find(Kind::Key, Target::Key(Branch { machine: false, path }), ""),
            };
            let exact = store || names.is_exact(&path);
            let shared = others.iter().find(|(other, _)| !store && other.may_use(&path)).map(|(_, name)| name);
            let group = match shared {
                Some(_) => Group::Untouched,
                None if exact => Group::Settings,
                None => Group::Unclear,
            };
            let why = if exact { "name" } else { "similar" }.into();
            found.push(Find { group, why, but: shared.map(|name| format!("shared:{name}")), ..find });
        }
        found
    }
}

pub(crate) fn last(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

fn ending(path: &str) -> String {
    last(path).rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase())
}

/// Inno keeps its own list next to the uninstaller, `unins000.dat`.
fn is_inno(name: &str) -> bool {
    let name = name.to_lowercase();
    let number = name.strip_prefix("unins").and_then(|n| n.strip_suffix(".dat").or(n.strip_suffix(".msg")));
    number.is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The deepest folder that holds all of these files.
fn common_folder(files: &[String]) -> Option<String> {
    let mut parts: Vec<&str> = files.first()?.rsplit_once('\\')?.0.split('\\').collect();
    for file in files {
        let folder = file.rsplit_once('\\')?.0;
        let same = folder.split('\\').zip(&parts).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count();
        parts.truncate(same);
    }
    (parts.len() > 1).then(|| parts.join("\\"))
}

/// All files in it, caches too. Follows no links.
fn size_kb(folder: &Path) -> u64 {
    fn bytes(folder: &Path) -> u64 {
        let Ok(entries) = std::fs::read_dir(folder) else { return 0 };
        let each = entries.flatten().filter_map(|e| Some((e.path(), e.metadata().ok()?)));
        each.map(|(path, data)| if data.is_dir() { bytes(&path) } else { data.len() }).sum()
    }
    bytes(folder).div_ceil(1024)
}
