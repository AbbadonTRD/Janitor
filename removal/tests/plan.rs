use janitor_core::command::Command;
use janitor_core::model::{Group as Kinds, Kind, Program, Removal};
use janitor_removal::plan::{full_path, groups, is_product_code, needs_administrator, needs_helper, step, Refusal, Step, Windows};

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
fn the_silent_command_of_the_vendor_comes_first() {
    let mut p = program("hkcu:Probe_is1", Kind::Inno, Removal::Silent, r"C:\P\un.exe");
    p.quiet_command = Some(r"C:\P\un.exe /SILENT".into());
    assert_eq!(step(&p), Ok(vendor(r"C:\P\un.exe", "/SILENT", true)));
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
}

#[test]
fn programs_of_the_whole_pc_need_rights_and_their_bare_entries_the_helper() {
    let entry = program("hklm64:P", Kind::Other, Removal::EntryOnly, "x");
    let steam = program("hklm64:Steam App 1", Kind::Steam, Removal::Steam, "");
    assert!(needs_administrator(&window("hklm32:P", "x")) && !needs_helper(&window("hklm32:P", "x")));
    assert!(needs_administrator(&entry) && needs_helper(&entry));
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
