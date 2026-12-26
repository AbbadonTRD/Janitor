use janitor_core::model::{Group, Kind, Program, Removal};
use janitor_removal::plan::Windows;
use janitor_removal::preview::{close, preview, Rights};

fn program(id: &str, kind: Kind, removal: Removal) -> Program {
    Program {
        id: id.parse().unwrap(),
        name: id.into(),
        version: None,
        publisher: None,
        size_kb: None,
        size_measured: false,
        installed: None,
        location: None,
        command: Some(r"C:\janitor-none\u.exe".into()),
        quiet_command: None,
        icon_source: None,
        kind,
        group: Group::Apps,
        removal,
    }
}

#[test]
fn counts_windows_and_space_only_for_what_can_go() {
    let steam = program("hklm32:Steam", Kind::Other, Removal::OwnWindow);
    let game = program("hklm64:Steam App 1", Kind::Steam, Removal::Steam);
    let other = program("hklm64:Steam App 2", Kind::Steam, Removal::Steam);
    let mut own = program("hkcu:Own", Kind::Other, Removal::OwnWindow);
    own.command = Some(r"C:\janitor-none\other.exe".into());
    let all = [steam.clone(), game.clone(), other, own.clone()];
    let entry = program("hklm64:Entry", Kind::Other, Removal::EntryOnly);
    let chosen = [steam, game, own, entry];
    let look = |helper| preview(&chosen, &all, &Windows::built_in(), helper, &|_| Some(10), 500);

    let without = look(None);
    let blocked: Vec<_> = without.items.iter().map(|i| i.blocked).collect();
    assert_eq!(blocked, [None, None, None, Some("needsSetup")]);
    assert_eq!((without.windows, without.needed_kb, without.asks_windows), (3, 30, false));
    let asks: Vec<_> = without.items.iter().map(|i| i.asks_again).collect();
    assert_eq!(asks, [true, false, false, false]);
    assert_eq!(without.items[0].others, ["hklm64:Steam App 2"]);

    // One question at the start instead of one per program, and a bare entry can go as well.
    let with = look(Some(&Rights { takes: &|_| true, asks: true }));
    assert!(with.items.iter().all(|i| !i.asks_again));
    assert_eq!(with.items[3].blocked, None);
    assert_eq!((with.windows, with.needed_kb, with.asks_windows), (3, 40, true));
    // It is still there from the last run.
    assert!(!look(Some(&Rights { takes: &|_| true, asks: false })).asks_windows);
    assert!(with.restore_point && !without.restore_point);
    // What it refuses asks on its own, and then the helper is not needed at all.
    let look = |helper| preview(&chosen[..3], &all, &Windows::built_in(), helper, &|_| Some(10), 500);
    let refused = look(Some(&Rights { takes: &|_| false, asks: true }));
    assert!(refused.items[0].asks_again && !refused.asks_windows && !refused.restore_point);
}

fn at(id: &str, folder: &str, command: &str) -> Program {
    let folder = (!folder.is_empty()).then(|| folder.into());
    Program { location: folder, command: Some(command.into()), ..program(id, Kind::Other, Removal::OwnWindow) }
}

fn others(chosen: &[&Program], all: &[Program]) -> Vec<Vec<String>> {
    let chosen: Vec<Program> = chosen.iter().map(|p| (*p).clone()).collect();
    preview(&chosen, all, &Windows::built_in(), None, &|_| None, 0).items.into_iter().map(|i| i.others).collect()
}

/// Whoever took the Visual Studio Installer away could not remove Visual Studio any more.
#[test]
fn names_what_hangs_on_a_program() {
    let studio = r"C:\Program Files (x86)\Microsoft Visual Studio";
    let setup = |rest: &str| format!(r#""{studio}\Installer\setup.exe" {rest}"#);
    let tools = at("hklm32:Tools", &format!(r"{studio}\2022\BuildTools"), &setup("uninstall --installPath x"));
    let bare = Program { removal: Removal::EntryOnly, ..at("hklm32:Bare", "", &setup("uninstall")) };
    let near = at("hklm32:Near", r"C:\Program Files (x86)\Microsoft Visual Studio Code", r"C:\Program Files (x86)\Microsoft Visual Studio Code\un.exe");
    let none: [&str; 0] = [];
    // With its folder in the entry, and with nothing but its command.
    for folder in [format!(r"{studio}\Installer"), String::new()] {
        let installer = at("hklm32:Installer", &folder, &setup("/uninstall"));
        let all = [installer.clone(), tools.clone(), bare.clone(), near.clone()];
        assert_eq!(others(&[&installer], &all), [["hklm32:Tools"]], "{folder}");
        assert_eq!(others(&[&tools], &all), [none]);
        // Both go anyway.
        assert_eq!(others(&[&installer, &tools], &all), [none, none]);
    }
    // Nothing of it goes, so nothing goes with it.
    let gone = Program { removal: Removal::NoUninstaller, ..at("hkcu:Gone", &format!(r"{studio}\Installer"), "x") };
    assert_eq!(others(&[&gone], &[gone.clone(), tools.clone()]), [none]);
    let away = Program { removal: Removal::DriveMissing, ..gone.clone() };
    assert_eq!(others(&[&away], &[away.clone(), tools]), [none]);
}

/// Its games lie on another drive, or in its own folder with a command that starts Steam. Never twice.
#[test]
fn games_hang_on_their_launcher() {
    let folder = r"C:\Program Files (x86)\Steam";
    let steam = at("hklm32:Steam", folder, r"C:\Program Files (x86)\Steam\uninstall.exe");
    let game = Program { kind: Kind::Steam, removal: Removal::Steam, ..at("hklm64:Steam App 1", r"D:\Games\One", &format!(r#""{folder}\steam.exe" steam://uninstall/1"#)) };
    let bare = Program { command: None, id: "hklm64:Steam App 2".parse().unwrap(), name: "Two".into(), ..game.clone() };
    let own = at("hkcu:Own", "", &format!(r"{folder}\steamapps\common\Own\un.exe"));
    let all = [steam.clone(), game.clone(), bare, own.clone()];
    assert_eq!(others(&[&steam], &all), [["hklm64:Steam App 1", "Two", "hkcu:Own"]]);
    let none: [&str; 0] = [];
    assert_eq!(others(&[&game, &own], &all), [none, none]);
}

#[test]
fn nothing_hangs_on_a_folder_that_many_share() {
    let none: [&str; 0] = [];
    for folder in [
        r"C:\Program Files",
        r"C:\Windows",
        r"C:\Windows\Installer\x",
        r"C:\ProgramData\Package Cache",
        r"C:\ProgramData\Package Cache\{0}",
        r"C:\Program Files\Common Files\Maker",
        r"C:\Program Files (x86)\Common Files\Maker",
    ] {
        let p = at("hklm64:P", folder, &format!(r"{folder}\un.exe"));
        let all = [p.clone(), at("hklm64:Q", r"C:\Q", &format!(r"{folder}\q\un.exe"))];
        assert_eq!(others(&[&p], &all), [none], "{folder}");
    }
    // One uninstaller for several programs of a maker, and none of them says that it is theirs.
    let shared = r"C:\Program Files\Maker\Setup";
    let one = |id: &str, place: &str| at(id, place, &format!(r"{shared}\un.exe /{id}"));
    let (a, b) = (one("hklm64:A", ""), one("hklm64:B", ""));
    assert_eq!(others(&[&a], &[a.clone(), b]), [none]);
    // It belongs to a third one.
    let (c, d) = (one("hklm64:C", r"C:\Program Files\Maker\C"), one("hklm64:D", shared));
    assert_eq!(others(&[&a], &[a.clone(), c.clone(), d.clone()]), [none]);
    assert_eq!(others(&[&d], &[a, c, d.clone()]), [["hklm64:A", "hklm64:C"]]);
    // Their window belongs to all of them.
    let razer = |id: &str, place: &str| Program { publisher: Some("Razer Inc.".into()), ..at(id, place, r"C:\Program Files (x86)\Razer\Installer\App.exe /x") };
    let (e, f) = (razer("hklm32:E", ""), razer("hklm32:F", r"C:\Program Files (x86)\Razer\F"));
    assert_eq!(others(&[&e], &[e.clone(), f]), [none]);
}

/// Nothing in the tray has a window that could be closed, and not every entry says where the program lies.
#[test]
fn a_program_without_a_window_is_ended() {
    let folder = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(folder.path()).unwrap().display().to_string().trim_start_matches(r"\\?\").to_string();
    let file = format!(r"{base}\u.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_fake-uninstaller"), &file).unwrap();
    let start = || std::process::Command::new(&file).args(["hangs", r"Software\JanitorTest\none"]).spawn().unwrap();
    let (own, other) = (at("hkcu:Own", "", &file), at("hkcu:Other", "", &format!(r"{base}\v.exe")));
    let (mut child, all) = (start(), [own.clone()]);
    let open = preview(std::slice::from_ref(&own), &all, &Windows::built_in(), None, &|_| None, 0).items.remove(0).running;
    assert_eq!(open, ["u"]);
    assert!(close(&own, &all));
    assert!(child.try_wait().unwrap().is_some());
    // The folder of two programs says nothing about which of them is open.
    let mut child = start();
    assert!(close(&own, &[own.clone(), other]));
    assert!(child.try_wait().unwrap().is_none());
    child.kill().unwrap();
    child.wait().unwrap();
}

/// The EA app links from the folder in its entry to the one of its newest version. Its uninstaller does nothing
/// while it runs, and says that all went well.
#[test]
fn what_runs_behind_a_link_is_open_too() {
    let folder = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(folder.path()).unwrap().display().to_string().trim_start_matches(r"\\?\").to_string();
    std::fs::create_dir_all(format!(r"{base}\13.8\App")).unwrap();
    let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(format!(r"{base}\App")).arg(format!(r"{base}\13.8\App")).output();
    assert!(made.unwrap().status.success());
    std::fs::copy(env!("CARGO_BIN_EXE_fake-uninstaller"), format!(r"{base}\13.8\App\u.exe")).unwrap();
    let linked = format!(r"{base}\App\u.exe");
    let mut child = std::process::Command::new(&linked).args(["hangs", r"Software\JanitorTest\none"]).spawn().unwrap();
    let (by_command, by_folder) = (at("hkcu:Own", "", &linked), at("hkcu:Own", &format!(r"{base}\App"), r"C:\Elsewhere\un.exe"));
    let running = |p: &Program| preview(std::slice::from_ref(p), std::slice::from_ref(p), &Windows::built_in(), None, &|_| None, 0).items.remove(0).running;
    let found = [running(&by_command), running(&by_folder)];
    let closed = close(&by_command, std::slice::from_ref(&by_command));
    let gone = child.try_wait().unwrap().is_some();
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(found, [["u"], ["u"]]);
    assert!(closed && gone);
}

#[test]
fn finds_what_is_open() {
    let me = std::env::current_exe().unwrap();
    let mut p = program("hkcu:Own", Kind::Other, Removal::OwnWindow);
    p.location = Some(me.parent().unwrap().display().to_string());
    let open = preview(&[p], &[], &Windows::built_in(), None, &|_| None, 0).items.remove(0).running;
    assert!(open.contains(&me.file_stem().unwrap().to_string_lossy().into_owned()), "{open:?}");
}
