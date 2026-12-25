//! What a run says about how far it is. Nothing is started here, the uninstaller is played.

use janitor_core::model::{Program, ProgramId};
use janitor_core::run::{Answer, ItemState, Live, RestorePoint, Run, RunPhase, Step as Doing};
use janitor_removal::flow::{new_run, Flow, Job, State, Timing, World};
use janitor_removal::plan::{Step, Windows};
use janitor_removal::process::{Look, StartError};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

fn program(name: &str) -> Program {
    let mut program: Program = serde_json::from_value(serde_json::json!({
        "id": format!("hkcu:{name}"), "name": name, "version": null, "publisher": null, "sizeKb": null,
        "sizeMeasured": false, "installed": null, "location": null, "command": "C:\\none\\uninstall.exe",
        "quietCommand": null, "iconSource": null, "kind": "other", "group": "apps", "removal": "silent",
    }))
    .unwrap();
    program.quiet_command = Some(r"C:\none\uninstall.exe /S".into());
    program
}

struct Played {
    folder: PathBuf,
    gone: Rc<Cell<bool>>,
    /// Only the helper can make one.
    point: Option<RestorePoint>,
}

/// Deletes one of its files every 400 milliseconds.
struct Deletes {
    folder: PathBuf,
    begun: Instant,
    gone: Rc<Cell<bool>>,
}

impl Job for Deletes {
    fn look(&mut self) -> Look {
        for n in 0..(self.begun.elapsed().as_millis() / 700).min(4) {
            let _ = std::fs::remove_file(self.folder.join(n.to_string()));
        }
        let running = self.begun.elapsed() < Duration::from_millis(3500);
        self.gone.set(!running);
        Look { running, idle: Duration::ZERO, window: false }
    }
    fn exit_code(&self) -> Option<u32> {
        Some(0)
    }
    fn show(&self) -> bool {
        false
    }
    fn end(&mut self) {}
}

impl World for Played {
    fn state(&self, id: &ProgramId) -> State {
        if self.gone.get() { State::Gone } else { State::There(Box::new(program(&id.name))) }
    }
    fn everything(&self) -> Vec<(ProgramId, String)> {
        Vec::new()
    }
    fn save(
        &self,
        _: &Run,
        programs: &[Program],
        step: &mut dyn FnMut(&ProgramId, u64, u64),
    ) -> Result<Vec<(ProgramId, String)>, String> {
        step(&programs[0].id, 0, 4096);
        std::thread::sleep(Duration::from_millis(200));
        step(&programs[0].id, 2048, 4096);
        Ok(Vec::new())
    }
    fn folder(&self, _: &Program) -> Option<PathBuf> {
        Some(self.folder.clone())
    }
    fn clear_entry(&self, _: &Run, _: &Program) -> Result<(), String> {
        panic!()
    }
    fn start(&self, _: &Program, _: &Step) -> Result<Box<dyn Job>, StartError> {
        // The first look at the folder comes before anything is deleted.
        Ok(Box::new(Deletes { folder: self.folder.clone(), begun: Instant::now(), gone: self.gone.clone() }))
    }
    fn steam_button(&self) -> Option<String> {
        None
    }
    fn may_use_helper(&self) -> bool {
        self.point.is_some()
    }
    fn restore_point(&self) -> Option<RestorePoint> {
        self.point
    }
}

#[test]
fn a_run_tells_how_much_is_saved_and_how_much_is_gone() {
    let folder = tempfile::tempdir().unwrap();
    for n in 0..4 {
        std::fs::write(folder.path().join(n.to_string()), vec![1; 100 * 1024]).unwrap();
    }
    let world = Played { folder: folder.path().into(), gone: Rc::default(), point: None };
    let list = [program("Alpha")];
    let (_send, answers) = channel();
    let mut seen: Vec<(RunPhase, Option<usize>, Option<Live>)> = Vec::new();
    let flow = Flow {
        world: &world,
        windows: &Windows::built_in(),
        timing: Timing { poll: Duration::from_millis(50), ..Timing::default() },
        answers: &answers,
        report: &mut |run| seen.push((run.phase, run.current, run.live)),
    };
    let run = flow.remove(new_run(1, String::new(), &list), &list);
    assert_eq!(run.live, None);

    let saving = |done_kb| (RunPhase::Backup, Some(0), Some(Live { step: Doing::Saving, done_kb, total_kb: 4 }));
    assert!(seen.contains(&saving(0)) && seen.contains(&saving(2)), "{seen:?}");
    let removed: Vec<Live> = seen.iter().filter_map(|s| s.2).filter(|l| l.step == Doing::Removing).collect();
    assert!(removed.iter().all(|l| l.total_kb == 400), "{removed:?}");
    assert!(removed.windows(2).all(|two| two[0].done_kb < two[1].done_kb), "{removed:?}");
    assert!(removed.iter().any(|l| l.done_kb > 0 && l.done_kb < 400), "{removed:?}");
}

/// Everything a run says, with one answer for the question whether to go on without a restore point.
fn with_point(point: Option<RestorePoint>, says: &[Answer]) -> (Run, Vec<Run>, bool) {
    let folder = tempfile::tempdir().unwrap();
    let world = Played { folder: folder.path().into(), gone: Rc::default(), point };
    let list = [program("Alpha")];
    let (send, answers) = channel();
    says.iter().for_each(|a| send.send(*a).unwrap());
    drop(send);
    let mut seen: Vec<Run> = Vec::new();
    let flow = Flow {
        world: &world,
        windows: &Windows::built_in(),
        timing: Timing { poll: Duration::from_millis(50), ..Timing::default() },
        answers: &answers,
        report: &mut |run| seen.push(run.clone()),
    };
    let run = flow.remove(new_run(1, String::new(), &list), &list);
    (run, seen, world.gone.get())
}

#[test]
fn a_restore_point_comes_after_the_backup_and_before_the_first_program() {
    let making = |run: &Run| run.live.is_some_and(|l| l.step == Doing::Point);
    for point in [RestorePoint::Made, RestorePoint::Exists, RestorePoint::Off] {
        let (run, seen, gone) = with_point(Some(point), &[]);
        assert_eq!((run.restore_point, run.items[0].state, gone), (Some(point), ItemState::Done, true));
        assert!(!seen.iter().any(|r| r.phase == RunPhase::AskNoPoint));
        let at = seen.iter().position(making).unwrap();
        assert!(seen[at].phase == RunPhase::Backup && seen[at].backup.is_some());
        assert!(!seen[at + 1..].iter().any(making));
    }
    // Without the helper nobody speaks about it.
    let (run, seen, _) = with_point(None, &[]);
    assert_eq!(run.restore_point, None);
    assert!(!seen.iter().any(making));
}

#[test]
fn without_a_restore_point_the_person_decides() {
    let failed = Some(RestorePoint::Failed);
    let (run, seen, gone) = with_point(failed, &[Answer::GoOn]);
    assert!(seen.iter().any(|r| r.phase == RunPhase::AskNoPoint && !r.finished()));
    assert_eq!((run.phase, run.items[0].state, gone), (RunPhase::Done, ItemState::Done, true));
    // Also if nobody can answer any more.
    for says in [&[Answer::Pause, Answer::Cancel][..], &[]] {
        let (run, _, gone) = with_point(failed, says);
        assert_eq!((run.phase, run.items[0].state, gone), (RunPhase::Done, ItemState::Skipped, false));
        assert_eq!(run.items[0].note.as_deref(), Some("stopped"));
    }
}

/// Adding up a folder holds it open for a moment. That must not keep an uninstaller from deleting it.
#[test]
fn looking_into_a_folder_does_not_keep_it_from_being_deleted() {
    let base = tempfile::tempdir().unwrap();
    let (top, inner) = (base.path().join("App"), base.path().join(r"App\Data"));
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("a"), "a").unwrap();
    let mut open = [std::fs::read_dir(&top).unwrap(), std::fs::read_dir(&inner).unwrap()];
    assert!(open.iter_mut().all(|folder| folder.next().is_some()));
    // Deletes the plain way, as uninstallers do. The standard library is more forgiving.
    let done = std::process::Command::new("cmd").args(["/c", "rd", "/s", "/q"]).arg(&top).status().unwrap();
    assert!(done.success());
    assert!(!top.exists());
    drop(open);
}
