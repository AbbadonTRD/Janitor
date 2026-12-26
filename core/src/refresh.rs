//! Brings the saved list up to date, step by step: registry and Steam, Store, icons, sizes.

use crate::classify::{look_inside, place, Place};
use crate::merge::{merge, scan, Change, Context, Snapshot};
use crate::model::{Program, ProgramId, Root};
use crate::start_data::IconMessage;
use crate::storage::{Icon, Storage};
use crate::{icon, size, store, Error};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END, THREAD_PRIORITY,
};

const ICONS_PER_MESSAGE: usize = 24;

/// What is being read right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Registry,
    Store,
    Icons,
    Sizes,
}

#[derive(Debug)]
pub enum Message {
    /// `total` is 0 where nobody knows it before.
    Step { stage: Stage, done: usize, total: usize },
    Change(Change),
    /// Registry and Steam are up to date.
    Fresh,
    Icons(Vec<IconMessage>),
    /// These could not be read, so the list may be incomplete.
    Unreadable(Vec<Root>),
    Done,
}

/// Where fresh data comes from, replaceable in tests.
pub trait Sources {
    fn list(&self) -> Snapshot;
    /// `existing` never contains Store apps.
    fn store(&self, existing: &[Program]) -> Result<Vec<Program>, Error>;
    /// What only the file of its uninstaller tells.
    fn look_inside(&self, _p: &mut Program) {}
    fn icon(&self, source: &str) -> Option<Icon>;
    fn size(&self, p: &Program) -> Option<u64>;
    /// Somebody wants the list again, so nobody waits for the rest of this one.
    fn outdated(&self) -> bool {
        false
    }
}

pub struct RealSources(pub Context, pub Arc<AtomicBool>);

impl Sources for RealSources {
    fn list(&self) -> Snapshot {
        scan(&self.0)
    }

    fn store(&self, existing: &[Program]) -> Result<Vec<Program>, Error> {
        store::read(&self.0.rules, existing)
    }

    fn look_inside(&self, p: &mut Program) {
        look_inside(p, &*self.0.files);
    }

    fn icon(&self, source: &str) -> Option<Icon> {
        icon::load(source, &*self.0.files)
    }

    fn size(&self, p: &Program) -> Option<u64> {
        let _low = LowPriority::begin();
        let folder = p.location.as_deref().filter(|l| place(l, &*self.0.files) == Place::Here)?;
        size::folder_kb(Path::new(folder), &self.1)
    }

    fn outdated(&self) -> bool {
        self.1.load(Ordering::Relaxed)
    }
}

/// Lets everything else on the PC go first until it is dropped. Saving must not happen in it:
/// the window would wait for the slow disk access.
struct LowPriority;

impl LowPriority {
    fn begin() -> Self {
        Self::set(THREAD_MODE_BACKGROUND_BEGIN);
        Self
    }

    fn set(mode: THREAD_PRIORITY) {
        // SAFETY: only affects this thread. If it fails, reading is just not as considerate.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), mode) };
    }
}

impl Drop for LowPriority {
    fn drop(&mut self) {
        Self::set(THREAD_MODE_BACKGROUND_END);
    }
}

/// Once it is outdated it stops early. What it knows by then is kept, and the newer one says when all is done.
pub fn refresh(
    old: Vec<Program>,
    sources: &dyn Sources,
    storage: &Mutex<Storage>,
    report: &mut dyn FnMut(Message),
) {
    let mut list = old;
    report(Message::Step { stage: Stage::Registry, done: 0, total: 0 });
    let Snapshot { programs, mut unreadable, locked } = sources.list();
    let update = |list: &mut Vec<Program>, fresh, unreadable: &[Root], report: &mut dyn FnMut(Message)| {
        let (merged, change) = merge(list, fresh, unreadable, &locked);
        *list = merged;
        if !change.is_empty() {
            // If saving fails, the list on the screen is still right and the next start reads again.
            let _ = lock(storage).set_programs(list);
            report(Message::Change(change));
        }
    };

    // The Store is not read yet. Until then its apps stay.
    update(&mut list, programs, &[&unreadable[..], &[Root::Store]].concat(), report);
    report(Message::Fresh);
    if sources.outdated() {
        return;
    }

    let known: Vec<Program> = list.iter().filter(|p| p.id.root != Root::Store).cloned().collect();
    report(Message::Step { stage: Stage::Store, done: 0, total: 0 });
    match sources.store(&known) {
        Ok(apps) => update(&mut list, [known, apps].concat(), &[], report),
        Err(_) => unreadable.push(Root::Store),
    }
    if !unreadable.is_empty() {
        report(Message::Unreadable(unreadable));
    }

    let mut told = Change::default();
    for program in &mut list {
        if sources.outdated() {
            break;
        }
        let before = (program.kind, program.removal);
        sources.look_inside(program);
        if before != (program.kind, program.removal) {
            told.changed.push(program.clone());
        }
    }
    if !told.is_empty() {
        let _ = lock(storage).set_programs(&list);
        report(Message::Change(told));
    }

    load_icons(&list, sources, storage, report);

    let mut sizes = Change::default();
    let missing = |p: &Program| p.size_kb.is_none() && p.location.is_some();
    let total = list.iter().filter(|p| missing(p)).count();
    for (done, program) in list.iter_mut().filter(|p| missing(p)).enumerate() {
        if sources.outdated() {
            break;
        }
        report(Message::Step { stage: Stage::Sizes, done, total });
        if let Some(kb) = sources.size(program) {
            program.size_kb = Some(kb);
            program.size_measured = true;
            let _ = lock(storage).set_program(program);
            sizes.changed.push(program.clone());
        }
    }
    if !sizes.is_empty() {
        report(Message::Change(sizes));
    }
    if !sources.outdated() {
        report(Message::Done);
    }
}

fn load_icons(
    list: &[Program],
    sources: &dyn Sources,
    storage: &Mutex<Storage>,
    report: &mut dyn FnMut(Message),
) {
    let saved: HashMap<ProgramId, String> =
        lock(storage).icon_state().into_iter().map(|(id, source, _)| (id, source)).collect();
    let mut loaded = Vec::new();
    let new = list.iter().filter_map(|program| {
        let source = icon::source(program)?;
        // An update often keeps the path and changes the picture.
        let mark = format!("{source}|{}", program.version.as_deref().unwrap_or(""));
        (saved.get(&program.id) != Some(&mark)).then_some((program, source, mark))
    });
    let new: Vec<_> = new.collect();
    for (done, (program, source, mark)) in new.iter().enumerate() {
        report(Message::Step { stage: Stage::Icons, done, total: new.len() });
        if sources.outdated() {
            break;
        }
        let Some(icon) = sources.icon(source) else { continue };
        if lock(storage).set_icon(&program.id, mark, &icon).is_ok() {
            loaded.push(IconMessage { id: program.id.clone(), plate: icon.plate });
        }
        if loaded.len() == ICONS_PER_MESSAGE {
            report(Message::Icons(std::mem::take(&mut loaded)));
        }
    }
    if !loaded.is_empty() {
        report(Message::Icons(loaded));
    }
}

pub fn lock(storage: &Mutex<Storage>) -> MutexGuard<'_, Storage> {
    storage.lock().unwrap_or_else(PoisonError::into_inner)
}
