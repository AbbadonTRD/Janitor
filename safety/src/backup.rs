//! Saves a program's uninstall entry and settings, and puts settings back. Nothing is ever overwritten.

use crate::copy::{self, Fault, Item, Listing};
use crate::guard::{self, is_part, long, wide, Refusal};
use crate::leftovers::{self, Find, Traces};
use crate::search::{self, Place, Places, Spot};
use crate::shelf::{Kept, Shelf};
use crate::tree::{self, Tree};
use janitor_core::location::is_inside;
use janitor_core::model::{Program, ProgramId, RawEntry, Root};
use janitor_core::registry::{self, Branch, Roots};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, MoveFileExW, MOVEFILE_WRITE_THROUGH};

const VERSION: u32 = 1;
const MANIFEST: &str = "manifest.json";
/// Copied settings, one folder per program.
const DATA: &str = "data";
/// `DATA` while the backup is being deleted.
const REMOVING: &str = "data.removing";
/// What lay in the way when settings were put back.
const REPLACED: &str = "replaced";
/// Where the content of a slot in `REPLACED` belongs.
const NOTE: &str = "place.json";
const RESTORED: &str = "restored-";
/// Leftovers that were cleared away.
const CLEARED: &str = "cleared";
/// Always stays free on the drive.
pub(crate) const RESERVE_KB: u64 = 2 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("there is no backup {0}")]
    NoBackup(i64),
    #[error("the backup does not contain this program")]
    NoProgram,
    #[error("the backup contains no settings of this program")]
    NoSettings,
    #[error("a backup with this number exists already")]
    Exists,
    #[error("not usable: {0}")]
    Invalid(String),
    #[error("needs administrator rights")]
    NeedsHelper,
    #[error("it changed since the backup")]
    Changed,
    /// The program is still running.
    #[error("in use: {0}")]
    Locked(String),
    #[error("not enough free space")]
    Space,
    #[error("damaged or unreadable: {0}")]
    Damaged(String),
    #[error("the app has to be installed first")]
    NotInstalled,
    #[error("it is still installed")]
    StillThere,
    /// Something else lies there by now.
    #[error("the place is taken")]
    Taken,
    /// A copy could not say where it led.
    #[error("a link: {0}")]
    Link(String),
    /// Moving is only safe within one drive.
    #[error("the backup lies on another drive than the settings")]
    OtherDrive,
    /// Going back failed as well. Nothing is lost, what lay there is at this place.
    #[error("stopped halfway, the settings of before are in {0}")]
    Halfway(String),
    #[error("refused: {0}")]
    Refused(#[from] Refusal),
    #[error("registry: {0}")]
    Registry(tree::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl Error {
    /// What the interface has a text for.
    pub fn code(&self) -> String {
        let code = match self {
            Error::Locked(name) => return format!("locked:{name}"),
            Error::Link(name) => return format!("link:{name}"),
            Error::Halfway(place) => return format!("halfway:{place}"),
            Error::NoBackup(_) | Error::NoProgram => "noBackup",
            Error::NoSettings => "noSettings",
            Error::NeedsHelper => "needsSetup",
            Error::Changed => "changed",
            Error::Space => "space",
            Error::NotInstalled => "notInstalled",
            Error::StillThere => "stillThere",
            Error::Taken => "taken",
            Error::OtherDrive => "otherDrive",
            Error::Refused(Refusal::Missing) | Error::Registry(tree::Error::Missing) => "gone",
            Error::Refused(_) | Error::Registry(tree::Error::Link) => "refused",
            Error::Exists | Error::Invalid(_) | Error::Damaged(_) | Error::Registry(_) | Error::Io(_) => "unreadable",
        };
        code.into()
    }
}

impl From<tree::Error> for Error {
    fn from(e: tree::Error) -> Self {
        match e {
            tree::Error::Changed => Error::Changed,
            e => Error::Registry(e),
        }
    }
}

impl From<Fault> for Error {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Locked(name) => Error::Locked(name),
            Fault::Changed(_) => Error::Changed,
            Fault::Space => Error::Space,
            Fault::Unreadable(what) => Error::Damaged(what),
        }
    }
}

pub struct Backups {
    folder: PathBuf,
    places: Places,
    roots: Roots,
    reserve_kb: u64,
}

pub struct Report {
    pub saved: Vec<ProgramId>,
    /// `locked:<file name>`, `space` or `unreadable`.
    pub failed: Vec<(ProgramId, String)>,
    pub size_kb: u64,
}

pub struct Saved {
    pub id: i64,
    pub at: String,
    pub size_kb: u64,
    pub programs: Vec<SavedProgram>,
    pub cleared: Vec<Kept>,
}

pub struct SavedProgram {
    pub program: Program,
    pub has_settings: bool,
    pub restored: bool,
    /// Links that belong to the settings. What they lead to is not in the backup.
    pub skipped: Vec<String>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    version: u32,
    id: i64,
    at: String,
    size_kb: u64,
    programs: Vec<Entry>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    program: Program,
    /// Store apps have none.
    uninstall: Option<Tree>,
    folders: Vec<Folder>,
    keys: Vec<Key>,
    skipped: Vec<String>,
    caches: Vec<String>,
    /// Not in backups from before version 0.4.
    #[serde(default)]
    traces: Option<Traces>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Folder {
    place: Place,
    path: String,
    items: Vec<Item>,
}

/// Below `Places::software`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Key {
    path: String,
    tree: Tree,
}

/// Lies next to what was moved aside.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Aside {
    place: String,
    tree: Option<Tree>,
}

impl Entry {
    fn has_settings(&self) -> bool {
        !self.folders.is_empty() || !self.keys.is_empty()
    }

    /// No path in it leads anywhere but down.
    fn is_sound(&self) -> bool {
        let down = |path: &str| path.split('\\').all(is_part);
        let short = |path: &str| path.split('\\').count() <= 2;
        self.folders.iter().all(|f| short(&f.path) && down(&f.path) && f.items.iter().all(|i| down(&i.path)))
            && self.keys.iter().all(|k| short(&k.path) && k.path.split('\\').all(tree::is_name))
    }
}

impl Backups {
    pub fn new(folder: PathBuf, places: Places, roots: Roots) -> Self {
        Self { folder, places, roots, reserve_kb: RESERVE_KB }
    }

    /// Leaves more than 2 GB free. Less is not possible.
    pub fn keep_free_kb(self, kb: u64) -> Self {
        Self { reserve_kb: kb.max(RESERVE_KB), ..self }
    }

    /// Size of what would be saved without caches. `None` if no settings were found.
    pub fn settings_kb(&self, program: &Program) -> Option<u64> {
        let bytes = |source| match source {
            search::Source::Folder(path) if self.is_own(&path) => 0,
            search::Source::Folder(path) => copy::list(&path).map_or(0, |l| l.bytes()),
            search::Source::Key(path) => {
                let tree = tree::read(&Branch { machine: false, path });
                tree.map_or(0, |t| t.nodes.iter().flat_map(|n| &n.values).map(|v| v.data.len() as u64).sum())
            }
        };
        let sources = search::settings_of(program, &self.places);
        (!sources.is_empty()).then(|| sources.into_iter().map(bytes).sum::<u64>().div_ceil(1024))
    }

    pub fn free_kb(&self) -> u64 {
        free_kb(&self.folder)
    }

    /// Copies and verifies. `at` is local time `YYYY-MM-DDTHH:MM:SS`. A program that cannot be saved lands in
    /// `failed`, the others go on. If none can be saved, there is a report but no backup. `step` gets the program
    /// and how many of its bytes are copied.
    pub fn create(
        &self,
        id: i64,
        at: &str,
        programs: &[Program],
        step: &mut dyn FnMut(&ProgramId, u64, u64),
    ) -> Result<Report, Error> {
        if id <= 0 || !is_time(at) || !self.folder.is_absolute() {
            return Err(Error::Invalid(format!("{id}, {at}")));
        }
        std::fs::create_dir_all(long(&self.folder))?;
        let held = guard::hold(&self.folder)?;
        let (done, partial) = (held.path().join(id.to_string()), held.path().join(format!("{id}.partial")));
        if exists(&done)? {
            return Err(Error::Exists);
        }
        // Fails if there is one from a crash. It may belong to somebody, so it stays.
        std::fs::create_dir(long(&partial)).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => Error::Exists,
            _ => e.into(),
        })?;
        let report = self.fill(&partial, id, at, programs, step);
        let finished = match &report {
            Ok(report) if !report.saved.is_empty() => shift(&partial, &done),
            _ => Err(Error::NoProgram),
        };
        if finished.is_err() {
            let _ = std::fs::remove_dir_all(long(&partial));
        }
        match report {
            Ok(report) if !report.saved.is_empty() => finished.map(|()| report),
            report => report,
        }
    }

    fn fill(
        &self,
        partial: &Path,
        id: i64,
        at: &str,
        programs: &[Program],
        step: &mut dyn FnMut(&ProgramId, u64, u64),
    ) -> Result<Report, Error> {
        std::fs::create_dir(partial.join(DATA))?;
        let mut report = Report { saved: vec![], failed: vec![], size_kb: 0 };
        let mut manifest = Manifest { version: VERSION, id, at: at.into(), size_kb: 0, programs: vec![] };
        let mut bytes = 0;
        for program in programs {
            if report.saved.contains(&program.id) || report.failed.iter().any(|(id, _)| *id == program.id) {
                continue;
            }
            step(&program.id, 0, 0);
            let data = partial.join(DATA).join(manifest.programs.len().to_string());
            let mut saved = self.save(program, &data, false, step);
            // A program that runs keeps its files open and changes them. A service or one in the tray always does.
            for _ in 0..2 {
                if !matches!(saved, Err(Fault::Changed(_) | Fault::Locked(_))) {
                    break;
                }
                discard(&data)?;
                saved = self.save(program, &data, true, step);
            }
            match saved {
                Ok(entry) => {
                    bytes += entry.folders.iter().flat_map(|f| &f.items).map(|i| i.size).sum::<u64>();
                    manifest.programs.push(entry);
                    report.saved.push(program.id.clone());
                }
                Err(fault) => {
                    discard(&data)?;
                    report.failed.push((program.id.clone(), fault.code()));
                }
            }
        }
        if !report.saved.is_empty() {
            manifest.size_kb = bytes.div_ceil(1024);
            report.size_kb = manifest.size_kb;
            write_json(&partial.join(MANIFEST), &manifest)?;
        }
        Ok(report)
    }

    fn save(
        &self,
        program: &Program,
        data: &Path,
        live: bool,
        step: &mut dyn FnMut(&ProgramId, u64, u64),
    ) -> Result<Entry, Fault> {
        let unreadable = |e: tree::Error| match e {
            tree::Error::Changed => Fault::Changed(program.name.clone()),
            e => Fault::Unreadable(e.to_string()),
        };
        let uninstall = self.uninstall_key(&program.id).map_err(unreadable)?;
        let read = |branch: &Option<Branch>| branch.as_ref().map(tree::read).transpose();
        let mut entry = Entry {
            program: program.clone(),
            uninstall: read(&uninstall).map_err(unreadable)?,
            folders: vec![],
            keys: vec![],
            skipped: vec![],
            caches: vec![],
            traces: Some(Traces::of(program, &self.places)),
        };
        let mut folders: Vec<(Place, String, PathBuf, Listing)> = Vec::new();
        for spot in search::find(program, &self.places).map_err(unreadable)? {
            match spot {
                Spot::Folder(place, path) => {
                    let full = self.places.root(place).join(&path);
                    match guard::check(&full, &self.places.protected, &[]) {
                        Ok(_) if self.is_own(&full) => entry.skipped.push(full.display().to_string()),
                        Ok(_) => folders.push((place, path, full.clone(), copy::list(&full)?)),
                        Err(Refusal::Link(link)) if link == full => entry.skipped.push(full.display().to_string()),
                        Err(refusal) => return Err(Fault::Unreadable(refusal.to_string())),
                    }
                }
                Spot::Key(path) => {
                    let tree = tree::read(&self.key(&path)).map_err(unreadable)?;
                    entry.keys.push(Key { path, tree });
                }
            }
        }
        let bytes = folders.iter().map(|(.., listing)| listing.bytes()).sum::<u64>();
        let needed = bytes.div_ceil(1024);
        let mut copied = 0;
        if needed.saturating_add(self.reserve_kb) > self.free_kb() {
            return Err(Fault::Space);
        }
        std::fs::create_dir(long(data)).map_err(|e| Fault::writing(data, e))?;
        for (n, (place, path, full, listing)) in folders.iter().enumerate() {
            let items = copy::save(full, listing, &data.join(n.to_string()), live, &mut |more| {
                copied += more;
                step(&program.id, copied, bytes);
            })?;
            let inside = |p: &String| format!(r"{}\{p}", full.display());
            entry.skipped.extend(listing.skipped.iter().map(inside));
            entry.caches.extend(listing.caches.iter().map(inside));
            entry.folders.push(Folder { place: *place, path: path.clone(), items });
        }
        // Everything once more, so that all parts belong to the same moment. While it runs there is no such moment.
        for (_, _, full, listing) in folders.iter().filter(|_| !live) {
            if let Some(changed) = listing.difference(&copy::list(full)?) {
                return Err(Fault::Changed(changed));
            }
        }
        for key in entry.keys.iter().filter(|_| !live) {
            if tree::read(&self.key(&key.path)).map_err(unreadable)? != key.tree {
                return Err(Fault::Changed(program.name.clone()));
            }
        }
        if read(&uninstall).map_err(unreadable)? != entry.uninstall {
            return Err(Fault::Changed(program.name.clone()));
        }
        // What could not be opened again is no backup.
        if !entry.is_sound() {
            return Err(Fault::Unreadable("a name in the settings".into()));
        }
        Ok(entry)
    }

    /// Newest first. Damaged ones are skipped.
    pub fn list(&self) -> Vec<Saved> {
        let complete = |(dir, manifest): (PathBuf, Manifest)| {
            let folders = |(n, e): (usize, &Entry)| {
                (0..e.folders.len()).all(|f| dir.join(DATA).join(n.to_string()).join(f.to_string()).is_dir())
            };
            let whole = dir.join(DATA).is_dir() && manifest.programs.iter().enumerate().all(folders);
            let cleared = self.shelf_in(&dir).list();
            whole.then(|| Saved {
                id: manifest.id,
                at: manifest.at,
                size_kb: manifest.size_kb + cleared.iter().map(|k| k.kb).sum::<u64>(),
                cleared,
                programs: manifest
                    .programs
                    .into_iter()
                    .enumerate()
                    .map(|(n, e)| SavedProgram {
                        has_settings: e.has_settings(),
                        restored: dir.join(format!("{RESTORED}{n}")).is_file(),
                        program: e.program,
                        skipped: e.skipped,
                    })
                    .collect(),
            })
        };
        let mut all: Vec<Saved> = self.ids().into_iter().filter_map(|id| complete(self.open(id).ok()?)).collect();
        all.sort_by(|a, b| (&b.at, b.id).cmp(&(&a.at, a.id)));
        all
    }

    fn ids(&self) -> Vec<i64> {
        let Ok(entries) = std::fs::read_dir(&self.folder) else { return vec![] };
        let id = |name: String| name.parse::<i64>().ok().filter(|id| *id > 0 && id.to_string() == name);
        entries.filter_map(|e| id(e.ok()?.file_name().into_string().ok()?)).collect()
    }

    /// The folder and manifest of a backup. Fails for everything that is not surely one of ours.
    fn open(&self, id: i64) -> Result<(PathBuf, Manifest), Error> {
        let dir = self.folder.join(id.to_string());
        if id <= 0 || !exists(&dir)? {
            return Err(Error::NoBackup(id));
        }
        let dir = guard::hold(&dir)?.path().to_path_buf();
        let manifest: Manifest = read_json(&dir.join(MANIFEST))?;
        let known = manifest.version == VERSION && manifest.id == id && is_time(&manifest.at);
        if !known || !manifest.programs.iter().all(Entry::is_sound) {
            return Err(Error::Damaged(MANIFEST.into()));
        }
        Ok((dir, manifest))
    }

    /// Puts settings back. What already lies there moves into the backup.
    /// Either everything is put back or nothing.
    pub fn restore_settings(&self, id: i64, program: &ProgramId) -> Result<(), Error> {
        let (dir, manifest) = self.open(id)?;
        let n = manifest.programs.iter().position(|e| e.program.id == *program).ok_or(Error::NoProgram)?;
        let entry = &manifest.programs[n];
        if !entry.has_settings() {
            return Err(Error::NoSettings);
        }
        let others = self.others(&entry.program)?;
        let mut moves = Vec::new();
        let done = self
            .prepare(&dir, id, n, entry, &others, &mut moves)
            .and_then(|()| moves.iter_mut().try_for_each(|m| m.forward()));
        if let Err(e) = done {
            // Every one gets its chance to go back, whatever happened to the others.
            let stuck: Vec<String> = moves.iter_mut().rev().filter_map(Move::back).collect();
            return Err(if stuck.is_empty() { e } else { Error::Halfway(stuck.join(", ")) });
        }
        moves.iter().for_each(Move::tidy);
        std::fs::write(dir.join(format!("{RESTORED}{n}")), "")?;
        Ok(())
    }

    /// Everything that can fail for long happens here, next to the target and without touching it.
    fn prepare(
        &self,
        dir: &Path,
        id: i64,
        n: usize,
        entry: &Entry,
        others: &[String],
        moves: &mut Vec<Move>,
    ) -> Result<(), Error> {
        let protected = &self.places.protected;
        let replaced = dir.join(REPLACED);
        for (f, folder) in entry.folders.iter().enumerate() {
            let target = self.places.root(folder.place).join(&folder.path);
            if self.is_own(&target) {
                return Err(Error::Invalid(target.display().to_string()));
            }
            let target = guard::check_target(&target, protected, others)?;
            let taken = exists(&target)?;
            if folder.place == Place::Packages && !taken {
                return Err(Error::NotInstalled);
            }
            if taken {
                copy::nothing_runs(&target)?;
            }
            let needed = folder.items.iter().map(|i| i.size).sum::<u64>().div_ceil(1024);
            if needed.saturating_add(self.reserve_kb) > free_kb(&target) {
                return Err(Error::Space);
            }
            let parent = target.parent().ok_or(Refusal::Drive)?;
            std::fs::create_dir_all(long(parent))?;
            let held = guard::hold(parent)?;
            let name = target.file_name().unwrap_or_default().to_string_lossy();
            let staged = free_name(|k| parent.join(format!("{name}.janitor-{id}-{k}")), |p| exists(p))?;
            let aside = taken.then(|| new_slot(&replaced, &target.display().to_string(), None)).transpose()?;
            let from = dir.join(DATA).join(n.to_string()).join(f.to_string());
            moves.push(Move::Folder {
                aside: aside.map(|slot| slot.join(DATA)),
                staged: staged.clone(),
                target: target.clone(),
                state: State::Staged,
                _held: held,
            });
            let like = (folder.place == Place::Packages).then_some(target.as_path());
            copy::put_back(&from, &folder.items, &staged, like)?;
        }
        for key in &entry.keys {
            let target = self.key(&key.path);
            let before = match tree::read(&target) {
                Ok(tree) => Some(tree),
                Err(tree::Error::Missing) => None,
                Err(e) => return Err(e.into()),
            };
            if before.is_some() {
                new_slot(&replaced, &format!(r"HKCU\{}", target.path), before.clone())?;
            }
            let branch = |path: String| Branch { machine: false, path };
            let is_taken = |b: &Branch| Ok(!matches!(tree::read(b), Err(tree::Error::Missing)));
            let staged = free_name(|k| branch(format!("{}.janitor-{id}-{k}", target.path)), is_taken)?;
            let aside = free_name(|k| branch(format!("{}.janitor-{id}-old-{k}", target.path)), is_taken)?;
            tree::write(&staged, &key.tree)?;
            moves.push(Move::Key { target, staged, aside, saved: key.tree.clone(), before, state: State::Staged });
        }
        Ok(())
    }

    /// Folders of all other installed programs. The program itself may have a new id by now.
    fn others(&self, program: &Program) -> Result<Vec<String>, Error> {
        let scan = registry::read(&self.roots);
        if !scan.unreadable.is_empty() {
            return Err(Error::Damaged("list of programs".into()));
        }
        let is_other = |e: &RawEntry| e.id != program.id && !e.name.eq_ignore_ascii_case(&program.name);
        Ok(scan.entries.into_iter().filter(is_other).filter_map(|e| e.location).collect())
    }

    /// What a program of this backup left behind. `all` is the list of programs as it is now.
    pub fn leftovers(&self, id: i64, program: &ProgramId, all: &[Program]) -> Result<Vec<Find>, Error> {
        let (_, manifest) = self.open(id)?;
        let entry = manifest.programs.into_iter().find(|e| e.program.id == *program).ok_or(Error::NoProgram)?;
        let known = || Traces { home: entry.program.location.clone(), ..Default::default() };
        let traces = entry.traces.unwrap_or_else(known);
        leftovers::of_removed(&entry.program, &traces, all, &self.places)
    }

    /// Where the leftovers of this backup go.
    pub fn shelf(&self, id: i64) -> Result<Shelf, Error> {
        Ok(self.shelf_in(&self.open(id)?.0))
    }

    fn shelf_in(&self, dir: &Path) -> Shelf {
        Shelf::new(dir.join(CLEARED), self.places.protected.clone())
    }

    /// Removes one backup and nothing else.
    pub fn delete(&self, id: i64) -> Result<(), Error> {
        let (dir, _) = self.open(id)?;
        let held = guard::hold(&dir)?;
        let (data, removing, replaced) = (dir.join(DATA), dir.join(REMOVING), dir.join(REPLACED));
        let cleared = dir.join(CLEARED);
        for folder in [&data, &removing, &replaced, &cleared] {
            if exists(folder)? {
                drop(guard::hold(folder)?);
            }
        }
        // From here on nothing takes it for complete. The manifest goes last, so a second try is possible.
        if exists(&data)? && !exists(&removing)? {
            shift(&data, &removing)?;
        }
        for folder in [&data, &removing, &replaced, &cleared] {
            discard(folder)?;
        }
        for file in std::fs::read_dir(&dir)?.filter_map(Result::ok) {
            if file.file_name().to_string_lossy().starts_with(RESTORED) {
                std::fs::remove_file(file.path())?;
            }
        }
        std::fs::remove_file(dir.join(MANIFEST))?;
        drop(held);
        // Stays if somebody put a file of their own into it.
        match std::fs::remove_dir(&dir) {
            Err(e) if e.kind() != io::ErrorKind::DirectoryNotEmpty => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Deletes backups older than `days`. Putting settings back or clearing leftovers starts the time anew,
    /// because what was moved lies only there. When in doubt, a backup stays.
    pub fn expire(&self, today: &str, days: u32) -> Vec<i64> {
        let Some(today) = day(today) else { return vec![] };
        let is_old = |id: &i64| {
            let Ok((dir, manifest)) = self.open(*id) else { return false };
            let Some(made) = manifest.at.get(..10).and_then(day) else { return false };
            let Ok(entries) = std::fs::read_dir(&dir) else { return false };
            let mut last = made;
            for entry in entries.filter_map(Result::ok) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name == REPLACED || name == CLEARED || name.starts_with(RESTORED) {
                    let Some(used) = entry.metadata().ok().and_then(|d| day_of(d.modified().ok()?)) else { return false };
                    last = last.max(used);
                }
            }
            today - last > i64::from(days)
        };
        self.ids().into_iter().filter(is_old).filter(|id| self.delete(*id).is_ok()).collect()
    }

    /// Deletes an uninstall entry that is saved in this backup and has not changed since.
    /// One that is gone already is fine. Entries of the whole machine need the helper.
    pub fn clear_entry(&self, id: i64, program: &ProgramId) -> Result<(), Error> {
        let branch = match program.root {
            Root::Hkcu if !self.roots.hkcu.machine => self.uninstall_key(program)?.ok_or(Error::NoProgram)?,
            Root::Store => return Err(Error::NoProgram),
            _ => return Err(Error::NeedsHelper),
        };
        let (_, manifest) = self.open(id)?;
        let entry = manifest.programs.iter().find(|e| e.program.id == *program).ok_or(Error::NoProgram)?;
        let saved = entry.uninstall.as_ref().ok_or(Error::NoProgram)?;
        match tree::delete(&branch, saved) {
            Err(tree::Error::Missing) => Ok(()),
            done => Ok(done?),
        }
    }

    /// `None` for Store apps.
    fn uninstall_key(&self, id: &ProgramId) -> Result<Option<Branch>, tree::Error> {
        let branch = match id.root {
            Root::Hklm64 => &self.roots.hklm64,
            Root::Hklm32 => &self.roots.hklm32,
            Root::Hkcu => &self.roots.hkcu,
            Root::Store => return Ok(None),
        };
        // An empty name would mean the list of all programs.
        if !tree::is_name(&id.name) {
            return Err(tree::Error::Path);
        }
        Ok(Some(Branch { machine: branch.machine, path: format!(r"{}\{}", branch.path, id.name) }))
    }

    fn key(&self, path: &str) -> Branch {
        Branch { machine: false, path: format!(r"{}\{path}", self.places.software) }
    }

    /// Backups never contain themselves.
    fn is_own(&self, path: &Path) -> bool {
        let (path, folder) = (path.to_string_lossy(), self.folder.to_string_lossy());
        is_inside(&folder, &path) || is_inside(&path, &folder)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Staged,
    /// The old one is out of the way.
    Aside,
    Placed,
}

/// One folder or key on its way back. Two renames, both can be undone.
enum Move {
    Folder {
        target: PathBuf,
        staged: PathBuf,
        /// Inside the backup. `None` if nothing lay there.
        aside: Option<PathBuf>,
        state: State,
        /// Keeps the folder above from being swapped.
        _held: guard::Held,
    },
    Key { target: Branch, staged: Branch, aside: Branch, saved: Tree, before: Option<Tree>, state: State },
}

impl Move {
    fn forward(&mut self) -> Result<(), Error> {
        match self {
            Move::Folder { target, staged, aside, state, .. } => {
                if let Some(aside) = aside {
                    drop(guard::hold(target)?);
                    shift(target, aside)?;
                }
                *state = State::Aside;
                shift(staged, target)?;
                *state = State::Placed;
            }
            Move::Key { target, staged, aside, before, state, .. } => {
                if let Some(before) = before {
                    tree::rename(target, last(&aside.path))?;
                    *state = State::Aside;
                    if tree::read(aside)? != *before {
                        return Err(Error::Changed);
                    }
                }
                *state = State::Aside;
                tree::rename(staged, last(&target.path))?;
                *state = State::Placed;
            }
        }
        Ok(())
    }

    /// Undoes everything. Returns where the old settings are if that fails.
    fn back(&mut self) -> Option<String> {
        match self {
            Move::Folder { target, staged, aside, state, .. } => {
                let mut undone = *state != State::Placed || shift(target, staged).is_ok();
                if let Some(aside) = aside.as_ref().filter(|_| *state != State::Staged) {
                    undone = undone && shift(aside, target).is_ok();
                }
                // Only our own copy. The backup still has the original.
                if undone {
                    let _ = discard(staged);
                    if let Some(slot) = aside.as_ref().and_then(|a| a.parent()) {
                        // One by one, so this can never take anything that still lies there.
                        let _ = std::fs::remove_file(slot.join(NOTE)).and_then(|()| std::fs::remove_dir(slot));
                    }
                }
                let lost = aside.as_ref().unwrap_or(target).display().to_string();
                (!undone).then_some(lost)
            }
            Move::Key { target, staged, aside, saved, before, state } => {
                let mut undone = *state != State::Placed || tree::rename(target, last(&staged.path)).is_ok();
                if before.is_some() && *state != State::Staged {
                    undone = undone && tree::rename(aside, last(&target.path)).is_ok();
                }
                if undone {
                    let _ = tree::delete(staged, saved);
                }
                (!undone).then(|| format!(r"HKCU\{}", aside.path))
            }
        }
    }

    /// The old key is in the backup, so its renamed original can go. If it changed, it stays.
    fn tidy(&self) {
        if let Move::Key { aside, before: Some(before), .. } = self {
            let _ = tree::delete(aside, before);
        }
    }
}

fn last(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// Renames within one drive. Never replaces anything, never copies.
pub(crate) fn shift(from: &Path, to: &Path) -> Result<(), Error> {
    let ((_from, source), (_to, target)) = (wide(from), wide(to));
    let mut tries = 0;
    loop {
        // SAFETY: both texts live until the end of the function.
        let Err(e) = (unsafe { MoveFileExW(source, target, MOVEFILE_WRITE_THROUGH) }) else { return Ok(()) };
        let code = WIN32_ERROR::from_error(&e).unwrap_or_default();
        let busy = matches!(code, ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION);
        tries += 1;
        // Virus scanners like to look at new files for a moment.
        if busy && tries < 5 {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        return Err(match code {
            _ if busy => Error::Locked(from.file_name().unwrap_or_default().to_string_lossy().into()),
            ERROR_NOT_SAME_DEVICE => Error::OtherDrive,
            ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS => Error::Changed,
            _ => Error::Io(e.into()),
        });
    }
}

/// A new folder in `replaced` with a note about where its content belongs.
fn new_slot(replaced: &Path, place: &str, tree: Option<Tree>) -> Result<PathBuf, Error> {
    std::fs::create_dir_all(replaced)?;
    drop(guard::hold(replaced)?);
    let slot = free_name(|k| replaced.join(k.to_string()), |p| exists(p))?;
    std::fs::create_dir(&slot)?;
    write_json(&slot.join(NOTE), &Aside { place: place.into(), tree })?;
    Ok(slot)
}

pub(crate) fn free_name<T>(name: impl Fn(u32) -> T, taken: impl Fn(&T) -> io::Result<bool>) -> io::Result<T> {
    for k in 0..10_000 {
        let name = name(k);
        if !taken(&name)? {
            return Ok(name);
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// Anything with this name, also a link that leads nowhere.
pub(crate) fn exists(path: impl AsRef<Path>) -> io::Result<bool> {
    match std::fs::symlink_metadata(long(path.as_ref())) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Deletes a folder of ours. Links in it are removed, never followed.
pub(crate) fn discard(folder: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(long(folder)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// Writes, flushes, and proves that the same comes back.
pub(crate) fn write_json<T: Serialize + DeserializeOwned + PartialEq>(path: &Path, content: &T) -> Result<(), Error> {
    let text = serde_json::to_vec(content).map_err(io::Error::from)?;
    let mut file = std::fs::File::create_new(long(path))?;
    file.write_all(&text)?;
    file.sync_all()?;
    drop(file);
    match read_json::<T>(path)? == *content {
        true => Ok(()),
        false => Err(Error::Damaged(path.display().to_string())),
    }
}

pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, Error> {
    let text = std::fs::read(long(path))?;
    serde_json::from_slice(&text).map_err(|e| Error::Damaged(e.to_string()))
}

/// Of the drive a path lies on, even if the path does not exist yet. 0 if unknown.
pub(crate) fn free_kb(path: &Path) -> u64 {
    let Some(existing) = path.ancestors().find(|p| exists(p).unwrap_or(false)) else { return 0 };
    let (_text, folder) = wide(existing);
    let mut free = 0;
    // SAFETY: the text and the number live until the call returns.
    match unsafe { GetDiskFreeSpaceExW(folder, Some(&mut free), None, None) } {
        Ok(()) => free / 1024,
        Err(_) => 0,
    }
}

/// `YYYY-MM-DDTHH:MM:SS`
fn is_time(text: &str) -> bool {
    let clock = |t: &str| {
        let parts: Vec<Option<u32>> = t.split(':').map(|p| digits(p, 2)).collect();
        matches!(parts[..], [Some(0..=23), Some(0..=59), Some(0..=60)])
    };
    text.split_once('T').is_some_and(|(date, time)| day(date).is_some() && clock(time))
}

fn digits(text: &str, length: usize) -> Option<u32> {
    (text.len() == length && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok())?
}

/// Days since 1970 of `YYYY-MM-DD`.
fn day(date: &str) -> Option<i64> {
    let parts: Vec<&str> = date.split('-').collect();
    let [year, month, day] = parts[..] else { return None };
    let (year, month, day) = (digits(year, 4)?, digits(month, 2)?, digits(day, 2)?);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let months = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if year < 1970 || !(1..=12).contains(&month) || !(1..=months[month as usize - 1]).contains(&day) {
        return None;
    }
    let before = year - 1;
    let leaps = |y: u32| y / 4 - y / 100 + y / 400;
    let years = (year - 1970) * 365 + leaps(before) - leaps(1969);
    Some(i64::from(years + months[..month as usize - 1].iter().sum::<u32>() + day - 1))
}

fn day_of(time: SystemTime) -> Option<i64> {
    Some((time.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs() / 86_400) as i64)
}
