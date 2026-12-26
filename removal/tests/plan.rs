use janitor_core::command::Command;
use janitor_core::model::{Group as Kinds, Kind, Program, Removal};
use janitor_removal::plan::{by_hand, full_path, groups, is_product_code, needs_administrator, needs_helper, step, Refusal, Step, Windows};

const CODE: &str = "{0123ABCD-4567-89ab-CDEF-0123456789AB}";

fn program(id: &str, kind: Kind, removal: Removal, command: &str) -> Program {
    Program {
        id: id.parse().unwrap(),
        name: id.split_once(':').unwrap().1.into(),
        version: None,
        publisher: None,
        size_kb: None,
        size_measured: false,
        installed: None,
        location: None,
        command: (!command.is_empty()).then(|| command.into()),
        quiet_command: None,
        icon_source: None,
        kind,
        group: Kinds::Apps,
        removal,
    }
}

fn window(id: &str, command: &str) -> Program {
    program(id, Kind::Other, Removal::OwnWindow, command)
}

fn vendor(file: &str, arguments: &str, silent: bool) -> Step {
    Step::Vendor { command: Command { file: file.into(), arguments: arguments.into() }, silent }
}

#[test]
fn every_kind_gets_its_own_way() {
    let msi = program(&format!("hkcu:{CODE}"), Kind::Msi, Removal::Silent, "MsiExec.exe /I{X}");
    assert_eq!(step(&msi), Ok(Step::Msi { product: CODE.into() }));
    let steam = program("hklm64:Steam App 10", Kind::Steam, Removal::Steam, r#""C:\Steam\steam.exe" steam://uninstall/10"#);
    assert_eq!(step(&steam), Ok(Step::Steam { number: "10".into() }));
    let store = program("store:Probe_1", Kind::Store, Removal::Silent, "");
    assert_eq!(step(&store), Ok(Step::Store { family: "Probe_1".into() }));
    let inno = program("hkcu:Probe_is1", Kind::Inno, Removal::Silent, r#""C:\Probe\unins000.exe""#);
    assert_eq!(step(&inno), Ok(vendor(r"C:\Probe\unins000.exe", "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART", true)));
    assert_eq!(step(&window("hkcu:P", r"C:\P\un.exe /x")), Ok(vendor(r"C:\P\un.exe", "/x", false)));
}

#[test]
fn nsis_only_needs_one_word_to_be_silent() {
    for (line, arguments) in [
        (r#""C:\P\un.exe""#, "/S"),
        (r"C:\P\un.exe /currentuser", "/currentuser /S"),
        (r"C:\P\un.exe /S /currentuser", "/S /currentuser"),
        // Only the large letter counts, and only alone.
        (r"C:\P\un.exe /s /SETUP", "/s /SETUP /S"),
        // This one has to be the last, everything after it is the folder.
        (r"C:\P\un.exe /x _?=C:\P Q", r"/x /S _?=C:\P Q"),
        (r"C:\P\un.exe _?=C:\P", r"/S _?=C:\P"),
    ] {
        assert_eq!(step(&program("hkcu:P", Kind::Nsis, Removal::Silent, line)), Ok(vendor(r"C:\P\un.exe", arguments, true)), "{line}");
    }
}

#[test]
fn after_a_silent_way_comes_the_one_its_maker_meant() {
    let next = |kind, command: &str, quiet: Option<&str>| {
        let mut p = program("hkcu:P", kind, Removal::Silent, command);
        p.quiet_command = quiet.map(Into::into);
        by_hand(&p, &step(&p).unwrap())
    };
    let file = r"C:\P\un.exe";
    assert_eq!(next(Kind::Nsis, r"C:\P\un.exe /currentuser", None), Some(vendor(file, "/currentuser", false)));
    assert_eq!(next(Kind::Nsis, r"C:\P\un.exe /S /x", None), Some(vendor(file, "/x", false)));
    assert_eq!(next(Kind::Inno, r"C:\P\un.exe", None), Some(vendor(file, "", false)));
    assert_eq!(next(Kind::Inno, r"C:\P\un.exe /SILENT /LOG", Some(r"C:\P\un.exe /SILENT")), Some(vendor(file, "/LOG", false)));
    assert_eq!(next(Kind::Other, r"C:\P\un.exe /x", Some(r"C:\P\un.exe /x /quiet")), Some(vendor(file, "/x", false)));
    let msi = Step::MsiWindow { product: CODE.into() };
    assert!(msi.has_window());
    assert_eq!(next(Kind::Other, &format!("MsiExec.exe /I{CODE}"), None).as_ref(), Some(&msi));
    assert_eq!(next(Kind::Other, &format!("MsiExec.exe /X{CODE}"), Some(r"C:\P\un.exe /q")), Some(msi));
    // There is only the silent one.
    assert_eq!(next(Kind::Other, r"C:\P\un.exe /x", Some(r"C:\P\un.exe /x")), None);
    assert_eq!(next(Kind::Other, "", Some(r"C:\P\un.exe /x")), None);
    assert_eq!(next(Kind::WingetPortable, "winget uninstall --product-code P", None), None);
    // What has a window already gets no other one.
    let own = window("hkcu:P", r"C:\P\un.exe");
    assert_eq!(by_hand(&own, &step(&own).unwrap()), None);
}

#[test]
fn the_silent_command_of_the_vendor_comes_first() {
    let mut p = program("hkcu:Probe_is1", Kind::Inno, Removal::Silent, r"C:\P\un.exe");
    p.quiet_command = Some(r"C:\P\un.exe /SILENT".into());
    assert_eq!(step(&p), Ok(vendor(r"C:\P\un.exe", "/SILENT", true)));
}

/// Nobody waits two minutes in front of a question that was not supposed to come.
#[test]
fn a_window_of_a_silent_way_is_a_question() {
    let seconds = |step: Step, window| step.patience(window).as_secs();
    assert_eq!((seconds(vendor("u", "/S", true), false), seconds(vendor("u", "/S", true), true)), (120, 15));
    assert_eq!((seconds(vendor("u", "", false), false), seconds(vendor("u", "", false), true)), (30, 30));
}

#[test]
fn an_msi_command_never_opens_the_change_dialog() {
    let p = window("hkcu:Probe", &format!("MsiExec.exe /I{CODE}"));
    assert_eq!(step(&p), Ok(Step::Msi { product: CODE.into() }));
}

#[test]
fn only_a_real_product_code_reaches_msiexec() {
    assert!(is_product_code(CODE));
    for bad in ["", "{}", "{0123ABCD-4567-89ab-CDEF-0123456789AB} /i C:\\x.msi", "0123ABCD-4567-89ab-CDEF-0123456789AB"] {
        assert!(!is_product_code(bad), "{bad}");
    }
    let odd = program("hkcu:Probe", Kind::Msi, Removal::Silent, "");
    assert_eq!(step(&odd), Err(Refusal::NoCommand));
}

#[test]
fn what_cannot_be_removed_says_why() {
    // It would remove itself while it works.
    assert_eq!(step(&program("hklm64:Janitor", Kind::Other, Removal::OwnWindow, r"C:\u.exe")), Err(Refusal::Itself));
    assert_eq!(step(&program("hkcu:P", Kind::Other, Removal::DriveMissing, r"X:\u.exe")), Err(Refusal::DriveMissing));
    assert_eq!(step(&program("hkcu:P", Kind::Other, Removal::EntryOnly, r"C:\u.exe")), Ok(Step::Entry));
    assert_eq!(step(&program("hkcu:P", Kind::Inno, Removal::NoUninstaller, r"C:\u.exe")), Ok(Step::Entry));
}

#[test]
fn programs_of_the_whole_pc_need_rights_and_their_bare_entries_the_helper() {
    let entry = program("hklm64:P", Kind::Other, Removal::EntryOnly, "x");
    let steam = program("hklm64:Steam App 1", Kind::Steam, Removal::Steam, "");
    assert!(needs_administrator(&window("hklm32:P", "x")) && !needs_helper(&window("hklm32:P", "x")));
    assert!(needs_administrator(&entry) && needs_helper(&entry));
    assert!(needs_helper(&program("hklm64:P", Kind::Other, Removal::NoUninstaller, "x")));
    assert!(!needs_administrator(&window("hkcu:P", "x")));
    assert!(!needs_administrator(&steam) && !needs_helper(&steam));
}

#[test]
fn windows_come_first_then_steam_then_launchers_then_the_silent_ones() {
    let list = [
        program("hkcu:Quiet_is1", Kind::Inno, Removal::Silent, r"C:\Q\u.exe"),
        window("hklm32:Steam", r"C:\Steam\uninstall.exe"),
        program("hklm64:Steam App 1", Kind::Steam, Removal::Steam, ""),
        window("hkcu:Own", r"C:\O\u.exe"),
    ];
    let order: Vec<_> = groups(&list, &Windows::built_in()).into_iter().map(|g| g.members).collect();
    assert_eq!(order, [[3], [2], [1], [0]]);
}

#[test]
fn one_window_for_the_same_command_or_a_known_vendor() {
    let razer = |id: &str, arguments: &str| {
        let mut p = window(id, &format!(r#""C:\Program Files (x86)\Razer\Installer\App.exe" {arguments}"#));
        p.publisher = Some("Razer Inc.".into());
        p
    };
    let list = [
        razer("hklm32:A", "/a"),
        window("hkcu:X", r"C:\X\u.exe /all"),
        razer("hklm32:B", "/b"),
        window("hkcu:Y", r"C:\X\u.exe /all"),
        window("hkcu:Z", r"C:\X\u.exe /z"),
    ];
    let found = groups(&list, &Windows::built_in());
    let members: Vec<_> = found.iter().map(|g| g.members.clone()).collect();
    assert_eq!(members, [vec![0, 2], vec![1, 3], vec![4]]);
    assert_eq!(found[0].vendor, "Razer");
}

#[test]
fn a_bare_name_only_means_the_windows_folder() {
    let system = r"C:\Windows\System32";
    assert_eq!(full_path("rundll32", system).unwrap(), r"C:\Windows\System32\rundll32.exe");
    assert_eq!(full_path(r"C:\P\u.exe", system).unwrap(), r"C:\P\u.exe");
    assert_eq!(full_path(r"..\u.exe", system), None);
    assert_eq!(full_path(r"folder\u.exe", system), None);
}
