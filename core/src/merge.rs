//! Joins the sources and finds out what changed since the last start.

use crate::classify::{classify, Files, RealFiles, Rules};
use crate::location::Protected;
use crate::model::{Kind, Program, ProgramId, Removal, Root};
use crate::registry::{self, Roots};
use crate::steam;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// Everything a scan depends on, replaceable in tests.
pub struct Context {
    pub roots: Roots,
    pub rules: Rules,
    pub protected: Protected,
    pub files: Box<dyn Files + Send + Sync>,
    pub steam: Option<PathBuf>,
}

impl Context {
    pub fn system() -> Self {
        Self {
            roots: Roots::system(),
            rules: Rules::built_in(),
            protected: Protected::system(),
            files: Box::new(RealFiles),
            steam: steam::folder(),
        }
    }
}

pub struct Snapshot {
    pub programs: Vec<Program>,
    pub unreadable: Vec<Root>,
    pub locked: Vec<ProgramId>,
}

/// Registry and Steam. Store apps take longer and come separately.
pub fn scan(c: &Context) -> Snapshot {
    let scan = registry::read(&c.roots);
    let mut programs: Vec<Program> =
        scan.entries.into_iter().map(|e| classify(e, &c.rules, &c.protected, &*c.files)).collect();
    if let Some(folder) = &c.steam {
        steam::complete(&mut programs, folder, &*c.files);
    }
    Snapshot { programs, unreadable: scan.unreadable, locked: scan.locked }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Change {
    pub added: Vec<Program>,
    pub changed: Vec<Program>,
    pub removed: Vec<ProgramId>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.changed.is_empty() && self.removed.is_empty()
    }
}

/// Programs of an unreadable root or a locked key stay as they were.
pub fn merge(
    old: &[Program],
    fresh: Vec<Program>,
    unreadable: &[Root],
    locked: &[ProgramId],
) -> (Vec<Program>, Change) {
    let known: HashMap<&ProgramId, &Program> = old.iter().map(|p| (&p.id, p)).collect();
    let mut change = Change::default();
    let mut list = fresh;
    for program in &mut list {
        let Some(before) = known.get(&program.id) else {
            change.added.push(program.clone());
            continue;
        };
        if program.size_kb.is_none() && before.size_measured && before.version == program.version {
            program.size_kb = before.size_kb;
            program.size_measured = true;
        }
        // Only a look into its file tells this, and that comes later.
        let same = (&before.version, &before.command) == (&program.version, &program.command);
        if same && before.kind == Kind::Nsis && program.kind == Kind::Other && program.removal == Removal::OwnWindow {
            (program.kind, program.removal) = (Kind::Nsis, Removal::Silent);
        }
        if **before != *program {
            change.changed.push(program.clone());
        }
    }
    let present: HashSet<ProgramId> = list.iter().map(|p| p.id.clone()).collect();
    for before in old.iter().filter(|p| !present.contains(&p.id)) {
        if unreadable.contains(&before.id.root) || locked.contains(&before.id) {
            list.push(before.clone());
        } else {
            change.removed.push(before.id.clone());
        }
    }
    (list, change)
}
