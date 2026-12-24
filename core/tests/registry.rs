mod common;
use common::{app, ids, only, TestRoots};
use janitor_core::model::{ProgramId, Root::*};
use janitor_core::registry::{date, read, Branch};

#[test]
fn visibility() {
    let t = TestRoots::new();
    app(&t.key(Hklm64, "good"));
    let k = t.key(Hklm64, "system");
    app(&k);
    k.set_u32("SystemComponent", 1).unwrap();
    k.set_u32("WindowsInstaller", 1).unwrap();
    let k = t.key(Hklm64, "child");
    app(&k);
    k.set_string("ParentKeyName", "good").unwrap();
    let k = t.key(Hklm64, "patch");
    app(&k);
    k.set_string("ReleaseType", "Security Update").unwrap();
    let k = t.key(Hklm64, "kb");
    app(&k);
    k.set_string("", "KB123456").unwrap();
    t.key(Hklm64, "noCommand").set_string("DisplayName", "X").unwrap();
    t.key(Hklm64, "noName").set_string("UninstallString", "x.exe").unwrap();
    assert_eq!(ids(&read(&t.roots)), ["hklm64:good"]);
}

#[test]
fn same_key_in_three_roots_stays_separate() {
    let t = TestRoots::new();
    for root in [Hklm64, Hklm32, Hkcu] {
        app(&t.key(root, "Double"));
    }
    assert_eq!(ids(&read(&t.roots)), ["hkcu:Double", "hklm32:Double", "hklm64:Double"]);
}

#[test]
fn hidden_command_still_counts() {
    let t = TestRoots::new();
    let k = t.key(Hkcu, "hidden");
    k.set_string("DisplayName", "Probe").unwrap();
    k.set_string("UninstallString_hidden", r"C:\Probe\un.exe").unwrap();
    assert_eq!(only(read(&t.roots)).command.as_deref(), Some(r"C:\Probe\un.exe"));
}

#[test]
fn dates() {
    assert_eq!(date("20261308").as_deref(), Some("2026-08-13"));
    assert_eq!(date("20260831").as_deref(), Some("2026-08-31"));
    for none in ["", "2026", "00000000", "20261399", "20260231", "12/22/2026"] {
        assert_eq!(date(none), None, "{none}");
    }
}

#[test]
fn broken_values_only_cost_the_value() {
    let t = TestRoots::new();
    let k = t.key(Hkcu, "broken");
    app(&k);
    k.set_string("EstimatedSize", "2048").unwrap();
    k.set_u32("DisplayVersion", 7).unwrap();
    k.set_u32("InstallDate", 1).unwrap();
    k.set_string("InstallLocation", "").unwrap();
    k.set_bytes("Publisher", windows_registry::Type::Bytes, &[1, 2, 3]).unwrap();
    let e = only(read(&t.roots));
    assert_eq!((e.size_kb, e.version.as_deref(), e.installed.as_deref()), (Some(2048), Some("7"), None));
    assert_eq!((e.location.as_deref(), e.publisher.as_deref()), (None, None));
}

#[test]
fn expandable_text_is_expanded() {
    let t = TestRoots::new();
    let k = t.key(Hkcu, "expand");
    k.set_string("DisplayName", "Probe").unwrap();
    k.set_expand_string("UninstallString", r"%SystemRoot%\un.exe").unwrap();
    let command = only(read(&t.roots)).command.unwrap();
    assert!(command.to_lowercase().ends_with(r":\windows\un.exe"), "{command}");
}

#[test]
fn locked_root_is_reported_and_missing_root_is_not() {
    let mut t = TestRoots::new();
    app(&t.key(Hkcu, "there"));
    t.roots.hklm64 = Branch { machine: true, path: r"SAM\SAM".into() };
    t.roots.hklm32 = Branch { machine: false, path: r"Software\JanitorTest\missing".into() };
    let scan = read(&t.roots);
    assert_eq!(scan.unreadable, [Hklm64]);
    assert_eq!(ids(&scan), ["hkcu:there"]);
}

#[test]
fn locked_key_is_reported() {
    let mut t = TestRoots::new();
    // Everyone may list HKLM\SAM, but only Windows itself may open the key in it.
    t.roots.hklm64 = Branch { machine: true, path: "SAM".into() };
    let scan = read(&t.roots);
    assert_eq!(scan.locked, [ProgramId { root: Hklm64, name: "SAM".into() }]);
    assert!(scan.entries.is_empty() && scan.unreadable.is_empty());
}

#[test]
fn portable_winget_package() {
    let t = TestRoots::new();
    let k = t.key(Hkcu, "portable");
    app(&k);
    k.set_string("WinGetInstallerType", "portable").unwrap();
    assert!(only(read(&t.roots)).winget_portable);
}

#[test]
fn id_survives_text() {
    let id = ProgramId { root: Hklm32, name: "A: b".into() };
    assert_eq!(id.to_string(), "hklm32:A: b");
    assert_eq!("hklm32:A: b".parse::<ProgramId>().unwrap(), id);
    assert_eq!(serde_json::to_string(&id).unwrap(), "\"hklm32:A: b\"");
    assert!("nowhere:x".parse::<ProgramId>().is_err());
}
