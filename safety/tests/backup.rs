mod common;
use common::*;
use janitor_core::model::{Program, ProgramId, Removal};
use janitor_safety::backup::{Backups, Error, Report};
use janitor_safety::leftovers::Group;
use janitor_safety::tree;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

const AT: &str = "2026-12-23T10:00:00";

fn create(backups: &Backups, id: i64, programs: &[Program]) -> Report {
    backups.create(id, AT, programs, &mut |_, _, _| {}).unwrap()
}

fn all_saved(backups: &Backups, id: i64, programs: &[Program]) {
    let report = create(backups, id, programs);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.saved.len(), programs.len());
}

/// Probe with a folder in each place and two keys.
fn probe(world: &World) -> Program {
    world.write(r"Roaming\Probe\settings.json", "old");
    world.write(r"Roaming\Probe\Sub\Empty\..\deep.txt", "deep");
    world.write(r"Local\Vendor\Probe\state.db", "state");
    let key = world.key.create(r"Software\Probe\Window");
    key.set_u32("width", 800).unwrap();
    Program { publisher: Some("Vendor Inc.".into()), ..world.install("hkcu:Probe", "Probe") }
}

#[test]
fn settings_go_there_and_back() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    assert_eq!(backups.settings_kb(&probe), Some(1));
    let mut steps = Vec::new();
    let report = backups.create(1, AT, std::slice::from_ref(&probe), &mut |id, _, _| steps.push(id.clone())).unwrap();
    assert_eq!((report.saved, report.failed.len(), report.size_kb), (vec![probe.id.clone()], 0, 1));
    steps.dedup();
    assert_eq!(steps, std::slice::from_ref(&probe.id));
    let saved = backups.list();
    assert_eq!((saved[0].id, saved[0].at.as_str(), saved[0].size_kb), (1, AT, 1));
    assert_eq!(saved[0].programs[0].program, probe);
    assert!(saved[0].programs[0].has_settings && !saved[0].programs[0].restored);
    assert!(!world.exists(r"backups\1.partial"));

    // As after an uninstall that took everything.
    std::fs::remove_dir_all(world.base.join(r"Roaming\Probe")).unwrap();
    std::fs::remove_dir_all(world.base.join(r"Local\Vendor")).unwrap();
    world.key.create("Software").remove_tree("Probe").unwrap();
    backups.restore_settings(1, &probe.id).unwrap();
    assert_eq!(world.read(r"Roaming\Probe\settings.json"), "old");
    assert_eq!(world.read(r"Roaming\Probe\Sub\deep.txt"), "deep");
    assert_eq!(world.read(r"Local\Vendor\Probe\state.db"), "state");
    assert_eq!(world.key.create(r"Software\Probe\Window").get_u32("width").unwrap(), 800);
    assert!(backups.list()[0].programs[0].restored);
    only_these(&world, "Roaming", &["Probe"]);
    only_these(&world, r"Local\Vendor", &["Probe"]);
}

fn only_these(world: &World, folder: &str, expected: &[&str]) {
    let names = std::fs::read_dir(world.base.join(folder)).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<String> = names.collect();
    names.sort();
    assert_eq!(names, expected);
}

#[test]
fn what_lies_there_moves_into_the_backup() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    world.write(r"Roaming\Probe\settings.json", "new");
    world.write(r"Roaming\Probe\only new.txt", "mine");
    let key = world.key.create(r"Software\Probe\Window");
    key.set_u32("width", 1).unwrap();
    key.set_string("only new", "mine").unwrap();
    let before = tree::read(&world.key.branch(r"Software\Probe")).unwrap();

    backups.restore_settings(1, &probe.id).unwrap();
    assert_eq!(world.read(r"Roaming\Probe\settings.json"), "old");
    assert!(!world.exists(r"Roaming\Probe\only new.txt"));
    assert!(key_names(&world) == ["Probe"]);

    let slots: Vec<_> = std::fs::read_dir(world.folder().join(r"1\replaced")).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(slots.len(), 3);
    let folder = slots.iter().find(|s| s.join(r"data\only new.txt").exists()).unwrap();
    assert_eq!(std::fs::read_to_string(folder.join(r"data\settings.json")).unwrap(), "new");
    let notes: Vec<serde_json::Value> =
        slots.iter().map(|s| serde_json::from_slice(&std::fs::read(s.join("place.json")).unwrap()).unwrap()).collect();
    let tree = notes.iter().find(|n| !n["tree"].is_null()).unwrap();
    assert_eq!(serde_json::from_value::<tree::Tree>(tree["tree"].clone()).unwrap(), before);

    // Once more: the backup still has everything.
    backups.restore_settings(1, &probe.id).unwrap();
    assert_eq!(world.read(r"Roaming\Probe\settings.json"), "old");
}

fn key_names(world: &World) -> Vec<String> {
    tree::children(&world.key.branch("Software")).unwrap()
}

#[test]
fn a_running_program_stops_the_way_back_without_a_trace() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    world.write(r"Local\Vendor\Probe\state.db", "new state");
    // The last folder is in use, so the first one has already been changed.
    let open = world.write(r"Roaming\Probe\settings.json", "new");
    let open = OpenOptions::new().read(true).share_mode(1).open(open).unwrap();
    assert!(matches!(backups.restore_settings(1, &probe.id), Err(Error::Locked(_))));
    drop(open);
    assert_eq!(world.read(r"Roaming\Probe\settings.json"), "new");
    assert_eq!(world.read(r"Local\Vendor\Probe\state.db"), "new state");
    only_these(&world, "Roaming", &["Probe"]);
    only_these(&world, r"Local\Vendor", &["Probe"]);
    assert_eq!(key_names(&world), ["Probe"]);
    assert!(!backups.list()[0].programs[0].restored);
    backups.restore_settings(1, &probe.id).unwrap();
}

/// Windows renames a folder although a program in it runs, so nobody else would stop this.
#[test]
fn a_program_that_runs_from_its_settings_keeps_them() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    world.write(r"Roaming\Probe\settings.json", "new");
    let running = Running::new(&world.base.join(r"Roaming\Probe\probe.exe"));
    assert!(matches!(backups.restore_settings(1, &probe.id), Err(Error::Locked(name)) if name == "probe.exe"));
    drop(running);
    assert_eq!(world.read(r"Roaming\Probe\settings.json"), "new");
    only_these(&world, "Roaming", &["Probe"]);
    backups.restore_settings(1, &probe.id).unwrap();
    assert_eq!(world.read(r"Roaming\Probe\settings.json"), "old");
}

#[test]
fn a_damaged_backup_changes_nothing() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    world.write(r"Roaming\Probe\settings.json", "new");
    let copy = walk(&world.folder().join(r"1\data")).into_iter().find(|p| p.ends_with("settings.json")).unwrap();
    std::fs::write(copy, "bad").unwrap();
    assert!(matches!(backups.restore_settings(1, &probe.id), Err(Error::Damaged(_))));
    assert_eq!(world.read(r"Roaming\Probe\settings.json"), "new");
    only_these(&world, "Roaming", &["Probe"]);
    assert_eq!(key_names(&world), ["Probe"]);
}

fn walk(folder: &Path) -> Vec<std::path::PathBuf> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap().map(Result::unwrap) {
        match entry.file_type().unwrap().is_dir() {
            true => all.extend(walk(&entry.path())),
            false => all.push(entry.path()),
        }
    }
    all
}

#[test]
fn a_folder_with_another_program_is_not_replaced() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    world.install("hkcu:Other", "Other");
    let inside = world.write(r"Roaming\Probe\Other\other.exe", "x");
    let key = world.key.create(r"hkcu\Other");
    key.set_string("InstallLocation", inside.parent().unwrap().to_str().unwrap()).unwrap();
    assert!(matches!(backups.restore_settings(1, &probe.id), Err(Error::Refused(_))));
    assert_eq!(world.read(r"Roaming\Probe\Other\other.exe"), "x");
}

#[test]
fn a_target_that_became_a_link_is_refused() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    world.write(r"Victim\photo.jpg", "x");
    std::fs::remove_dir_all(world.base.join(r"Roaming\Probe")).unwrap();
    junction(&world.base.join(r"Roaming\Probe"), &world.base.join("Victim"));
    assert!(matches!(backups.restore_settings(1, &probe.id), Err(Error::Refused(_))));
    assert_eq!(world.read(r"Victim\photo.jpg"), "x");
    only_these(&world, "Victim", &["photo.jpg"]);
}

#[test]
fn caches_and_links_stay_out() {
    let world = World::new();
    let probe = probe(&world);
    for name in ["Cache", "Code Cache", "GPUCache", "DawnCache", "ShaderCache", "Crashpad", "logs"] {
        world.write(&format!(r"Roaming\Probe\Default\{name}\big"), &"x".repeat(5000));
    }
    world.write(r"Roaming\Probe\Default\Cache.txt", "keep");
    world.write(r"Victim\photo.jpg", &"x".repeat(5000));
    junction(&world.base.join(r"Roaming\Probe\link"), &world.base.join("Victim"));
    let backups = world.backups();
    assert_eq!(backups.settings_kb(&probe), Some(1));
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    let files = walk(&world.folder().join(r"1\data"));
    assert!(!files.iter().any(|f| f.ends_with("big") || f.ends_with("photo.jpg")));
    assert!(files.iter().any(|f| f.ends_with("Cache.txt")));
    let link = world.base.join(r"Roaming\Probe\link").display().to_string();
    assert_eq!(backups.list()[0].programs[0].skipped, [link]);

    // The link is moved away with its folder, the target stays.
    backups.restore_settings(1, &probe.id).unwrap();
    assert!(!world.exists(r"Roaming\Probe\link"));
    backups.delete(1).unwrap();
    assert!(!world.exists(r"backups\1"));
    assert_eq!(world.read(r"Victim\photo.jpg").len(), 5000);
}

#[test]
fn a_settings_folder_that_is_a_link_is_named_and_not_followed() {
    let world = World::new();
    world.write(r"Victim\photo.jpg", "x");
    junction(&world.base.join(r"Roaming\Probe"), &world.base.join("Victim"));
    let probe = world.install("hkcu:Probe", "Probe");
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    let saved = &backups.list()[0].programs[0];
    assert!(!saved.has_settings);
    assert_eq!(saved.skipped, [world.base.join(r"Roaming\Probe").display().to_string()]);
    assert!(walk(&world.folder().join(r"1\data")).is_empty());
}

/// Settings behind a linked vendor folder must not count as «no settings».
#[test]
fn a_link_above_the_settings_fails_the_program() {
    let world = World::new();
    world.write(r"Elsewhere\Probe\a.txt", "x");
    junction(&world.base.join(r"Local\Vendor"), &world.base.join("Elsewhere"));
    let probe = Program { publisher: Some("Vendor".into()), ..world.install("hkcu:Probe", "Probe") };
    let report = create(&world.backups(), 1, &[probe]);
    assert_eq!(report.failed[0].1, "unreadable");
}

#[test]
fn a_locked_file_fails_only_its_program() {
    let world = World::new();
    let probe = probe(&world);
    let other = world.install("hkcu:Second App", "Second App");
    let path = world.write(r"Local\Second App\open.db", "x");
    let open = OpenOptions::new().write(true).share_mode(0).open(&path).unwrap();
    let report = create(&world.backups(), 1, &[other.clone(), probe.clone()]);
    assert_eq!(report.saved, std::slice::from_ref(&probe.id));
    assert_eq!(report.failed, [(other.id.clone(), "locked:open.db".to_string())]);
    assert_eq!(world.backups().list()[0].programs.len(), 1);
    world.backups().restore_settings(1, &probe.id).unwrap();
    assert!(matches!(world.backups().clear_entry(1, &other.id), Err(Error::NoProgram)));
    drop(open);
    all_saved(&world.backups(), 2, &[other]);
}

/// Services and programs in the tray keep their logs open all the time.
#[test]
fn what_is_open_is_saved_as_it_is_right_now() {
    let world = World::new();
    let probe = probe(&world);
    let log = world.write(r"Local\Probe\app.log", "one");
    let mut open = OpenOptions::new().append(true).open(&log).unwrap();
    let lock = world.write(r"Local\Probe\lockfile", "");
    let locked = OpenOptions::new().write(true).share_mode(0).open(&lock).unwrap();
    // It goes on writing while it is copied.
    let report = world.backups().create(1, "2026-12-22T10:00:00", std::slice::from_ref(&probe), &mut |_, _, _| open.write_all(b"+").unwrap()).unwrap();
    assert_eq!(report.failed, []);
    drop((open, locked));
    std::fs::write(&log, "new").unwrap();
    world.backups().restore_settings(1, &probe.id).unwrap();
    assert!(std::fs::read_to_string(&log).unwrap().starts_with("one+"));
    assert_eq!(std::fs::read(&lock).unwrap(), b"");
}

#[test]
fn without_space_nothing_is_kept() {
    let world = World::new();
    let probe = probe(&world);
    assert!(world.backups().free_kb() > 0);
    let backups = world.backups().keep_free_kb(u64::MAX);
    let report = create(&backups, 1, std::slice::from_ref(&probe));
    assert!(report.saved.is_empty());
    assert_eq!(report.failed, [(probe.id.clone(), "space".to_string())]);
    only_these(&world, "backups", &[]);
    assert!(backups.list().is_empty());

    all_saved(&world.backups(), 1, std::slice::from_ref(&probe));
    assert!(matches!(backups.restore_settings(1, &probe.id), Err(Error::Space)));
}

#[test]
fn long_paths_and_read_only_files() {
    let world = World::new();
    let probe = world.install("hkcu:Probe", "Probe");
    let deep = format!(r"Roaming\Probe\{}", [r"a folder with a rather long name, forty"; 8].join(r"\"));
    let file = world.write(&format!(r"{deep}\file.txt"), "deep");
    assert!(file.as_os_str().len() > 330);
    let locked = world.write(r"Roaming\Probe\read only.txt", "x");
    read_only(&locked, true);
    let changed = std::fs::metadata(&locked).unwrap().modified().unwrap();
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    backups.restore_settings(1, &probe.id).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "deep");
    let now = std::fs::metadata(&locked).unwrap();
    assert!(now.permissions().readonly());
    assert_eq!(now.modified().unwrap(), changed);
    // The replaced original is read-only too.
    backups.delete(1).unwrap();
    assert!(!world.exists(r"backups\1"));
    read_only(&locked, false);
}

#[test]
fn every_kind_of_value_comes_back() {
    let world = World::new();
    let probe = world.install("hkcu:Probe", "Probe");
    let value = |name: &str, kind, data: &[u8]| tree::Value { name: name.into(), kind, data: data.into() };
    let values = vec![value("", 1, b"a\0b"), value("none", 0, b""), value("odd", 7, b"x\0\0"), value("own", 77, b"\x01")];
    let tree = tree::Tree { nodes: vec![tree::Node { path: String::new(), values }] };
    tree::write(&world.key.branch(r"Software\Probe"), &tree).unwrap();
    tree::write(&world.key.branch(r"hkcu\Odd"), &tree).unwrap();
    let odd = program("hkcu:Odd");
    let backups = world.backups();
    all_saved(&backups, 1, &[probe.clone(), odd.clone()]);
    world.key.create("Software").remove_tree("Probe").unwrap();
    backups.restore_settings(1, &probe.id).unwrap();
    assert_eq!(tree::read(&world.key.branch(r"Software\Probe")).unwrap(), tree);
    backups.clear_entry(1, &odd.id).unwrap();
    assert!(!world.key.exists(r"hkcu\Odd"));
}

#[test]
fn only_a_saved_and_unchanged_entry_is_cleared() {
    let world = World::new();
    let probe = probe(&world);
    let near = world.install("hkcu:Probe 2", "Probe 2");
    let machine = world.install("hklm64:Machine", "Machine");
    let backups = world.backups();
    all_saved(&backups, 1, &[probe.clone(), machine.clone()]);
    let ask = |id: &str| backups.clear_entry(1, &id.parse::<ProgramId>().unwrap());
    assert!(matches!(ask("hklm64:Machine"), Err(Error::NeedsHelper)));
    assert!(matches!(ask("hklm32:Machine"), Err(Error::NeedsHelper)));
    assert!(matches!(ask("hkcu:Probe 2"), Err(Error::NoProgram)));
    for id in ["hkcu:", r"hkcu:Probe\Sub", r"hkcu:\", "hkcu:..", "store:Probe"] {
        assert!(ask(id).is_err(), "{id}");
    }
    assert!(matches!(backups.clear_entry(2, &probe.id), Err(Error::NoBackup(2))));

    let key = world.key.create(r"hkcu\Probe");
    key.set_string("DisplayVersion", "2").unwrap();
    assert!(matches!(ask("hkcu:Probe"), Err(Error::Changed)));
    key.remove_value("DisplayVersion").unwrap();
    ask("hkcu:Probe").unwrap();
    assert!(!world.key.exists(r"hkcu\Probe"));
    ask("hkcu:Probe").unwrap();
    assert!(world.key.exists(&format!(r"hkcu\{}", near.id.name)));
    assert!(world.key.exists(r"hklm64\Machine"));
}

#[test]
fn a_program_without_settings_is_saved_with_its_entry() {
    let world = World::new();
    let probe = world.install("hkcu:Probe", "Probe");
    let backups = world.backups();
    assert_eq!(backups.settings_kb(&probe), None);
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    assert!(!backups.list()[0].programs[0].has_settings);
    assert!(matches!(backups.restore_settings(1, &probe.id), Err(Error::NoSettings)));
    let report = create(&backups, 2, &[program("hkcu:gone"), program("hkcu:"), program(r"hkcu:a\b")]);
    assert_eq!(report.failed.len(), 3);
    assert!(report.failed.iter().all(|(_, code)| code == "unreadable"));
}

#[test]
fn store_apps() {
    let world = World::new();
    world.write(r"Local\Packages\Vendor.App_abc\LocalState\a.txt", "old");
    let app = Program { name: "App One".into(), ..program("store:Vendor.App_abc") };
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&app));
    world.write(r"Local\Packages\Vendor.App_abc\LocalState\a.txt", "new");
    backups.restore_settings(1, &app.id).unwrap();
    assert_eq!(world.read(r"Local\Packages\Vendor.App_abc\LocalState\a.txt"), "old");
    std::fs::remove_dir_all(world.base.join(r"Local\Packages\Vendor.App_abc")).unwrap();
    assert!(matches!(backups.restore_settings(1, &app.id), Err(Error::NotInstalled)));
}

/// Without this the folder of a Store app would lose the rights of the app itself.
#[test]
fn a_store_folder_keeps_its_access_rights() {
    let world = World::new();
    world.write(r"Local\Packages\Vendor.App_abc\LocalState\a.txt", "old");
    let folder = world.base.join(r"Local\Packages\Vendor.App_abc");
    let rights = |args: &[&str]| {
        let done = std::process::Command::new("icacls").arg(&folder).args(args).output().unwrap();
        assert!(done.status.success());
        String::from_utf8_lossy(&done.stdout).into_owned()
    };
    // Everyone, may read.
    rights(&["/grant", "*S-1-1-0:(OI)(CI)R"]);
    let before = rights(&[]);
    let app = program("store:Vendor.App_abc");
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&app));
    backups.restore_settings(1, &app.id).unwrap();
    assert_eq!(rights(&[]), before);
}

#[test]
fn a_backup_never_contains_itself() {
    let world = World::new();
    world.write(r"Local\Probe\a.txt", "x");
    let probe = world.install("hkcu:Probe", "Probe");
    let folder = world.base.join(r"Local\Probe\backups");
    let backups = Backups::new(folder, world.places(), world.roots());
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    assert!(!backups.list()[0].programs[0].has_settings);
    assert_eq!(backups.settings_kb(&probe), Some(0));
}

#[test]
fn an_unfinished_or_existing_backup_is_left_alone() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    let ask = |id, at: &str| backups.create(id, at, std::slice::from_ref(&probe), &mut |_, _, _| {});
    world.write(r"backups\3.partial\manifest.json", "{}");
    assert!(matches!(ask(3, AT), Err(Error::Exists)));
    assert_eq!(world.read(r"backups\3.partial\manifest.json"), "{}");
    ask(4, AT).unwrap();
    assert!(matches!(ask(4, AT), Err(Error::Exists)));
    for (id, at) in [(0, AT), (-1, AT), (5, "yesterday"), (5, "2026-02-30T10:00:00"), (5, "2026-12-23"), (5, "")] {
        assert!(matches!(ask(id, at), Err(Error::Invalid(_))), "{id} {at}");
    }
    assert_eq!(backups.list().iter().map(|s| s.id).collect::<Vec<_>>(), [4]);
}

#[test]
fn newest_first_and_damaged_ones_skipped() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    assert!(backups.list().is_empty());
    for (id, at) in [(1, "2026-12-01T10:00:00"), (2, "2026-12-03T10:00:00"), (3, "2026-12-02T10:00:00"), (4, AT), (5, AT)] {
        backups.create(id, at, std::slice::from_ref(&probe), &mut |_, _, _| {}).unwrap();
    }
    std::fs::write(world.folder().join(r"4\manifest.json"), "{").unwrap();
    std::fs::remove_dir_all(world.folder().join(r"5\data\0")).unwrap();
    assert_eq!(backups.list().iter().map(|s| s.id).collect::<Vec<_>>(), [2, 3, 1]);
}

#[test]
fn delete_takes_only_real_backups() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    all_saved(&backups, 2, std::slice::from_ref(&probe));
    let manifest = world.read(r"backups\1\manifest.json");
    world.write(r"backups\7\photo.jpg", "x");
    world.write(r"backups\8\manifest.json", &manifest);
    world.write(r"backups\8\photo.jpg", "x");
    world.write(r"backups\photos\manifest.json", &manifest);
    world.write(r"backups\01\manifest.json", &manifest);
    world.write(r"Victim\manifest.json", &manifest.replace("\"id\":1", "\"id\":9"));
    junction(&world.folder().join("9"), &world.base.join("Victim"));
    for id in [0, -1, 7, 8, 9, 10] {
        assert!(backups.delete(id).is_err(), "{id}");
    }
    assert!(backups.expire("2030-01-01", 1).iter().all(|id| [1, 2].contains(id)));
    assert!(!world.exists(r"backups\1") && !world.exists(r"backups\2"));
    for kept in [r"backups\7\photo.jpg", r"backups\8\photo.jpg", r"backups\photos\manifest.json", r"backups\01\manifest.json", r"Victim\manifest.json"] {
        assert!(world.exists(kept), "{kept}");
    }
}

#[test]
fn delete_spares_files_of_others_and_links() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    world.write(r"backups\1\my notes.txt", "x");
    backups.delete(1).unwrap();
    only_these(&world, r"backups\1", &["my notes.txt"]);

    all_saved(&backups, 2, std::slice::from_ref(&probe));
    world.write(r"Victim\photo.jpg", "x");
    std::fs::rename(world.folder().join(r"2\data"), world.base.join("away")).unwrap();
    junction(&world.folder().join(r"2\data"), &world.base.join("Victim"));
    assert!(backups.delete(2).is_err());
    std::fs::remove_dir(world.folder().join(r"2\data")).unwrap();
    std::fs::rename(world.base.join("away"), world.folder().join(r"2\data")).unwrap();
    junction(&world.folder().join(r"2\data\0\link"), &world.base.join("Victim"));
    backups.delete(2).unwrap();
    assert_eq!(world.read(r"Victim\photo.jpg"), "x");
}

#[test]
fn a_manifest_that_leads_outside_is_refused() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    let path = world.folder().join(r"1\manifest.json");
    let good = std::fs::read_to_string(&path).unwrap();
    for (from, to) in [
        (r#""path":"Probe""#, r#""path":"..\\Documents""#),
        (r#""path":"Probe""#, r#""path":"""#),
        (r#""path":"Probe""#, r#""path":"C:\\Victim""#),
        (r#""path":"settings.json""#, r#""path":"..\\..\\x.exe""#),
        (r#""version":1"#, r#""version":2"#),
    ] {
        let bad = good.replacen(from, to, 1);
        assert_ne!(bad, good);
        std::fs::write(&path, bad).unwrap();
        assert!(matches!(backups.restore_settings(1, &probe.id), Err(Error::Damaged(_))), "{to}");
        assert!(backups.delete(1).is_err());
        assert!(backups.list().is_empty());
    }
}

#[test]
fn expire_counts_days_and_keeps_when_in_doubt() {
    let world = World::new();
    let probe = probe(&world);
    let backups = world.backups();
    let make = |id, at: &str| backups.create(id, at, std::slice::from_ref(&probe), &mut |_, _, _| {}).unwrap();
    make(1, "2020-01-01T23:59:59");
    make(2, "2020-02-01T00:00:00");
    make(3, "2020-01-01T00:00:00");
    // Whatever was replaced lies only in the backup, so its time starts anew.
    backups.restore_settings(3, &probe.id).unwrap();
    assert!(backups.expire("tomorrow", 1).is_empty());
    assert!(backups.expire("2020-13-01", 1).is_empty());
    assert!(backups.expire("1999-01-01", 0).is_empty());
    assert!(backups.expire("2020-01-31", 30).is_empty());
    assert_eq!(backups.expire("2020-02-01", 30), [1]);
    assert_eq!(backups.expire("2020-03-02", 30), Vec::<i64>::new());
    assert_eq!(backups.expire("2020-03-03", 30), [2]);
    assert_eq!(backups.list().iter().map(|s| s.id).collect::<Vec<_>>(), [3]);
}

/// Before it goes, a backup remembers what only the program could tell. Afterwards that decides.
#[test]
fn leftovers_are_known_from_the_backup_alone() {
    let world = World::new();
    let home = world.base.join(r"Programs\Probe");
    let probe = Program { location: Some(home.display().to_string()), ..probe(&world) };
    world.write(r"Programs\Probe\probe.exe", "x");
    world.write(r"Programs\Probe\resources\app-update.yml", "updaterCacheDirName: probe-updater");
    world.write(r"Local\probe-updater\pending\update.7z", "x");
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));

    // Still installed: nothing is a leftover.
    let still = backups.leftovers(1, &probe.id, std::slice::from_ref(&probe));
    assert!(matches!(still, Err(Error::StillThere)));

    std::fs::remove_dir_all(home.join("resources")).unwrap();
    let finds = backups.leftovers(1, &probe.id, &[]).unwrap();
    let sure: Vec<String> = finds.iter().filter(|f| f.group == Group::Sure).map(|f| f.path.clone()).collect();
    assert_eq!(sure, [world.base.join(r"Local\probe-updater").display().to_string(), home.display().to_string()]);

    let shelf = backups.shelf(1).unwrap();
    for find in finds.iter().filter(|f| f.group == Group::Sure) {
        shelf.put(&probe.id, find).unwrap();
    }
    assert!(!world.exists(r"Programs\Probe") && !world.exists(r"Local\probe-updater"));
    let saved = backups.list().remove(0);
    assert_eq!(saved.cleared.len(), 2);
    assert!(saved.size_kb >= 2);
    for kept in saved.cleared {
        shelf.back(kept.number).unwrap();
    }
    assert!(world.exists(r"Programs\Probe\probe.exe") && world.exists(r"Local\probe-updater\pending\update.7z"));
}

/// The uninstaller and the folder are both missing, only the entry is there.
#[test]
fn a_bare_entry_counts_as_removed() {
    let world = World::new();
    let probe = Program { removal: Removal::EntryOnly, ..probe(&world) };
    let backups = world.backups();
    all_saved(&backups, 1, std::slice::from_ref(&probe));
    assert!(!backups.leftovers(1, &probe.id, std::slice::from_ref(&probe)).unwrap().is_empty());
}

#[test]
fn cleared_leftovers_go_with_their_backup_and_not_before() {
    let world = World::new();
    let probe = Program { location: Some(world.base.join(r"Programs\Probe").display().to_string()), ..probe(&world) };
    world.write(r"Programs\Probe\probe.exe", "x");
    world.write(r"Victim\a.exe", "x");
    junction(&world.base.join(r"Programs\Probe\link"), &world.base.join("Victim"));
    let backups = world.backups();
    backups.create(1, "2020-01-01T00:00:00", std::slice::from_ref(&probe), &mut |_, _, _| {}).unwrap();
    let finds = backups.leftovers(1, &probe.id, &[]).unwrap();
    let folder = finds.iter().find(|f| f.why == "home").unwrap();
    backups.shelf(1).unwrap().put(&probe.id, folder).unwrap();
    // The backup is old, but something was moved into it right now.
    assert!(backups.expire("2020-03-03", 30).is_empty());
    backups.delete(1).unwrap();
    assert!(!world.folder().join("1").exists());
    assert!(world.exists(r"Victim\a.exe"));
}
