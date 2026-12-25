//! Leftovers of the whole PC. They lie apart from the backups, in a folder that only administrators can
//! change, and only the helper writes here. Everybody else may look.

use crate::backup::{discard, exists, read_json, write_json, Error};
use crate::guard;
use crate::leftovers::{self, Find, Traces};
use crate::search::Places;
use crate::shelf::{Kept, Shelf};
use crate::tree;
use janitor_core::model::{Program, ProgramId, Removal, Root};
use janitor_core::registry::{Branch, Roots};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

const VERSION: u32 = 1;
const CLEARED: &str = "cleared";

pub struct Cabinet {
    /// Exists already, with rules that keep others out.
    folder: PathBuf,
    places: Places,
    roots: Roots,
}

/// What nobody could ask any more once the program is gone.
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Known {
    version: u32,
    program: Program,
    traces: Traces,
}

impl Cabinet {
    pub fn new(folder: PathBuf, places: Places, roots: Roots) -> Self {
        Self { folder, places, roots }
    }

    fn of(&self, backup: i64) -> PathBuf {
        self.folder.join(backup.to_string())
    }

    fn shelf(&self, backup: i64) -> Shelf {
        Shelf::new(self.of(backup).join(CLEARED), self.places.protected.clone())
    }

    /// Any text may be an id, so it is no name for a file.
    fn note(&self, backup: i64, id: &ProgramId) -> PathBuf {
        let name: String = Sha256::digest(id.to_string())[..16].iter().map(|b| format!("{b:02x}")).collect();
        self.of(backup).join(format!("{name}.json"))
    }

    /// Before the program goes. It was read right now, not by the one who asks.
    pub fn remember(&self, backup: i64, program: &Program) -> Result<(), Error> {
        if backup <= 0 {
            return Err(Error::Invalid(backup.to_string()));
        }
        drop(guard::hold(&self.folder)?);
        let note = self.note(backup, &program.id);
        std::fs::create_dir_all(self.of(backup))?;
        let traces = Traces::of(program, &self.places);
        write_json(&note, &Known { version: VERSION, program: program.clone(), traces })
    }

    fn known(&self, backup: i64, id: &ProgramId) -> Result<Known, Error> {
        let known: Known = read_json(&self.note(backup, id)).map_err(|_| Error::NoBackup(backup))?;
        (known.version == VERSION && known.program.id == *id).then_some(known).ok_or(Error::NoBackup(backup))
    }

    pub fn knows(&self, backup: i64, id: &ProgramId) -> bool {
        self.known(backup, id).is_ok()
    }

    /// Takes one find. The list is made anew here, `mark` only says which one is meant.
    pub fn put(&self, backup: i64, id: &ProgramId, mark: &str, all: &[Program]) -> Result<(), Error> {
        let Known { program, traces, .. } = self.known(backup, id)?;
        let finds = leftovers::of_removed(&program, &traces, all, &self.places)?;
        let mine = |f: &&Find| f.machine && f.mark() == mark;
        self.shelf(backup).put(id, finds.iter().find(mine).ok_or(Error::Changed)?)
    }

    /// Takes the entry of a program that is gone. `now` is what stands in the list at this moment.
    pub fn clear_entry(&self, backup: i64, now: &Program) -> Result<(), Error> {
        let branch = match now.id.root {
            Root::Hklm64 => &self.roots.hklm64,
            Root::Hklm32 => &self.roots.hklm32,
            Root::Hkcu | Root::Store => return Err(Error::NoProgram),
        };
        // An empty name would mean the list of all programs.
        if backup <= 0 || !tree::is_name(&now.id.name) {
            return Err(Error::Invalid(now.id.to_string()));
        }
        if now.removal != Removal::EntryOnly {
            return Err(Error::StillThere);
        }
        let path = format!(r"{}\{}", branch.path, now.id.name);
        drop(guard::hold(&self.folder)?);
        self.shelf(backup).put_entry(&now.id, Branch { machine: branch.machine, path })
    }

    pub fn list(&self, backup: i64) -> Vec<Kept> {
        self.shelf(backup).list()
    }

    pub fn back(&self, backup: i64, number: u32) -> Result<(), Error> {
        self.shelf(backup).back(number)
    }

    /// Numbers of all backups that have something here.
    pub fn backups(&self) -> Vec<i64> {
        let entries = std::fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let number = |name: String| name.parse::<i64>().ok().filter(|n| n.to_string() == name && *n > 0);
        let mut all: Vec<i64> = entries.filter_map(|e| number(e.file_name().into_string().ok()?)).collect();
        all.sort_unstable();
        all
    }

    /// Everything that belongs to one backup, once the backup itself is gone.
    pub fn forget(&self, backup: i64) -> Result<(), Error> {
        let folder = self.of(backup);
        if backup <= 0 || !exists(&folder)? {
            return Err(Error::NoBackup(backup));
        }
        drop(guard::hold(&folder)?);
        Ok(discard(&folder)?)
    }
}
