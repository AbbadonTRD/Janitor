use janitor_check::{compare, Listed};
use janitor_core::model::{Group, Kind, Program, Removal};

const KEY: &str = r"HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";

fn entry(key: &str, name: &str, version: &str, more: &str) -> String {
    let flag = |name: &str, default: &str| if more.contains(name) { String::new() } else { format!(r#","{name}":{default}"#) };
    format!(
        r#"{{"RegistryKeyName":"{key}","RegistryPath":"{KEY}\\{key}","DisplayName":"{name}","DisplayVersion":"{version}",
            "EstimatedSizeKb":1000,"InstallDate":"2026-08-13","IsRegistered":true{}{}{}{more}}}"#,
        flag("SystemComponent", "false"),
        flag("IsUpdate", "false"),
        flag("ParentKeyName", "null"),
    )
}

fn program(id: &str, version: &str, size_kb: u64) -> Program {
    Program {
        id: id.parse().unwrap(),
        name: id.split(':').nth(1).unwrap().into(),
        version: Some(version.into()),
        publisher: None,
        size_kb: Some(size_kb),
        size_measured: false,
        installed: Some("2026-08-13".into()),
        location: None,
        command: None,
        quiet_command: None,
        icon_source: None,
        kind: Kind::Other,
        group: Group::Apps,
        removal: Removal::OwnWindow,
    }
}

fn names(list: &[Listed]) -> Vec<&str> {
    list.iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn filters_like_the_app() {
    let export = [
        entry("A", "A", "1", ""),
        entry("B", "B", "2", ""),
        entry("C", "C", "1", ""),
        entry("D", "D", "1", r#","SystemComponent":true"#),
        entry("E", "E", "1", r#","IsUpdate":true"#),
        entry("F", "F", "1", r#","ParentKeyName":"A""#),
        r#"{"RegistryKeyName":null,"RegistryPath":null,"DisplayName":"G","EstimatedSizeKb":0,"IsRegistered":false}"#.into(),
    ];
    // A differs by less than one percent in size, which is rounding.
    let ours = [
        program("hklm64:A", "1", 1005),
        program("hklm64:B", "1", 1000),
        program("hklm64:Z", "1", 1000),
        program("store:S", "1", 1),
    ];
    let report = compare(&ours, &format!("[{}]", export.join(","))).unwrap();
    assert_eq!((names(&report.only_ours), names(&report.only_bcu)), (vec!["Z"], vec!["C"]));
    assert_eq!((names(&report.without_registry), names(&report.store)), (vec!["G"], vec!["S"]));
    let different: Vec<_> = report.different.iter().map(|d| (d.name.as_str(), d.field)).collect();
    assert_eq!(different, [("B", "version")]);
}

#[test]
fn same_key_in_another_root_is_another_program() {
    let export = entry("A", "A", "1", "").replace(r"SOFTWARE\\Microsoft", r"SOFTWARE\\WOW6432Node\\Microsoft");
    let report = compare(&[program("hklm64:A", "1", 1000)], &format!("[{export}]")).unwrap();
    assert_eq!((report.only_ours.len(), report.only_bcu.len()), (1, 1));
}

#[test]
fn broken_export_is_an_error() {
    assert!(compare(&[], "{").is_err());
}
