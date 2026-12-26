mod common;
use common::program;
use janitor_core::merge::{Context, Snapshot};
use janitor_core::model::{Kind, Program, ProgramId, Removal, Root};
use janitor_core::refresh::{refresh, Message, RealSources, Sources, Stage};
use janitor_core::storage::{Icon, Plate, Storage};
use janitor_core::{store::Package, Error};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_END};

#[derive(Default)]
struct Fake {
    list: Vec<Program>,
    unreadable: Vec<Root>,
    locked: Vec<ProgramId>,
    store: Option<Vec<Program>>,
    icon_loads: Mutex<Vec<String>>,
    /// Somebody wants the list again, from this many sizes on.
    newer_after: Option<usize>,
    measured: AtomicUsize,
}

impl Sources for Fake {
    fn list(&self) -> Snapshot {
        Snapshot {
            programs: self.list.clone(),
            unreadable: self.unreadable.clone(),
            locked: self.locked.clone(),
        }
    }
    fn store(&self, existing: &[Program]) -> Result<Vec<Program>, Error> {
        // Otherwise a Store app would count as already known because of itself.
        assert!(existing.iter().all(|p| p.id.root != Root::Store));
        self.store.clone().ok_or_else(|| Error::Setting(format!("{:?}", Package::default().family)))
    }
    fn look_inside(&self, p: &mut Program) {
        if p.command.as_deref() == Some("nsis") {
            (p.kind, p.removal) = (Kind::Nsis, Removal::Silent);
        }
    }
    fn icon(&self, source: &str) -> Option<Icon> {
        self.icon_loads.lock().unwrap().push(source.into());
        Some(Icon { png: vec![1], plate: Plate::White })
    }
    fn size(&self, _: &Program) -> Option<u64> {
        self.measured.fetch_add(1, Ordering::Relaxed);
        Some(500)
    }
    fn outdated(&self) -> bool {
        self.newer_after.is_some_and(|n| self.measured.load(Ordering::Relaxed) >= n)
    }
}

fn storage(list: &[Program]) -> (TempDir, Mutex<Storage>) {
    let dir = tempfile::tempdir().unwrap();
    let mut storage = Storage::open(dir.path()).0;
    storage.set_programs(list).unwrap();
    (dir, Mutex::new(storage))
}

fn run(old: Vec<Program>, fake: &Fake, storage: &Mutex<Storage>) -> Vec<Message> {
    let mut messages = Vec::new();
    refresh(old, fake, storage, &mut |m| messages.push(m));
    messages
}

fn kinds(messages: &[Message]) -> Vec<&'static str> {
    messages
        .iter()
        .filter(|m| !matches!(m, Message::Step { .. }))
        .map(|m| match m {
            Message::Step { .. } => "step",
            Message::Change(_) => "change",
            Message::Fresh => "fresh",
            Message::Icons(_) => "icons",
            Message::Unreadable(_) => "unreadable",
            Message::Done => "done",
        })
        .collect()
}

fn unreadable(messages: &[Message]) -> &[Root] {
    let found = messages.iter().find_map(|m| match m {
        Message::Unreadable(roots) => Some(&roots[..]),
        _ => None,
    });
    found.unwrap_or_default()
}

fn located(id: &str) -> Program {
    Program { location: Some(r"C:\Probe".into()), icon_source: Some("a.exe".into()), ..program(id) }
}

#[test]
fn store_apps_never_disappear_while_refreshing() {
    let old = vec![program("hklm64:a"), Program { size_kb: Some(1), ..program("store:s") }];
    let fake = Fake { list: vec![old[0].clone()], store: Some(vec![old[1].clone()]), ..Fake::default() };
    let (_dir, storage) = storage(&old);
    let messages = run(old, &fake, &storage);
    assert_eq!(kinds(&messages), ["fresh", "done"]);
    assert!(unreadable(&messages).is_empty());
}

#[test]
fn store_failure_keeps_store_apps() {
    let old = vec![program("hklm64:a"), program("store:s")];
    let fake = Fake { list: vec![old[0].clone()], ..Fake::default() };
    let (_dir, storage) = storage(&old);
    let messages = run(old.clone(), &fake, &storage);
    assert_eq!(unreadable(&messages), [Root::Store]);
    assert_eq!(storage.lock().unwrap().programs(), old);
}

#[test]
fn removed_programs_go_even_from_the_store() {
    let old = vec![program("hklm64:a"), program("store:s"), program("hkcu:locked")];
    let fake = Fake { unreadable: vec![Root::Hkcu], store: Some(vec![]), ..Fake::default() };
    let (_dir, storage) = storage(&old);
    let messages = run(old, &fake, &storage);
    assert_eq!(kinds(&messages), ["change", "fresh", "change", "unreadable", "done"]);
    assert_eq!(unreadable(&messages), [Root::Hkcu]);
    assert_eq!(storage.lock().unwrap().programs(), [program("hkcu:locked")]);
}

#[test]
fn order_and_saving() {
    let app = Program { size_kb: Some(9), icon_source: Some("s.png".into()), ..program("store:s") };
    let fake = Fake { list: vec![located("hklm64:a")], store: Some(vec![app]), ..Fake::default() };
    let (_dir, storage) = storage(&[]);
    let messages = run(vec![], &fake, &storage);
    assert_eq!(kinds(&messages), ["change", "fresh", "change", "icons", "change", "done"]);
    let storage = storage.lock().unwrap();
    let saved = storage.programs();
    let a = saved.iter().find(|p| p.id.root == Root::Hklm64).unwrap();
    assert_eq!((a.size_kb, a.size_measured, saved.len()), (Some(500), true, 2));
    assert_eq!(storage.icon_state().len(), 2);
}

/// Looking into every uninstaller can take seconds, so the list is there first.
#[test]
fn what_only_a_file_tells_comes_after_the_list() {
    let app = Program { size_kb: Some(1), command: Some("nsis".into()), ..program("hkcu:a") };
    let fake = Fake { list: vec![app.clone()], store: Some(vec![]), ..Fake::default() };
    let (_dir, storage) = storage(&[]);
    let messages = run(vec![], &fake, &storage);
    assert_eq!(kinds(&messages), ["change", "fresh", "change", "done"]);
    let saved = storage.lock().unwrap().programs();
    assert_eq!((saved[0].kind, saved[0].removal), (Kind::Nsis, Removal::Silent));
    // Known from now on.
    assert_eq!(kinds(&run(saved, &fake, &storage)), ["fresh", "done"]);
}

#[test]
fn icons_load_again_only_after_a_change() {
    let one = Program { size_kb: Some(1), version: Some("1".into()), ..located("hklm64:a") };
    let two = Program { version: Some("2".into()), ..one.clone() };
    let (_dir, storage) = storage(&[]);
    let mut old = vec![];
    for (list, loads) in [(&one, 1), (&one, 0), (&two, 1)] {
        let fake = Fake { list: vec![list.clone()], store: Some(vec![]), ..Fake::default() };
        run(old, &fake, &storage);
        assert_eq!(*fake.icon_loads.lock().unwrap(), vec!["a.exe"; loads]);
        old = storage.lock().unwrap().programs();
    }
}

#[test]
fn a_gap_is_reported_before_icons_and_sizes() {
    let fake = Fake { list: vec![located("hklm64:a")], unreadable: vec![Root::Hkcu], ..Fake::default() };
    let (_dir, storage) = storage(&[]);
    let messages = run(vec![], &fake, &storage);
    assert_eq!(kinds(&messages), ["change", "fresh", "unreadable", "icons", "change", "done"]);
}

#[test]
fn a_locked_key_keeps_its_program() {
    let old = vec![program("hklm64:locked")];
    let fake = Fake { locked: vec![old[0].id.clone()], store: Some(vec![]), ..Fake::default() };
    let (_dir, storage) = storage(&old);
    assert_eq!(kinds(&run(old.clone(), &fake, &storage)), ["fresh", "done"]);
    assert_eq!(storage.lock().unwrap().programs(), old);
}

/// Otherwise the window waits for a list that is saved with low priority.
#[test]
fn measuring_lowers_the_priority_only_for_itself() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("file"), [0; 4096]).unwrap();
    let probe = Program { location: Some(dir.path().to_str().unwrap().into()), ..program("hklm64:a") };
    assert_eq!(RealSources(Context::system(), Arc::default()).size(&probe), Some(4));
    // SAFETY: only affects this thread. Ending the mode fails when the thread is not in it.
    let still_low = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) }.is_ok();
    assert!(!still_low);
}

#[test]
fn says_what_it_is_doing() {
    let new = Program { size_kb: None, location: Some(r"C:\Tools\New".into()), icon_source: Some("x.ico".into()), ..program("hkcu:New") };
    let (_dir, storage) = storage(&[]);
    let fake = Fake { list: vec![new], store: Some(vec![]), ..Default::default() };
    let steps: Vec<_> = run(vec![], &fake, &storage)
        .into_iter()
        .filter_map(|m| if let Message::Step { stage, done, total } = m { Some((stage, done, total)) } else { None })
        .collect();
    assert_eq!(steps, [(Stage::Registry, 0, 0), (Stage::Store, 0, 0), (Stage::Icons, 0, 1), (Stage::Sizes, 0, 1)]);
}

/// Otherwise what was just removed stays in the list until every folder of the PC is measured.
#[test]
fn makes_way_for_a_newer_reading() {
    let new = |id| Program { size_kb: None, ..located(id) };
    let list = vec![new("hkcu:a"), new("hkcu:b"), new("hkcu:c")];
    let (_dir, storage) = storage(&[]);
    let fake = Fake { list, store: Some(vec![]), newer_after: Some(1), ..Default::default() };
    let messages = run(vec![], &fake, &storage);
    assert_eq!(fake.measured.load(Ordering::Relaxed), 1);
    // What it knows by then is kept and shown. Only the newer one says that it is done.
    assert_eq!(kinds(&messages), ["change", "fresh", "icons", "change"]);
    assert_eq!(storage.lock().unwrap().programs().iter().filter(|p| p.size_kb.is_some()).count(), 1);
}

#[test]
fn a_reading_that_is_outdated_at_once_still_brings_the_list() {
    let (_dir, storage) = storage(&[program("hkcu:gone")]);
    let fake = Fake { list: vec![located("hkcu:a")], store: Some(vec![]), newer_after: Some(0), ..Default::default() };
    let messages = run(vec![program("hkcu:gone")], &fake, &storage);
    assert_eq!(kinds(&messages), ["change", "fresh"]);
    assert!(fake.icon_loads.lock().unwrap().is_empty());
    assert_eq!(storage.lock().unwrap().programs().len(), 1);
}
