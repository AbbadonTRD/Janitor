//! A child of the test loads a file of a program, as games do with the one of OBS.

use janitor_core::model::{Group, Kind, Program, Removal};
use janitor_helper::free::free;
use janitor_removal::holders::{folders, holders};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::System::LibraryLoader::LoadLibraryW;

const HOLD: &str = "JANITOR_TEST_HOLD_FREE";

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Only does something as a child of the other tests.
#[test]
fn child_that_holds() {
    let Some(file) = std::env::var_os(HOLD) else { return };
    // SAFETY: a copy of a file of Windows.
    unsafe { LoadLibraryW(&HSTRING::from(file.as_os_str())) }.unwrap();
    std::thread::sleep(Duration::from_secs(60));
}

fn start(program: &Path, held: &Path) -> Running {
    let mut command = Command::new(program);
    command.args(["--exact", "child_that_holds"]).env(HOLD, held);
    Running(command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap())
}

fn program(id: &str, folder: &Path) -> Program {
    Program {
        id: id.parse().unwrap(),
        name: "P".into(),
        version: None,
        publisher: None,
        size_kb: None,
        size_measured: false,
        installed: None,
        location: Some(folder.to_string_lossy().into_owned()),
        command: None,
        quiet_command: None,
        icon_source: None,
        kind: Kind::Other,
        group: Group::Apps,
        removal: Removal::OwnWindow,
    }
}

/// `App`, the folder for all accounts and one for what was moved, without links and short names in their paths.
fn place() -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap().to_str().unwrap().trim_start_matches(r"\\?\").to_string();
    for folder in ["App", r"Shared\App-hook", "Away"] {
        std::fs::create_dir_all(Path::new(&base).join(folder)).unwrap();
    }
    (temp, base.into())
}

fn held_by(program: &Program, shared: &str, count: usize) {
    let start = Instant::now();
    while holders(&folders(program.location.as_deref(), None, shared), &[]).len() != count {
        assert!(start.elapsed() < Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_file_that_another_program_has_loaded_can_be_replaced_afterwards() {
    let (_temp, base) = place();
    let (app, shared) = (program("hkcu:App", &base.join("App")), base.join("Shared"));
    let shared = shared.to_str().unwrap();
    let files = [base.join(r"App\cam.dll"), base.join(r"Shared\App-hook\hook.dll")];
    for file in &files {
        std::fs::copy(r"C:\Windows\System32\version.dll", file).unwrap();
    }
    assert!(!free(&app, &[], shared, &base.join("Away")), "nobody has them loaded");

    let me = std::env::current_exe().unwrap();
    let mut children: Vec<_> = files.iter().map(|f| start(&me, f)).collect();
    held_by(&app, shared, 1);
    std::thread::sleep(Duration::from_millis(500));
    files.iter().for_each(|f| assert!(std::fs::write(f, "new").is_err()));
    assert!(free(&app, std::slice::from_ref(&app), shared, &base.join("Away")));
    for file in &files {
        assert!(std::fs::read(file).unwrap() == std::fs::read(r"C:\Windows\System32\version.dll").unwrap());
        std::fs::write(file, "new").unwrap();
    }
    assert!(children.iter_mut().all(|c| c.0.try_wait().unwrap().is_none()), "whoever had them goes on");
}

/// Half of it would be old and half new. Only the person can close it.
#[test]
fn nothing_is_moved_away_under_a_program_that_runs_itself() {
    let (_temp, base) = place();
    let app = program("hkcu:App", &base.join("App"));
    let (own, file) = (base.join(r"App\app.exe"), base.join(r"App\cam.dll"));
    std::fs::copy(std::env::current_exe().unwrap(), &own).unwrap();
    std::fs::copy(r"C:\Windows\System32\version.dll", &file).unwrap();
    let _children = [start(&own, &file), start(&std::env::current_exe().unwrap(), &file)];
    held_by(&app, "", 2);
    assert!(!free(&app, &[], "", &base.join("Away")));
    assert!(std::fs::read_dir(base.join("Away")).unwrap().next().is_none());
}

/// A game in the folder of its launcher does not belong to it.
#[test]
fn files_of_another_program_in_the_same_folder_stay() {
    let (_temp, base) = place();
    let (app, game) = (program("hkcu:App", &base.join("App")), program("hkcu:Game", &base.join(r"App\Game")));
    std::fs::create_dir(base.join(r"App\Game")).unwrap();
    let file = base.join(r"App\Game\hook.dll");
    std::fs::copy(r"C:\Windows\System32\version.dll", &file).unwrap();
    let _child = start(&std::env::current_exe().unwrap(), &file);
    held_by(&game, "", 1);
    assert!(!free(&app, &[app.clone(), game.clone()], "", &base.join("Away")));
    assert!(free(&game, &[app, game.clone()], "", &base.join("Away")));
}
