//! How much memory the open programs use, the same number the task manager shows.

use crate::preview::running;
use crate::process::memory_kb;
use janitor_core::model::{Program, ProgramId};
use janitor_core::traits::owner;
use std::collections::BTreeMap;

/// KB per program, all of its processes together. Programs that do not run are missing.
pub fn used(programs: &[Program]) -> BTreeMap<ProgramId, u64> {
    let mut used = BTreeMap::new();
    for (id, path) in running() {
        if let (Some(program), Some(kb)) = (owner(&path, programs), memory_kb(id)) {
            *used.entry(program.id.clone()).or_default() += kb;
        }
    }
    used
}
