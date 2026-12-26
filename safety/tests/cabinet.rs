//! What the helper keeps for the whole PC. Works only in a temp folder and below one test key.

mod common;
use common::*;
use janitor_core::model::{Program, Removal};
use janitor_safety::backup::Error;
use janitor_safety::cabinet::Cabinet;
use janitor_safety::leftovers::{of_removed, Find, Kind, Traces};
use std::path::PathBuf;

struct Pc {
    world: World,
    gone: Program,
}

impl Pc {
    /// A program of the whole PC with a folder, a dead shortcut and something of the account.
    fn new() -> Self {
        let world = World::new();
        let home = world.base.join(r"Machine\Probe");
        world.write(r"Machine\Probe\probe.exe", "x");
        world.write(r"Local\Probe\state.db", "x");
        let gone = Program { location: Some(home.display().to_string()), ..world.install("hklm64:Probe", "Probe") };
        std::fs::create_dir(world.base.join("kept")).unwrap();
        Self { world, gone }
    }

    fn cabinet(&self) -> Cabinet {
        Cabinet::new(self.world.base.join("kept"), self.world.places(), self.world.roots())
    }

    /// The list the app shows. It is made from other notes than those of the cabinet.
    fn finds(&self) -> Vec<Find> {
        let traces = Traces::of(&self.gone, &self.world.places());
        of_removed(&self.gone, &traces, &[], &self.world.places()).unwrap()
    }

    fn mark(&self, machine: bool) -> String {
        self.finds().iter().find(|f| f.machine == machine).unwrap().mark()
    }
}

fn files(folder: PathBuf) -> usize {
    std::fs::read_dir(folder).map_or(0, |e| e.count())
}

#[test]
fn a_leftover_of_the_whole_pc_goes_and_comes_back() {
    let pc = Pc::new();
    let cabinet = pc.cabinet();
    assert!(!cabinet.knows(5, &pc.gone.id));
    cabinet.remember(5, &pc.gone).unwrap();
    assert!(cabinet.knows(5, &pc.gone.id) && !cabinet.knows(6, &pc.gone.id));
    cabinet.put(5, &pc.gone.id, &pc.mark(true), &[]).unwrap();
    assert!(!pc.world.exists(r"Machine\Probe"));
    let kept = cabinet.list(5);
    assert_eq!((kept.len(), kept[0].kind, kept[0].program.as_str()), (1, Kind::Folder, "hklm64:Probe"));
    assert_eq!(cabinet.backups(), [5]);
    cabinet.back(5, kept[0].number).unwrap();
    assert!(pc.world.exists(r"Machine\Probe\probe.exe") && cabinet.list(5).is_empty());
}

#[test]
fn it_only_takes_what_it_finds_itself() {
    let pc = Pc::new();
    let cabinet = pc.cabinet();
    let mark = pc.mark(true);
    // Nobody told it about this program before it went.
    assert!(matches!(cabinet.put(5, &pc.gone.id, &mark, &[]), Err(Error::NoBackup(5))));
    cabinet.remember(5, &pc.gone).unwrap();
    // The account does that itself, without these rights.
    assert!(matches!(cabinet.put(5, &pc.gone.id, &pc.mark(false), &[]), Err(Error::Changed)));
    assert!(matches!(cabinet.put(5, &pc.gone.id, "0123456789abcdef", &[]), Err(Error::Changed)));
    // It is still installed.
    let still = cabinet.put(5, &pc.gone.id, &mark, std::slice::from_ref(&pc.gone));
    assert!(matches!(still, Err(Error::StillThere)));
    // Another program lies there by now.
    let other = Program { id: "hkcu:New".parse().unwrap(), ..pc.gone.clone() };
    assert!(cabinet.put(5, &pc.gone.id, &mark, &[other]).is_err());
    assert!(pc.world.exists(r"Machine\Probe\probe.exe") && pc.world.exists(r"Local\Probe\state.db"));
    assert!(cabinet.remember(0, &pc.gone).is_err() && cabinet.remember(-1, &pc.gone).is_err());
}

#[test]
fn a_note_about_another_program_counts_for_nothing() {
    let pc = Pc::new();
    let cabinet = pc.cabinet();
    cabinet.remember(5, &pc.gone).unwrap();
    let note = std::fs::read_dir(pc.world.base.join(r"kept\5")).unwrap().next().unwrap().unwrap().path();
    let text = std::fs::read_to_string(&note).unwrap();
    std::fs::write(&note, text.replace("hklm64:Probe", "hklm64:Other")).unwrap();
    assert!(!cabinet.knows(5, &pc.gone.id));
}

#[test]
fn an_entry_whose_program_is_gone_goes_and_comes_back() {
    let pc = Pc::new();
    let cabinet = pc.cabinet();
    assert!(matches!(cabinet.clear_entry(5, &pc.gone), Err(Error::StillThere)));
    let bare = Program { removal: Removal::EntryOnly, ..pc.gone.clone() };
    for wrong in ["hkcu:Probe", "store:Probe_1", r"hklm64:Probe\Deep"] {
        let wrong = Program { id: wrong.parse().unwrap(), ..bare.clone() };
        assert!(cabinet.clear_entry(5, &wrong).is_err());
    }
    let nameless = Program { id: janitor_core::model::ProgramId { name: String::new(), ..bare.id.clone() }, ..bare.clone() };
    assert!(cabinet.clear_entry(5, &nameless).is_err());
    assert!(pc.world.key.exists(r"hklm64\Probe"));

    // Its uninstaller is missing, so nothing else will ever take the entry.
    for bare in [Program { removal: Removal::NoUninstaller, ..bare.clone() }, bare] {
        cabinet.clear_entry(5, &bare).unwrap();
        assert!(!pc.world.key.exists(r"hklm64\Probe") && pc.world.key.exists("hklm64"));
        let kept = cabinet.list(5);
        assert_eq!((kept.len(), kept[0].kind), (1, Kind::Entry));
        cabinet.back(5, kept[0].number).unwrap();
        assert!(pc.world.key.exists(r"hklm64\Probe"));
    }
    // Its folder is no leftover while the entry is there.
    cabinet.remember(5, &pc.gone).unwrap();
    let missing = Program { removal: Removal::NoUninstaller, ..pc.gone.clone() };
    assert!(matches!(cabinet.put(5, &pc.gone.id, &pc.mark(true), &[missing]), Err(Error::StillThere)));
}

#[test]
fn forgetting_one_backup_leaves_the_others() {
    let pc = Pc::new();
    let cabinet = pc.cabinet();
    cabinet.remember(5, &pc.gone).unwrap();
    cabinet.remember(7, &pc.gone).unwrap();
    cabinet.put(5, &pc.gone.id, &pc.mark(true), &[]).unwrap();
    std::fs::create_dir(pc.world.base.join(r"kept\someone")).unwrap();
    assert_eq!(cabinet.backups(), [5, 7]);
    assert!(cabinet.forget(6).is_err() && cabinet.forget(0).is_err());
    cabinet.forget(5).unwrap();
    assert_eq!(cabinet.backups(), [7]);
    assert_eq!(files(pc.world.base.join("kept")), 2);
}
