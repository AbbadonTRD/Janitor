//! Makes room for an installer whose files other programs have loaded.

use janitor_core::model::Program;
use janitor_removal::holders::{folders, runs};
use janitor_safety::aside::{in_the_way, put_aside};
use std::path::Path;

/// True if at least one file was in the way and is not any more. What was moved lies in `away`.
/// Nothing is touched while the program runs itself: half of it would be old then and half new.
pub fn free(program: &Program, all: &[Program], shared: &str, away: &Path) -> bool {
    let folders = folders(program.location.as_deref(), program.command.as_deref(), shared);
    let others: Vec<String> = all.iter().filter(|p| p.id != program.id).filter_map(|p| p.location.clone()).collect();
    if runs(&folders, &others) {
        return false;
    }
    let moved = in_the_way(&folders, &others).iter().filter(|file| put_aside(file, away).is_ok()).count();
    moved > 0
}

/// Where programs put what belongs to all accounts.
pub fn shared_folder() -> String {
    std::env::var("ProgramData").unwrap_or_default()
}
