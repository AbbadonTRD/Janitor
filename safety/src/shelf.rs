//! Puts finds aside and brings them back. Nothing is overwritten, and nothing is deleted before a copy of it
//! has been compared.

use crate::backup::{discard, exists, free_kb, free_name, read_json, shift, write_json, Error, RESERVE_KB};
use crate::copy::{self, Item, Listing};
use crate::guard::{self, long, same, Held, Protected, Refusal};
use crate::leftovers::{last, Find, Group, Kind, Target};
use crate::tree::{self, Tree, Value};
use janitor_core::model::ProgramId;
use janitor_core::registry::Branch;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

const VERSION: u32 = 1;
const NOTE: &str = "note.json";
const DATA: &str = "data";

/// One folder with a numbered place for each thing.
pub struct Shelf {
    folder: PathBuf,
    protected: Protected,
    copies: bool,
}

/// One thing that can come back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub number: u32,
    pub program: String,
    pub kind: Kind,
    pub path: String,
    pub kb: u64,
}

/// Where it belongs. A folder or file lies next to it, everything else is in the note.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    version: u32,
    program: String,
    kind: Kind,
    path: String,
    kb: u64,
    what: What,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum What {
    /// The thing itself.
    Moved(PathBuf),
    /// It was on another drive. Every file with its checksum.
    Copied(PathBuf, Vec<Item>),
    Key(Branch, Tree),
    Value(Branch, Value),
}

impl Shelf {
    pub fn new(folder: PathBuf, protected: Protected) -> Self {
        Self { folder, protected, copies: false }
    }

    /// Copies, compares and deletes, even if it could move.
    pub fn as_from_another_drive(self) -> Self {
        Self { copies: true, ..self }
    }

    /// Takes what was just found. If that fails, it lies where it was.
    pub fn put(&self, program: &ProgramId, find: &Find) -> Result<(), Error> {
        if find.group == Group::Untouched {
            return Err(Error::Invalid(find.path.clone()));
        }
        self.keep(program, find.kind, &find.path, find.kb, &find.target)
    }

    /// Takes an uninstall entry whose program is gone.
    pub fn put_entry(&self, program: &ProgramId, entry: Branch) -> Result<(), Error> {
        let path = format!(r"{}\{}", if entry.machine { "HKLM" } else { "HKCU" }, entry.path);
        self.keep(program, Kind::Entry, &path, 0, &Target::Key(entry))
    }

    fn keep(&self, program: &ProgramId, kind: Kind, path: &str, kb: u64, target: &Target) -> Result<(), Error> {
        std::fs::create_dir_all(long(&self.folder))?;
        let folder = guard::hold(&self.folder)?;
        let slot = free_name(|k| folder.path().join(k.to_string()), |p| exists(p))?;
        std::fs::create_dir(long(&slot))?;
        let note = |what| Note { version: VERSION, program: program.to_string(), kind, path: path.into(), kb, what };
        let done = match target {
            Target::Path(path) if self.copies || !same_drive(path, &slot) => carry(path, &slot, note),
            Target::Path(path) => move_away(path, &slot, note),
            Target::Key(key) => tree::read(key).map_err(Error::from).and_then(|tree| {
                write_json(&slot.join(NOTE), &note(What::Key(key.clone(), tree.clone())))?;
                Ok(tree::delete(key, &tree)?)
            }),
            Target::Value(key, name) => tree::value(key, name).map_err(Error::from).and_then(|value| {
                write_json(&slot.join(NOTE), &note(What::Value(key.clone(), value.clone())))?;
                Ok(tree::delete_value(key, &value)?)
            }),
        };
        // After `Halfway` the only whole copy is here.
        if !matches!(done, Ok(()) | Err(Error::Halfway(_))) {
            let _ = std::fs::remove_file(long(&slot.join(NOTE)));
            let _ = std::fs::remove_dir(long(&slot));
        }
        done
    }

    /// Only what is complete, in the order it came.
    pub fn list(&self) -> Vec<Kept> {
        let Ok(entries) = std::fs::read_dir(long(&self.folder)) else { return vec![] };
        let number = |name: String| name.parse::<u32>().ok().filter(|n| n.to_string() == name);
        let mut numbers: Vec<u32> = entries.filter_map(|e| number(e.ok()?.file_name().into_string().ok()?)).collect();
        numbers.sort_unstable();
        let kept = |number| {
            let (_, note) = self.open(number).ok()?;
            Some(Kept { number, program: note.program, kind: note.kind, path: note.path, kb: note.kb })
        };
        numbers.into_iter().filter_map(kept).collect()
    }

    pub fn kb(&self) -> u64 {
        self.list().iter().map(|k| k.kb).sum()
    }

    fn open(&self, number: u32) -> Result<(PathBuf, Note), Error> {
        let slot = guard::hold(&self.folder.join(number.to_string()))?.path().to_path_buf();
        let note: Note = read_json(&slot.join(NOTE))?;
        let there = !matches!(note.what, What::Moved(_) | What::Copied(..)) || exists(slot.join(DATA))?;
        (note.version == VERSION && there).then_some((slot, note)).ok_or_else(|| Error::Damaged(NOTE.into()))
    }

    /// Puts it back where it was. If something lies there by now, both stay.
    pub fn back(&self, number: u32) -> Result<(), Error> {
        let (slot, note) = self.open(number)?;
        let data = slot.join(DATA);
        match &note.what {
            What::Moved(place) => {
                let (place, _held) = self.free_place(place)?;
                shift(&data, &place)?;
            }
            What::Copied(place, items) => {
                let (place, held) = self.free_place(place)?;
                let needed = items.iter().map(|i| i.size).sum::<u64>().div_ceil(1024);
                if needed.saturating_add(RESERVE_KB) > free_kb(held.path()) {
                    return Err(Error::Space);
                }
                let staged = next_to(&place)?;
                let whole = copy::put_back(&data, items, &staged, None).map_err(Error::from);
                let placed = whole.and_then(|()| match note.kind {
                    Kind::Folder => shift(&staged, &place),
                    _ => shift(&staged.join(place.file_name().unwrap_or_default()), &place),
                });
                if placed.is_err() || note.kind != Kind::Folder {
                    let _ = discard(&staged);
                }
                placed?;
            }
            What::Key(key, tree) => match tree::write(key, tree) {
                Err(tree::Error::Exists) if tree::read(key).is_ok_and(|now| now == *tree) => {}
                done => done.map_err(taken)?,
            },
            What::Value(key, value) => match tree::write_value(key, value) {
                Err(tree::Error::Exists) if tree::value(key, &value.name).is_ok_and(|now| now == *value) => {}
                done => done.map_err(taken)?,
            },
        }
        // Without its note nobody takes the rest for something that could come back.
        std::fs::remove_file(long(&slot.join(NOTE)))?;
        discard(&data)?;
        Ok(std::fs::remove_dir(long(&slot))?)
    }

    /// The place itself, checked again, and the folder above. Nobody can swap that one while it is held.
    fn free_place(&self, place: &Path) -> Result<(PathBuf, Held), Error> {
        let place = guard::check_target(place, &self.protected, &[])?;
        if exists(&place)? {
            return Err(Error::Taken);
        }
        let held = make(place.parent().ok_or(Refusal::Drive)?)?;
        Ok((place, held))
    }
}

fn taken(e: tree::Error) -> Error {
    match e {
        tree::Error::Exists => Error::Taken,
        e => e.into(),
    }
}

/// Links to folders are refused everywhere, so the letter says it.
fn same_drive(a: &Path, b: &Path) -> bool {
    let letter = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").chars().next().map(|c| c.to_ascii_lowercase());
    letter(a).is_some() && letter(a) == letter(b)
}

/// Makes the folder and those above it, one after the other. Each is held while the next one is made.
fn make(folder: &Path) -> Result<Held, Error> {
    let (mut at, mut missing) = (folder, Vec::new());
    while !exists(at)? {
        missing.push(at.file_name().ok_or(Refusal::Missing)?);
        at = at.parent().ok_or(Refusal::Drive)?;
    }
    let mut held = guard::hold(at)?;
    for name in missing.into_iter().rev() {
        let next = held.path().join(name);
        match std::fs::create_dir(long(&next)) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e.into()),
            _ => held = guard::hold(&next)?,
        }
    }
    Ok(held)
}

/// A name nobody uses, in the same folder.
fn next_to(place: &Path) -> Result<PathBuf, Error> {
    let name = place.file_name().unwrap_or_default().to_string_lossy();
    Ok(free_name(|k| place.with_file_name(format!("{name}.janitor-{k}")), |p| exists(p))?)
}

fn move_away(path: &Path, slot: &Path, note: impl Fn(What) -> Note) -> Result<(), Error> {
    let _above = guard::hold(path.parent().ok_or(Refusal::Drive)?)?;
    drop(guard::hold(path)?);
    copy::nothing_runs(path)?;
    write_json(&slot.join(NOTE), &note(What::Moved(path.into())))?;
    shift(path, &slot.join(DATA))
}

/// Copies, compares, and only then deletes. The note comes once the copy is whole.
fn carry(path: &Path, slot: &Path, note: impl Fn(What) -> Note) -> Result<(), Error> {
    let above = guard::hold(path.parent().ok_or(Refusal::Drive)?)?;
    let is_folder = std::fs::symlink_metadata(guard::hold(path)?.path())?.is_dir();
    copy::nothing_runs(path)?;
    let look = |path: &Path| match is_folder {
        true => copy::list_all(path),
        false => copy::list_one(path),
    };
    let data = slot.join(DATA);
    let all: Listing = look(path)?;
    if let Some(link) = all.skipped.first() {
        return Err(Error::Link(last(link).into()));
    }
    if all.bytes().div_ceil(1024).saturating_add(RESERVE_KB) > free_kb(slot) {
        return Err(Error::Space);
    }
    let from = if is_folder { path } else { above.path() };
    let done = copy::save(from, &all, &data, false, &mut |_| {}).map_err(Error::from).and_then(|items| {
        write_json(&slot.join(NOTE), &note(What::Copied(path.into(), items)))?;
        // With another name it is out of use, and nothing can be added where it was.
        let old = next_to(path)?;
        shift(path, &old)?;
        let now = look(&old)?;
        let changed = is_folder && all.difference(&now).is_some() || all.bytes() != now.bytes();
        if changed {
            shift(&old, path)?;
            return Err(Error::Changed);
        }
        let gone = if is_folder { discard(&old) } else { std::fs::remove_file(long(&old)) };
        gone.map_err(|_| Error::Halfway(old.display().to_string()))
    });
    if !matches!(done, Ok(()) | Err(Error::Halfway(_))) {
        let _ = discard(&data);
    }
    debug_assert!(same(above.path(), path.parent().unwrap_or(path)));
    done
}
