//! Whole runs against our own registry keys, folders and the fake uninstaller.

use janitor_core::classify::{classify, Drive, Files, RealFiles, Rules};
use janitor_core::location::Protected;
use janitor_core::merge::{scan, Context};
use janitor_core::model::{Kind, Program, ProgramId, Removal, Root};
use janitor_core::registry::{read_one, Branch, Roots};
use janitor_core::run::{Answer, ItemState, RestorePoint, Run, RunPhase};
use janitor_removal::flow::{new_run, recover, Flow, Job, State, Timing, World};
use janitor_removal::plan::{Step, Windows};
use janitor_removal::process::StartError;
use janitor_removal::system::{state, System, Vault};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use tempfile::TempDir;
use windows_registry::CURRENT_USER;

const FAKE: &str = env!("CARGO_BIN_EXE_fake-uninstaller");
static NEXT: AtomicU32 = AtomicU32::new(0);

/// Remembers what it was asked and refuses what the test wants.
#[derive(Default)]
struct Notes {
    saved: RefCell<Vec<String>>,
    refuses: Vec<&'static str>,
    broken: bool,
    path: String,
}

impl Vault for Notes {
    fn save(&self, _: i64, _: &str, programs: &[Program], _: &mut dyn FnMut(&ProgramId, u64, u64)) -> Result<Vec<(ProgramId, String)>, String> {
        if self.broken {
            return Err("space".into());
        }
        let refused = |p: &&Program| self.refuses.contains(&p.id.name.as_str());
        self.saved.borrow_mut().extend(programs.iter().filter(|p| !refused(p)).map(|p| p.id.name.clone()));
        Ok(programs.iter().filter(refused).map(|p| (p.id.clone(), "locked:notes.txt".into())).collect())
    }

    fn clear_entry(&self, _: i64, program: &ProgramId) -> Result<(), String> {
        assert!(self.saved.borrow().contains(&program.name), "cleared without a backup");
        CURRENT_USER.remove_tree(format!(r"{}\{}", self.path, program.name)).map_err(|e| e.to_string())
    }
}

struct Pc {
    system: System<Notes>,
    root: String,
    folders: TempDir,
}

impl Pc {
    fn new() -> Self {
        let root = format!(r"Software\JanitorTest\flow-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        CURRENT_USER.create(&root).unwrap();
        let empty = Branch { machine: false, path: format!(r"{root}\none") };
        let own = Branch { machine: false, path: root.clone() };
        let context = Context {
            roots: Roots { hklm64: empty.clone(), hklm32: empty, hkcu: own },
            rules: Rules::built_in(),
            protected: Protected::default(),
            files: Box::new(RealFiles),
            steam: None,
        };
        let vault = Notes { path: root.clone(), ..Default::default() };
        Self { system: System { context, vault, helper: None }, root, folders: TempDir::new().unwrap() }
    }

    fn add(&self, name: &str, way: &str, silent: bool) -> Program {
        let key = CURRENT_USER.create(format!(r"{}\{name}", self.root)).unwrap();
        let folder = self.folders.path().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let uninstaller = folder.join("u.exe");
        // Windows may hold the one of the round before for a moment after its end.
        let start = Instant::now();
        while let Err(e) = std::fs::copy(FAKE, &uninstaller) {
            assert!(e.raw_os_error() == Some(32) && start.elapsed() < Duration::from_secs(5), "{e}");
            std::thread::sleep(Duration::from_millis(50));
        }
        // The folder cannot delete the file that runs, so `half` gets its work from outside.
        let file = if way == "half" { FAKE.to_string() } else { uninstaller.display().to_string() };
        let command = format!("\"{file}\" {way} {}\\{name} \"{}\"", self.root, folder.display());
        key.set_string("DisplayName", name).unwrap();
        key.set_string("InstallLocation", folder.display().to_string()).unwrap();
        key.set_string("UninstallString", &command).unwrap();
        if silent {
            key.set_string("QuietUninstallString", &command).unwrap();
        }
        self.program(name)
    }

    /// Two commands that do not do the same.
    fn both(&self, name: &str, quiet: &str, way: &str) -> Program {
        let command = self.add(name, way, false).command.unwrap();
        self.set(name, "QuietUninstallString", &command.replace(&format!("\" {way} "), &format!("\" {quiet} ")));
        self.program(name)
    }

    fn set(&self, name: &str, value: &str, text: &str) {
        CURRENT_USER.create(format!(r"{}\{name}", self.root)).unwrap().set_string(value, text).unwrap();
    }

    fn program(&self, name: &str) -> Program {
        let id = ProgramId { root: Root::Hkcu, name: name.into() };
        let c = &self.system.context;
        classify(read_one(&c.roots, &id).unwrap().unwrap(), &c.rules, &c.protected, &*c.files)
    }

    fn exists(&self, name: &str) -> bool {
        CURRENT_USER.open(format!(r"{}\{name}", self.root)).is_ok()
    }

    fn run(&self, programs: &[Program], each: impl FnMut(&Run, &Sender<Answer>)) -> Run {
        // Long enough for a PC that is busy with other things.
        self.run_in(&self.system, 2500, programs, each)
    }

    fn run_in(&self, world: &dyn World, settle: u64, programs: &[Program], mut each: impl FnMut(&Run, &Sender<Answer>)) -> Run {
        let (send, answers) = channel();
        let timing = Timing {
            poll: Duration::from_millis(30),
            settle: Duration::from_millis(settle),
            busy: Duration::from_millis(30),
            patience: Some(Duration::from_millis(1500)),
        };
        let mut report = |run: &Run| each(run, &send);
        let flow = Flow {
            world,
            windows: &Windows::built_in(),
            timing,
            answers: &answers,
            report: &mut report,
        };
        flow.remove(new_run(7, "2026-12-23T19:00:00".into(), programs), programs)
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.root);
    }
}

/// The test PC, and what was tried on it.
struct Watched<'a> {
    pc: &'a Pc,
    /// Whether Windows would ask before the window opens.
    asks: bool,
    /// What `free` finds to close.
    held: bool,
    frees: Cell<u32>,
    /// Whether each start was a silent one.
    starts: RefCell<Vec<bool>>,
}

impl<'a> Watched<'a> {
    fn new(pc: &'a Pc) -> Self {
        Self { pc, asks: false, held: false, frees: Cell::new(0), starts: RefCell::default() }
    }

    fn tried(&self) -> (u32, Vec<bool>) {
        (self.frees.take(), self.starts.take())
    }
}

impl World for Watched<'_> {
    fn state(&self, id: &ProgramId) -> State {
        self.pc.system.state(id)
    }
    fn closely(&self, id: &ProgramId) -> State {
        self.pc.system.closely(id)
    }
    fn everything(&self) -> Vec<(ProgramId, String)> {
        self.pc.system.everything()
    }
    fn save(&self, run: &Run, programs: &[Program], step: &mut dyn FnMut(&ProgramId, u64, u64)) -> Result<Vec<(ProgramId, String)>, String> {
        self.pc.system.save(run, programs, step)
    }
    fn clear_entry(&self, run: &Run, program: &Program) -> Result<(), String> {
        self.pc.system.clear_entry(run, program)
    }
    fn start(&self, program: &Program, step: &Step) -> Result<Box<dyn Job>, StartError> {
        self.starts.borrow_mut().push(!step.has_window());
        self.pc.system.start(program, step)
    }
    fn asks(&self, _: &Program, _: &Step) -> bool {
        self.asks
    }
    fn free(&self, program: &Program) -> bool {
        self.frees.set(self.frees.get() + 1);
        let key = CURRENT_USER.create(format!(r"{}\{}", self.pc.root, program.id.name)).unwrap();
        let _ = key.remove_value("Held");
        self.held
    }
    fn steam_button(&self) -> Option<String> {
        None
    }
    fn may_use_helper(&self) -> bool {
        false
    }
}

/// Every uninstaller here was made with NSIS.
struct Nsis;

impl Files for Nsis {
    fn drive(&self, letter: char) -> Drive {
        RealFiles.drive(letter)
    }
    fn exists(&self, path: &str) -> bool {
        RealFiles.exists(path)
    }
    fn is_nsis(&self, _: &str) -> bool {
        true
    }
}

fn states(run: &Run) -> Vec<(ItemState, Option<&str>)> {
    run.items.iter().map(|i| (i.state, i.note.as_deref())).collect()
}

#[test]
fn saves_first_then_removes() {
    let pc = Pc::new();
    let p = pc.add("A", "works-but-complains", true);
    let mut phases = Vec::new();
    let run = pc.run(&[p], |run, _| {
        if run.phase == RunPhase::Backup {
            assert!(pc.exists("A"));
        }
        phases.push(run.phase);
    });
    phases.dedup();
    assert_eq!(phases, [RunPhase::Backup, RunPhase::Working, RunPhase::Done]);
    assert_eq!(states(&run), [(ItemState::Done, None)]);
    assert_eq!(run.backup, Some(7));
    assert!(!pc.exists("A"));
}

#[test]
fn waits_for_a_copy_in_the_temp_folder() {
    let pc = Pc::new();
    let p = pc.add("A", "copies-itself", true);
    assert_eq!(states(&pc.run(&[p], |_, _| {})), [(ItemState::Done, None)]);
}

/// The first process is over long before the entry goes, and nobody waits for that afterwards.
#[test]
fn nsis_runs_by_itself_until_its_copy_is_done() {
    let mut pc = Pc::new();
    pc.system.context.files = Box::new(Nsis);
    let p = pc.add("A", "copies-itself", false);
    let State::There(close) = pc.system.closely(&p.id) else { panic!() };
    assert_eq!((close.kind, close.removal), (Kind::Nsis, Removal::Silent));
    let world = Watched::new(&pc);
    let run = pc.run_in(&world, 100, &[p], |_, _| {});
    assert_eq!(states(&run), [(ItemState::Done, None)]);
    assert_eq!(world.tried(), (0, vec![true]));
}

#[test]
fn what_does_not_go_silently_opens_its_own_window() {
    let pc = Pc::new();
    let world = Watched::new(&pc);
    for quiet in ["fails", "lies", "crashes"] {
        let mut told = Vec::new();
        let run = pc.run_in(&world, 300, &[pc.both("A", quiet, "window")], |run, _| {
            if run.guide.as_ref().is_some_and(|g| !g.quiet) {
                told.push(run.items[0].note.clone());
            }
        });
        assert_eq!(states(&run), [(ItemState::Done, None)], "{quiet}");
        assert_eq!(world.tried(), (1, vec![true, false]), "{quiet}");
        assert_eq!(told[0].as_deref(), Some("byHand"), "{quiet}");
        assert!(!pc.exists("A"));
    }
    // The file of the silent command is not even there.
    let p = pc.both("A", "lies", "window");
    pc.set("A", "QuietUninstallString", &p.quiet_command.unwrap().replace("u.exe", "none.exe"));
    let run = pc.run_in(&world, 300, &[pc.program("A")], |_, _| {});
    assert_eq!(states(&run), [(ItemState::Done, None)]);
    // Nothing keeps a file open that is not there.
    assert_eq!(world.tried(), (0, vec![true, false]));
}

#[test]
fn the_window_opens_by_itself_only_once() {
    let pc = Pc::new();
    let world = Watched::new(&pc);
    let mut asked = 0;
    let run = pc.run_in(&world, 100, &[pc.both("A", "fails", "lies")], |run, answer| {
        if run.items[0].state == ItemState::StillThere {
            asked += 1;
            answer.send(if asked == 1 { Answer::Again } else { Answer::Skip }).unwrap();
        }
    });
    assert_eq!(states(&run), [(ItemState::Skipped, Some("noEffect"))]);
    assert_eq!(world.tried(), (1, vec![true, false, false]));
}

#[test]
fn what_is_in_use_is_freed_and_tried_once_more() {
    let pc = Pc::new();
    let world = Watched { held: true, ..Watched::new(&pc) };
    let p = pc.both("A", "held", "window");
    pc.set("A", "Held", "x");
    assert_eq!(states(&pc.run_in(&world, 100, &[p], |_, _| {})), [(ItemState::Done, None)]);
    assert_eq!(world.tried(), (1, vec![true, true]));
    // It did not help, so its window comes next.
    assert_eq!(states(&pc.run_in(&world, 100, &[pc.both("A", "fails", "window")], |_, _| {})), [(ItemState::Done, None)]);
    assert_eq!(world.tried(), (1, vec![true, true, false]));
}

/// One question per run is enough. A second one only comes if the person wants it.
#[test]
fn a_window_that_windows_asks_about_waits_for_a_click() {
    let pc = Pc::new();
    let world = Watched { asks: true, ..Watched::new(&pc) };
    for (say, state, starts) in [
        (Answer::Again, (ItemState::Done, None), vec![true, false]),
        (Answer::Skip, (ItemState::Skipped, Some("exit:1603")), vec![true]),
    ] {
        let mut asked = Vec::new();
        let run = pc.run_in(&world, 100, &[pc.both("A", "fails", "window")], |run, answer| {
            if run.items[0].state == ItemState::StillThere {
                asked.push(run.items[0].note.clone().unwrap());
                answer.send(say).unwrap();
            }
        });
        assert_eq!(asked, ["byHand:exit:1603"]);
        assert_eq!(states(&run), [state]);
        assert_eq!(world.tried().1, starts);
    }
}

#[test]
fn a_no_and_a_restart_are_answers_and_no_failures() {
    let pc = Pc::new();
    let world = Watched { held: true, ..Watched::new(&pc) };
    for (quiet, state) in [
        ("exit-1602", (ItemState::Failed, Some("exit:1602"))),
        ("exit-1223", (ItemState::Failed, Some("exit:1223"))),
        ("exit-1618", (ItemState::Failed, Some("installerBusy"))),
        ("restart", (ItemState::Restart, None)),
    ] {
        let run = pc.run_in(&world, 100, &[pc.both("A", quiet, "window")], |_, _| {});
        assert_eq!(states(&run), [state], "{quiet}");
        let (frees, starts) = world.tried();
        assert!(frees == 0 && !starts.contains(&false), "{quiet}");
    }
    let run = pc.run_in(&world, 100, &[pc.both("A", "hangs", "window")], |run, answer| {
        if run.guide.as_ref().is_some_and(|g| g.quiet) {
            answer.send(Answer::EndAndGoOn).unwrap();
        }
    });
    assert_eq!(states(&run), [(ItemState::Failed, Some("ended"))]);
    assert_eq!(world.tried(), (0, vec![true]));
}

/// The folder stays for the page with the leftovers.
#[test]
fn without_an_uninstaller_the_entry_goes_and_the_folder_stays() {
    let pc = Pc::new();
    let world = Watched::new(&pc);
    let break_it: [fn(&std::path::Path); 2] = [|file| std::fs::remove_file(file).unwrap(), |file| std::fs::write(file, "no program").unwrap()];
    for (i, broken) in break_it.iter().enumerate() {
        for silent in [true, false] {
            pc.add("A", "works", silent);
            let folder = pc.folders.path().join("A");
            std::fs::write(folder.join("a.dll"), "x").unwrap();
            broken(&folder.join("u.exe"));
            let run = pc.run_in(&world, 100, &[pc.program("A")], |_, _| {});
            assert_eq!(states(&run), [(ItemState::Done, Some("noUninstaller"))], "{i} {silent}");
            assert!(!pc.exists("A") && folder.join("a.dll").exists());
            assert_eq!(world.tried(), (0, vec![]));
            std::fs::remove_dir_all(folder).unwrap();
        }
    }
    // One that takes itself along but forgets its entry.
    let p = pc.both("A", "leaves", "works");
    std::fs::write(pc.folders.path().join(r"A\a.dll"), "x").unwrap();
    let run = pc.run_in(&world, 100, &[p], |_, _| {});
    assert_eq!(states(&run), [(ItemState::Done, Some("entry"))]);
    assert_eq!(world.tried(), (0, vec![true]));
    assert!(!pc.exists("A") && pc.folders.path().join("A").exists());
}

#[test]
fn a_success_without_effect_is_no_success() {
    let pc = Pc::new();
    let list = [pc.add("A", "lies", true), pc.add("B", "fails", true), pc.add("C", "crashes", true)];
    let run = pc.run(&list, |_, _| {});
    assert_eq!(states(&run)[0], (ItemState::Failed, Some("noEffect")));
    assert_eq!(states(&run)[1], (ItemState::Failed, Some("exit:1603")));
    assert_eq!(run.items[2].state, ItemState::Failed);
    assert!(pc.exists("A") && pc.exists("B") && pc.exists("C"));
}

#[test]
fn without_a_backup_nothing_is_removed() {
    let mut pc = Pc::new();
    let list = [pc.add("A", "works-but-complains", true), pc.add("B", "works-but-complains", true)];
    pc.system.vault.refuses = vec!["A"];
    let run = pc.run(&list, |_, _| {});
    assert_eq!(states(&run), [(ItemState::NotSaved, Some("locked:notes.txt")), (ItemState::Done, None)]);
    assert!(pc.exists("A") && !pc.exists("B"));

    pc.system.vault.broken = true;
    let run = pc.run(&list[..1], |_, _| {});
    assert_eq!(run.phase, RunPhase::NothingSaved);
    assert!(pc.exists("A"));
}

#[test]
fn only_the_entry_is_left() {
    let pc = Pc::new();
    let p = pc.add("A", "half", true);
    // The uninstaller goes with its folder, only the entry stays.
    let key = CURRENT_USER.create(format!(r"{}\A", pc.root)).unwrap();
    let own = pc.folders.path().join("u.exe");
    std::fs::copy(FAKE, &own).unwrap();
    let command = p.quiet_command.as_ref().unwrap().replace(FAKE, &own.display().to_string());
    key.set_string("QuietUninstallString", &command).unwrap();
    key.set_string("UninstallString", pc.folders.path().join(r"A\u.exe").display().to_string()).unwrap();
    let run = pc.run(&[pc.program("A")], |_, _| {});
    assert_eq!(states(&run), [(ItemState::Done, Some("entry"))]);
    assert!(!pc.exists("A"));
}

#[test]
fn a_closed_window_asks_again_or_skips() {
    let pc = Pc::new();
    let p = pc.add("A", "lies", false);
    let mut asked = 0;
    let run = pc.run(&[p], |run, answer| {
        if run.items[0].state == ItemState::StillThere {
            asked += 1;
            answer.send(if asked == 1 { Answer::Again } else { Answer::Skip }).unwrap();
        }
    });
    assert_eq!(asked, 2);
    assert_eq!(states(&run), [(ItemState::Skipped, Some("noEffect"))]);
}

#[test]
fn stopping_leaves_the_rest_alone() {
    let pc = Pc::new();
    let list = [pc.add("A", "window", false), pc.add("B", "works-but-complains", true)];
    let run = pc.run(&list, |run, answer| {
        if run.current == Some(0) && !run.pausing {
            let guide = run.guide.as_ref().unwrap();
            assert_eq!((guide.vendor.as_str(), guide.button.as_deref()), ("A", None));
            answer.send(Answer::Pause).unwrap();
        }
    });
    assert_eq!(states(&run), [(ItemState::Done, None), (ItemState::Skipped, Some("stopped"))]);
    assert!(pc.exists("B"));
}

#[test]
fn a_silent_wait_is_announced_and_can_be_ended() {
    let pc = Pc::new();
    let list = [pc.add("A", "hangs", true), pc.add("B", "works-but-complains", true)];
    let mut told = false;
    let run = pc.run(&list, |run, answer| {
        if run.guide.as_ref().is_some_and(|g| g.quiet) && !told {
            told = true;
            answer.send(Answer::EndAndGoOn).unwrap();
        }
    });
    assert!(told);
    assert_eq!(states(&run), [(ItemState::Failed, Some("ended")), (ItemState::Done, None)]);
}

#[test]
fn a_restart_is_reported_and_never_done() {
    let pc = Pc::new();
    let run = pc.run(&[pc.add("A", "restart", true)], |_, _| {});
    assert_eq!(states(&run), [(ItemState::Restart, None)]);
}

#[test]
fn what_changed_or_vanished_meanwhile_is_not_touched() {
    let pc = Pc::new();
    let list = [pc.add("A", "works-but-complains", true), pc.add("B", "works-but-complains", true)];
    CURRENT_USER.create(format!(r"{}\A", pc.root)).unwrap().set_string("DisplayName", "Other").unwrap();
    CURRENT_USER.remove_tree(format!(r"{}\B", pc.root)).unwrap();
    let run = pc.run(&list, |_, _| {});
    assert_eq!(states(&run), [(ItemState::Failed, Some("changed")), (ItemState::Done, Some("alreadyGone"))]);
    assert!(pc.exists("A"));
}

#[test]
fn one_command_removes_all_that_share_it() {
    let pc = Pc::new();
    let a = pc.add("A", "works-but-complains", false);
    pc.add("B", "lies", false);
    let key = CURRENT_USER.create(format!(r"{}\B", pc.root)).unwrap();
    key.set_string("UninstallString", a.command.as_ref().unwrap()).unwrap();
    let list = [pc.program("A"), pc.program("B")];
    let (mut starts, mut was_there) = (0, false);
    let run = pc.run(&list, |run, answer| {
        // It says so again when nothing has happened for a while, that is no second start.
        if run.guide.as_ref().is_some_and(|g| g.covers.len() == 2 && !g.quiet) {
            starts += usize::from(!was_there);
        }
        was_there = run.guide.is_some();
        if run.items.iter().any(|i| i.state == ItemState::StillThere) {
            answer.send(Answer::Skip).unwrap();
        }
    });
    assert_eq!(starts, 1);
    assert_eq!(states(&run), [(ItemState::Done, None), (ItemState::Skipped, Some("exit:7"))]);
}

#[test]
fn bare_entries_of_the_whole_pc_are_refused_without_the_helper() {
    let pc = Pc::new();
    let mut p = pc.add("A", "works-but-complains", true);
    struct Machine<'a>(&'a Pc);
    impl World for Machine<'_> {
        fn state(&self, _: &ProgramId) -> State {
            let State::There(mut p) = self.0.system.state(&ProgramId { root: Root::Hkcu, name: "A".into() }) else {
                panic!()
            };
            p.id.root = Root::Hklm64;
            p.removal = Removal::EntryOnly;
            State::There(p)
        }
        fn everything(&self) -> Vec<(ProgramId, String)> {
            Vec::new()
        }
        fn save(&self, _: &Run, _: &[Program], _: &mut dyn FnMut(&ProgramId, u64, u64)) -> Result<Vec<(ProgramId, String)>, String> {
            panic!("nothing to save")
        }
        fn clear_entry(&self, _: &Run, _: &Program) -> Result<(), String> {
            panic!()
        }
        fn start(
            &self,
            _: &Program,
            _: &Step,
        ) -> Result<Box<dyn Job>, StartError> {
            panic!("must not start")
        }
        fn steam_button(&self) -> Option<String> {
            None
        }
        fn may_use_helper(&self) -> bool {
            false
        }
    }
    p.id.root = Root::Hklm64;
    let (_send, answers) = channel();
    let flow = Flow {
        world: &Machine(&pc),
        windows: &Windows::built_in(),
        timing: Timing::default(),
        answers: &answers,
        report: &mut |_| {},
    };
    let list = [p];
    let run = flow.remove(new_run(1, String::new(), &list), &list);
    assert_eq!(states(&run), [(ItemState::Failed, Some("needsSetup"))]);
    assert!(pc.exists("A"));
}

#[test]
fn the_list_of_this_pc_can_be_read_again_one_by_one() {
    let context = Context::system();
    let programs = scan(&context).programs;
    for p in programs.iter().take(20) {
        assert!(matches!(state(&context, &p.id), State::There(now) if now.name == p.name), "{}", p.id);
    }
}

#[test]
fn an_interrupted_run_is_looked_at_and_not_continued() {
    let pc = Pc::new();
    let list = [pc.add("A", "works", true), pc.add("B", "works", true)];
    CURRENT_USER.remove_tree(format!(r"{}\A", pc.root)).unwrap();
    let mut run = new_run(1, String::new(), &list);
    run.phase = RunPhase::Working;
    run.items[0].state = ItemState::Running;
    let run = recover(run, &|id| state(&pc.system.context, id));
    assert_eq!(run.phase, RunPhase::Done);
    assert_eq!(states(&run), [(ItemState::Done, None), (ItemState::Skipped, Some("interrupted"))]);
    assert!(pc.exists("B"));
}

/// The helper answers for a program of the whole PC, and nothing else is started for it.
#[test]
fn what_the_helper_starts_is_not_started_again() {
    use janitor_removal::plan::{by_hand, step};
    use janitor_removal::process::{start_note, Look, LOST};
    use janitor_removal::system::Administrator;

    struct Nowhere;
    impl Vault for Nowhere {
        fn save(&self, _: i64, _: &str, _: &[Program], _: &mut dyn FnMut(&ProgramId, u64, u64)) -> Result<Vec<(ProgramId, String)>, String> {
            panic!()
        }
        fn clear_entry(&self, _: i64, _: &ProgramId) -> Result<(), String> {
            panic!()
        }
        fn free(&self, program: &Program, _: &[Program]) -> bool {
            program.id.root == Root::Hkcu
        }
    }
    struct Over(u32);
    impl Job for Over {
        fn look(&mut self) -> Look {
            Look { running: false, idle: Duration::ZERO, window: false }
        }
        fn exit_code(&self) -> Option<u32> {
            Some(self.0)
        }
        fn show(&self) -> bool {
            false
        }
        fn end(&mut self) {}
    }
    struct Helps;
    impl Administrator for Helps {
        fn remember(&self, _: i64, _: &ProgramId) {}
        fn clear_entry(&self, _: i64, id: &ProgramId) -> Result<(), String> {
            Err(format!("helper:{}", id.name))
        }
        fn restore_point(&self) -> RestorePoint {
            RestorePoint::Off
        }
        fn remove(&self, id: &ProgramId) -> Option<Result<Box<dyn Job>, StartError>> {
            Some(match id.name.as_str() {
                "Lost" => Err(StartError::Windows(windows::core::HRESULT(LOST as i32).into())),
                _ => Ok(Box::new(Over(42))),
            })
        }
        fn window(&self, id: &ProgramId) -> Option<Result<Box<dyn Job>, StartError>> {
            (id.name == "A").then(|| Ok(Box::new(Over(43)) as Box<dyn Job>))
        }
        fn opens(&self, program: &Program) -> bool {
            program.id.name != "Other"
        }
        fn free(&self, id: &ProgramId) -> bool {
            id.to_string() == "hklm64:A"
        }
    }
    let world = System { context: Context::system(), vault: Nowhere, helper: Some(Box::new(Helps)) };
    let pc = Pc::new();
    let mut p = pc.both("A", "works", "window");
    let own = p.clone();
    p.id.root = Root::Hklm64;
    let step: Step = step(&p).unwrap();
    assert_eq!(world.start(&p, &step).ok().unwrap().exit_code(), Some(42));
    // It has to hear that the window is meant, or it would do the same as before.
    let window = by_hand(&p, &step).unwrap();
    assert_eq!(world.start(&p, &window).ok().unwrap().exit_code(), Some(43));
    // Windows asks for what it would not open, for everything without it, and for uninstallers that want these rights.
    assert!(!world.asks(&p, &window) && pc.system.asks(&p, &window));
    let other = Program { id: ProgramId { name: "Other".into(), ..p.id.clone() }, ..p.clone() };
    assert!(world.asks(&other, &window) && !world.asks(&own, &window));
    // If it refuses although it looked fine, nobody agreed to another question.
    let refused = Program { id: ProgramId { name: "Refused".into(), ..p.id.clone() }, ..p.clone() };
    assert!(!world.asks(&refused, &window));
    let Err(StartError::Windows(e)) = world.start(&refused, &window) else { panic!("started by itself") };
    assert_eq!(start_note(&e), "start:80070005");
    // It makes room for what belongs to the whole PC, the app does it for what belongs to this account.
    assert!(world.free(&p) && world.free(&own) && !world.free(&other));
    let regedit = janitor_core::command::split(r"C:\Windows\regedit.exe").unwrap();
    assert!(world.asks(&own, &Step::Vendor { command: regedit, silent: false }));
    p.id.name = "Lost".into();
    let Err(StartError::Windows(e)) = world.start(&p, &step) else { panic!() };
    assert_eq!(start_note(&e), "helperLost");
    // It also clears the entry, not the backup of the account.
    let run = new_run(1, String::new(), &[]);
    assert_eq!(world.clear_entry(&run, &p), Err("helper:Lost".into()));
    assert_eq!((world.may_use_helper(), world.restore_point()), (true, Some(RestorePoint::Off)));
}
