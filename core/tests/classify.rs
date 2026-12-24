mod common;
use common::{raw, FakeFiles};
use janitor_core::classify::{classify, Rules};
use janitor_core::location::Protected;
use janitor_core::model::{Group::*, Program, Removal::*, Root};

fn sort_in(command: &str, quiet: Option<&str>, location: Option<&str>, key: &str, msi: bool, portable: bool) -> Program {
    let files = FakeFiles {
        missing: vec!['X'],
        network: vec!['N'],
        existing: vec![r"C:\Here\un.exe", r"C:\Here", r"C:\Program Files (x86)"],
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
        (r"C:\Gone\un.exe", None, Some(r"C:\Here"), "a", false, false, OwnWindow),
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
