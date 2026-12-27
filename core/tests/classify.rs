mod common;
use common::{raw, FakeFiles};
use janitor_core::classify::{classify, look_inside, Files, RealFiles, Rules};
use janitor_core::location::Protected;
use janitor_core::model::{Group::*, Kind, Program, Removal::*, Root};

fn sort_in(command: &str, quiet: Option<&str>, location: Option<&str>, key: &str, msi: bool, portable: bool) -> Program {
    let files = FakeFiles {
        missing: vec!['X'],
        network: vec!['N'],
        existing: vec![r"C:\Here\un.exe", r"C:\Here\own.exe", r"C:\Here\un.bat", r"C:\Here", r"C:\Program Files (x86)"],
        ..FakeFiles::default()
    };
    let protected = Protected {
        folders: vec![r"C:\Program Files".into(), r"C:\Program Files (x86)".into()],
        trees: vec![r"C:\Windows".into()],
    };
    let mut entry = raw(Root::Hklm64, key);
    entry.command = Some(command.into());
    entry.quiet_command = quiet.map(Into::into);
    entry.location = location.map(Into::into);
    entry.msi = msi;
    entry.winget_portable = portable;
    classify(entry, &Rules::built_in(), &protected, &files)
}

#[test]
fn on_removal() {
    for (command, quiet, location, key, msi, portable, expected) in [
        (r"C:\Gone\un.exe", None, None, "a", false, false, EntryOnly),
        (r"C:\Gone\un.exe", Some(r"C:\Gone\un.exe /S"), Some(r"C:\Gone"), "a", false, false, EntryOnly),
        // A main folder is not the folder of the program.
        (r"C:\Gone\un.exe", None, Some(r"C:\Program Files (x86)\"), "a", false, false, EntryOnly),
        (r"C:\Gone\un.exe", None, Some(r"C:\Here"), "a", false, false, NoUninstaller),
        (r"C:\Gone\un.exe", None, Some(r"C:\Here"), "Probe_is1", false, false, NoUninstaller),
        // Without a folder in the entry, the one the uninstaller lay in counts.
        (r"C:\Here\gone.exe /x", None, None, "a", false, false, NoUninstaller),
        (r"C:\Program Files (x86)\gone.exe", None, None, "a", false, false, EntryOnly),
        // The other command still works.
        (r"C:\Gone\un.exe", Some(r"C:\Here\un.exe /S"), Some(r"C:\Here"), "a", false, false, Silent),
        // Steam does not need the file of the entry.
        (r"C:\Gone\steam.exe", None, Some(r"C:\Here"), "Steam App 10", false, false, Steam),
        // Network counts as present and is never touched.
        (r"C:\Gone\un.exe", None, Some(r"N:\App"), "a", false, false, OwnWindow),
        (r"X:\Game\un.exe", None, None, "a", false, false, DriveMissing),
        // The program may still be on the unplugged drive.
        (r"C:\Gone\un.exe", None, Some(r"X:\Game"), "a", false, false, DriveMissing),
        (r"\\server\x\un.exe", None, None, "a", false, false, OwnWindow),
        (r"N:\x\un.exe", None, None, "a", false, false, OwnWindow),
        (r"C:\Here\un.exe", None, None, "Steam App 10", false, false, Steam),
        (r"C:\Here\un.exe", Some(r"C:\Here\un.exe /S"), None, "a", false, false, Silent),
        (r"C:\Here\un.exe", None, None, "Probe_is1", false, false, Silent),
        ("MsiExec.exe /X{AB}", None, None, "{AB}", true, false, Silent),
        ("winget uninstall --product-code X", None, None, "X", false, true, Silent),
        (r"C:\Here\un.exe", None, None, "a", false, false, OwnWindow),
        // Without quotes and extension nobody knows where the file name ends.
        (r"C:\Some Folder\uninstall /x", None, None, "a", false, false, OwnWindow),
    ] {
        let program = sort_in(command, quiet, location, key, msi, portable);
        assert_eq!(program.removal, expected, "{command} {location:?} {key}");
    }
}

#[test]
fn an_uninstaller_made_with_nsis_runs_by_itself() {
    let files = FakeFiles {
        network: vec!['N'],
        existing: vec![r"C:\Here\un.exe", r"C:\Here\own.exe", r"C:\Here\un.bat"],
        nsis: vec![r"C:\Here\un.exe"],
        ..FakeFiles::default()
    };
    let look = |command: &str, quiet: Option<&str>, key: &str| {
        let mut p = sort_in(command, quiet, None, key, false, false);
        look_inside(&mut p, &files);
        (p.kind, p.removal)
    };
    assert_eq!(look(r#""C:\Here\un.exe" /currentuser"#, None, "a"), (Kind::Nsis, Silent));
    assert_eq!(look(r"C:\Here\own.exe", None, "a"), (Kind::Other, OwnWindow));
    // Nothing to find out, so nobody reads the file. The network is never touched.
    assert_eq!(look(r"C:\Here\un.exe", Some(r"C:\Here\un.exe /S"), "a"), (Kind::Other, Silent));
    assert_eq!(look(r"C:\Here\un.exe", None, "Probe_is1"), (Kind::Inno, Silent));
    for command in [r"N:\x\un.exe", r"\\server\x\un.exe", "un.exe", r"C:\Here\un.bat"] {
        assert_eq!(look(command, None, "a"), (Kind::Other, OwnWindow), "{command}");
    }
}

/// Every one of them says so in two places near the beginning. A large file is not read to its end.
#[test]
fn nsis_shows_in_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = |at: usize, mark: &str| {
        let mut data = vec![b'x'; at];
        data.extend(mark.as_bytes());
        data.extend([0; 500]);
        let path = dir.path().join(format!("{at}{}", mark.len()));
        std::fs::write(&path, data).unwrap();
        RealFiles.is_nsis(path.to_str().unwrap())
    };
    for mark in ["NullsoftInst", "Nullsoft.NSIS.exehead"] {
        // The second one lies across two pieces, wherever those meet.
        for at in [0, (128 << 10) - 5, 700_000] {
            assert!(file(at, mark), "{mark} {at}");
        }
        assert!(!file(5 << 20, mark));
    }
    assert!(!file(100, "Nullsoft") && !RealFiles.is_nsis(r"C:\janitor-none\un.exe"));
}

#[test]
fn an_uninstaller_that_can_never_start_counts_as_none() {
    let files = FakeFiles {
        missing: vec!['X'],
        network: vec!['N'],
        existing: vec![r"C:\Here\un.exe", r"C:\Here\bad.exe", r"C:\Here\un.bat"],
        broken: vec![r"C:\Here\bad.exe", r"C:\Here\un.bat"],
        ..FakeFiles::default()
    };
    let look = |p: Program| {
        let mut p = p;
        look_inside(&mut p, &files);
        p.removal
    };
    let broken = |command: &str, quiet: Option<&str>| {
        let (command, quiet_command) = (Some(command.into()), quiet.map(Into::into));
        look(Program { command, quiet_command, ..common::program("hkcu:a") }) == NoUninstaller
    };
    for yes in [r"C:\Here\bad.exe", r#""C:\Here\bad.exe" /x"#] {
        assert!(broken(yes, None), "{yes}");
    }
    // Nobody knows about these, or Windows starts them another way.
    for no in [r"C:\Here\un.exe", r"C:\Here\un.bat", r"X:\un.exe", r"N:\un.exe", "powershell.exe -File x", r"C:\Some Folder\uninstall /x"] {
        assert!(!broken(no, None), "{no}");
    }
    assert!(!broken(r"C:\Here\gone.exe", Some(r"C:\Here\un.exe /S")) && !broken(r"C:\Here\un.exe", Some(r"C:\Here\gone.exe")));
    assert!(broken(r"C:\Here\gone.exe", Some(r"C:\Here\bad.exe")));
    let bad = |kind, removal| Program { kind, removal, command: Some(r"C:\Here\bad.exe".into()), ..common::program("hkcu:a") };
    for (kind, removal) in [(Kind::Msi, Silent), (Kind::Steam, Steam), (Kind::Other, EntryOnly), (Kind::Other, DriveMissing)] {
        assert_eq!(look(bad(kind, removal)), removal, "{kind:?}");
    }
    assert_eq!(look(bad(Kind::Inno, Silent)), NoUninstaller);
}

#[test]
fn windows_knows_what_a_program_is() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("un.exe");
    std::fs::write(&text, "no program").unwrap();
    assert!(!RealFiles.runs(text.to_str().unwrap()));
    std::fs::write(&text, "").unwrap();
    assert!(!RealFiles.runs(text.to_str().unwrap()));
    assert!(RealFiles.runs(std::env::current_exe().unwrap().to_str().unwrap()));
    // The ones for 32 bits run as well.
    assert!(RealFiles.runs(r"C:\Windows\SysWOW64\cmd.exe"));
    // One for ARM, as on a PC with such a processor. A translated Janitor hears there that it is no program.
    let mut arm = vec![0; 0x200];
    arm[..2].copy_from_slice(b"MZ");
    arm[0x3C] = 0x80;
    arm[0x80..0x86].copy_from_slice(b"PE\0\0\x64\xAA");
    std::fs::write(&text, &arm).unwrap();
    assert!(RealFiles.runs(text.to_str().unwrap()));
    // Cut off in the middle, or a place far outside of the file.
    std::fs::write(&text, &arm[..0x82]).unwrap();
    assert!(!RealFiles.runs(text.to_str().unwrap()));
    arm[0x3C..0x40].fill(0xFF);
    std::fs::write(&text, &arm).unwrap();
    assert!(!RealFiles.runs(text.to_str().unwrap()));
}

#[test]
fn main_folder_is_no_location() {
    assert_eq!(sort_in(r"C:\Here\un.exe", None, Some(r"C:\Program Files (x86)\"), "a", false, false).location, None);
    let location = sort_in(r"C:\Here\un.exe", None, Some(r#""C:\Here\""#), "a", false, false).location;
    assert_eq!(location.as_deref(), Some(r"C:\Here"));
}

#[test]
fn groups() {
    let rules = Rules::built_in();
    for (name, publisher, key, expected) in [
        ("Microsoft Visual C++ 2013 Redistributable (x64)", "Microsoft Corporation", "x", Runtimes),
        ("NVIDIA PhysX", "NVIDIA Corporation", "x", Runtimes),
        ("Some game", "", "Steam App 10", Games),
        ("Riot Vanguard", "Riot Games, Inc.", "x", Drivers),
        ("Riot Client", "Riot Games, Inc", "x", Apps),
        ("Something", "Unknown", "x", Apps),
    ] {
        assert_eq!(rules.group(name, publisher, key), expected, "{name}");
    }
}

#[test]
fn broken_rule_file_is_an_error() {
    let load = |name: &str| {
        let groups = format!(r#"{{"version":1,"rules":[{{"group":"games","name":"{name}"}}]}}"#);
        Rules::from_json(&groups, r#"{"version":1,"hidden":[]}"#)
    };
    assert_eq!(load("^Probe").unwrap().group("probe 2", "", ""), Games);
    assert!(load("(").is_err());
}
