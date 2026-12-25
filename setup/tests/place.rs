//! Everything in a temp folder and below `HKCU\Software\JanitorTest`.

use janitor_helper::{APP, KEPT};
use janitor_setup::place::{Failure, File, Place, FILES, REMOVER};
use std::path::Path;
use tempfile::TempDir;
use windows_registry::CURRENT_USER;

struct Pc {
    dir: TempDir,
    root: String,
}

fn fine(_: &Path) -> Result<(), String> {
    Ok(())
}

fn no_helper(path: &Path) -> Result<(), String> {
    if path.ends_with("janitor-helper.exe") { Err("changeable".into()) } else { Ok(()) }
}

fn nothing_is_safe(_: &Path) -> Result<(), String> {
    Err("changeable".into())
}

impl Pc {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for name in ["menu", "desktop", "waiting"] {
            std::fs::create_dir(dir.path().join(name)).unwrap();
        }
        let root = format!(r"Software\JanitorTest\{}", dir.path().file_name().unwrap().to_string_lossy());
        Self { dir, root }
    }

    fn place(&self, safe: fn(&Path) -> Result<(), String>) -> Place<'static> {
        let at = |name: &str| self.dir.path().join(name);
        Place {
            folder: at("Janitor"),
            start_menu: at("menu"),
            desktop: at("desktop"),
            waiting: at("waiting"),
            hive: CURRENT_USER,
            entry: format!(r"{}\Janitor", self.root),
            safe,
        }
    }

    fn text(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.path().join("Janitor").join(name)).ok()
    }

    fn names(&self, folder: &str) -> Vec<String> {
        let read = std::fs::read_dir(self.dir.path().join(folder)).into_iter().flatten().flatten();
        let mut names: Vec<_> = read.map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    fn entry(&self, name: &str) -> Option<String> {
        CURRENT_USER.open(format!(r"{}\Janitor", self.root)).ok()?.get_string(name).ok()
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.root);
    }
}

fn files(text: &str) -> Vec<File> {
    FILES.into_iter().map(|name| File { name, content: text.as_bytes().to_vec() }).collect()
}

fn sorted() -> Vec<String> {
    let mut all = FILES.map(String::from).to_vec();
    all.sort();
    all
}

#[test]
fn installs_everything_and_says_so_in_windows() {
    let pc = Pc::new();
    let mut seen = Vec::new();
    pc.place(fine).install(&files("one"), false, "0.1.0", &mut |done| seen.push(done)).unwrap();
    assert_eq!(pc.names("Janitor"), sorted());
    assert_eq!(pc.names("menu"), ["Janitor.lnk"]);
    assert!(pc.names("desktop").is_empty());
    assert_eq!(pc.entry("DisplayVersion").as_deref(), Some("0.1.0"));
    let command = pc.entry("UninstallString").unwrap();
    assert!(command.starts_with('"') && command.ends_with(&format!("{REMOVER}\"")), "{command}");
    assert!(seen.is_sorted() && seen.last() == Some(&1.0));
}

#[test]
fn puts_it_on_the_desktop_only_if_wanted() {
    let pc = Pc::new();
    pc.place(fine).install(&files("one"), true, "0.1.0", &mut |_| {}).unwrap();
    assert_eq!(pc.names("desktop"), ["Janitor.lnk"]);
}

#[test]
fn an_update_replaces_the_files_and_leaves_nothing_behind() {
    let pc = Pc::new();
    pc.place(fine).install(&files("one"), false, "0.1.0", &mut |_| {}).unwrap();
    pc.place(fine).install(&files("two"), false, "0.2.0", &mut |_| {}).unwrap();
    assert!(FILES.iter().all(|f| pc.text(f).as_deref() == Some("two")));
    assert_eq!(pc.names("Janitor"), sorted());
    assert_eq!(pc.entry("DisplayVersion").as_deref(), Some("0.2.0"));
}

#[test]
fn a_failed_update_leaves_the_old_one() {
    let pc = Pc::new();
    pc.place(fine).install(&files("one"), false, "0.1.0", &mut |_| {}).unwrap();
    // The last file cannot be moved, like a program that still runs.
    use std::os::windows::fs::OpenOptionsExt;
    let last = pc.dir.path().join("Janitor").join(REMOVER);
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&last).unwrap();
    let result = pc.place(fine).install(&files("two"), true, "0.2.0", &mut |_| {});
    drop(held);
    assert_eq!(result, Err(Failure::Open));
    assert!(FILES.iter().all(|f| pc.text(f).as_deref() == Some("one")));
    assert_eq!(pc.names("Janitor"), sorted());
    assert_eq!(pc.entry("DisplayVersion").as_deref(), Some("0.1.0"));
    assert!(pc.names("desktop").is_empty());
}

#[test]
fn a_failed_installation_leaves_nothing() {
    let pc = Pc::new();
    let result = pc.place(no_helper).install(&files("one"), true, "0.1.0", &mut |_| {});
    assert_eq!(result, Err(Failure::Place("changeable".into())));
    assert!(!pc.dir.path().join("Janitor").exists());
    assert!(pc.names("menu").is_empty() && pc.names("desktop").is_empty());
    assert_eq!(pc.entry("DisplayName"), None);
}

#[test]
fn never_uses_a_folder_that_anybody_can_change() {
    let pc = Pc::new();
    std::fs::create_dir(pc.dir.path().join("Janitor")).unwrap();
    let result = pc.place(nothing_is_safe).install(&files("one"), false, "0.1.0", &mut |_| {});
    assert_eq!(result, Err(Failure::Place("changeable".into())));
    assert!(pc.names("Janitor").is_empty());
}

#[test]
fn removes_only_what_it_brought() {
    let pc = Pc::new();
    pc.place(fine).install(&files("one"), true, "0.1.0", &mut |_| {}).unwrap();
    pc.place(fine).remove(false, &mut |_| {}).unwrap();
    assert!(!pc.dir.path().join("Janitor").exists());
    assert!(pc.names("menu").is_empty() && pc.names("desktop").is_empty());
    assert_eq!(pc.entry("DisplayName"), None);

    pc.place(fine).install(&files("one"), false, "0.1.0", &mut |_| {}).unwrap();
    std::fs::write(pc.dir.path().join(r"Janitor\notes.txt"), "mine").unwrap();
    pc.place(fine).remove(false, &mut |_| {}).unwrap();
    assert_eq!(pc.names("Janitor"), ["notes.txt"]);
}

/// What the helper cleared away of the whole PC is part of the backups, and the person decides about those.
#[test]
fn what_was_cleared_away_stays_unless_everything_goes() {
    let pc = Pc::new();
    let kept = pc.dir.path().join("Janitor").join(KEPT);
    let elsewhere = pc.dir.path().join("elsewhere");
    let install = || {
        pc.place(fine).install(&files("one"), false, "0.1.0", &mut |_| {}).unwrap();
        std::fs::create_dir_all(kept.join("7")).unwrap();
        std::fs::write(kept.join("7").join("part"), "x").unwrap();
    };
    install();
    pc.place(fine).remove(false, &mut |_| {}).unwrap();
    assert!(kept.join("7").join("part").exists());
    assert!(!pc.dir.path().join("Janitor").join(APP).exists());

    install();
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("mine"), "x").unwrap();
    let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).args([kept.join("way"), elsewhere.clone()]).output();
    assert!(made.unwrap().status.success());
    pc.place(fine).remove(true, &mut |_| {}).unwrap();
    assert!(!pc.dir.path().join("Janitor").exists());
    assert!(elsewhere.join("mine").exists());

    // Nothing in it is nothing to keep.
    pc.place(fine).install(&files("one"), false, "0.1.0", &mut |_| {}).unwrap();
    std::fs::create_dir_all(&kept).unwrap();
    pc.place(fine).remove(false, &mut |_| {}).unwrap();
    assert!(!pc.dir.path().join("Janitor").exists());
}

#[test]
fn does_not_begin_to_remove_while_janitor_runs() {
    let pc = Pc::new();
    pc.place(fine).install(&files("one"), false, "0.1.0", &mut |_| {}).unwrap();
    use std::os::windows::fs::OpenOptionsExt;
    let app = pc.dir.path().join(r"Janitor\janitor.exe");
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(app).unwrap();
    assert_eq!(pc.place(fine).remove(false, &mut |_| {}), Err(Failure::Open));
    drop(held);
    assert_eq!(pc.names("Janitor"), sorted());
    assert_eq!(pc.names("menu"), ["Janitor.lnk"]);
    assert!(pc.entry("DisplayName").is_some());
}

#[test]
fn removes_itself_while_it_runs() {
    let pc = Pc::new();
    let mut all = files("one");
    let remover = all.iter_mut().find(|f| f.name == REMOVER).unwrap();
    remover.content = std::fs::read(r"C:\Windows\System32\PING.EXE").unwrap();
    pc.place(fine).install(&all, false, "0.1.0", &mut |_| {}).unwrap();
    let mut running = std::process::Command::new(pc.dir.path().join("Janitor").join(REMOVER))
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let result = pc.place(fine).remove(false, &mut |_| {});
    let left = (pc.dir.path().join("Janitor").exists(), pc.names("waiting").len());
    running.kill().unwrap();
    running.wait().unwrap();
    assert_eq!((result, left), (Ok(()), (false, 1)));
}

#[test]
fn what_is_gone_already_does_not_stand_in_the_way() {
    let pc = Pc::new();
    pc.place(fine).install(&files("one"), false, "0.1.0", &mut |_| {}).unwrap();
    std::fs::remove_dir_all(pc.dir.path().join("Janitor")).unwrap();
    pc.place(fine).remove(false, &mut |_| {}).unwrap();
    assert_eq!(pc.entry("DisplayName"), None);
}
