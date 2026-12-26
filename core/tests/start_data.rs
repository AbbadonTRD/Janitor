mod common;
use common::program;
use janitor_core::model::{Group, Kind, Program, Removal};
use janitor_core::start_data::{IconMessage, StartData};
use janitor_core::storage::{Origin, Plate, Settings};
use serde_json::Value;

/// One invented program per group and per kind of removal, the last one without any optional field.
fn sample() -> StartData {
    let text = |t: &str| Some(t.to_string());
    let sample = |id: &str, name: &str, group, removal, kind| Program {
        name: name.into(),
        version: text("1.2.3"),
        publisher: text("Sample Ltd"),
        size_kb: Some(204_800),
        installed: text("2026-08-13"),
        location: text(r"C:\Program Files\Sample"),
        command: text(r#""C:\Program Files\Sample\uninstall.exe""#),
        icon_source: text(r"C:\Program Files\Sample\sample.exe,0"),
        kind,
        group,
        removal,
        ..program(id)
    };
    StartData {
        programs: vec![
            sample("hklm64:Steam App 10", "Sample Game", Group::Games, Removal::Steam, Kind::Steam),
            Program {
                quiet_command: text("MsiExec.exe /X{0} /qn"),
                size_measured: true,
                ..sample("hklm64:{0}", "Sample Runtime", Group::Runtimes, Removal::Silent, Kind::Msi)
            },
            sample("hklm32:Driver", "Sample Driver", Group::Drivers, Removal::OwnWindow, Kind::Other),
            sample("hkcu:Tool_is1", "Sample Tool", Group::Apps, Removal::DriveMissing, Kind::Inno),
            sample("hkcu:Reader", "Sample Reader", Group::Apps, Removal::NoUninstaller, Kind::Nsis),
            Program {
                name: "Sample Leftover".into(),
                removal: Removal::EntryOnly,
                ..program("hklm32:Leftover")
            },
        ],
        icons: vec![IconMessage { id: "hklm64:Steam App 10".parse().unwrap(), plate: Plate::White }],
        settings: Settings::default(),
        display_language: "de-CH".into(),
        region: "de-CH".into(),
        origin: Origin::Existing,
    }
}

/// The interface checks the same file, so both sides mean the same.
#[test]
fn contract() {
    let ours = serde_json::to_value(sample()).unwrap();
    if let Some(path) = std::env::var_os("WRITE_CONTRACT") {
        std::fs::write(path, serde_json::to_string_pretty(&ours).unwrap() + "\n").unwrap();
    }
    let contract: Value = serde_json::from_str(include_str!("../../contract/start-data.json")).unwrap();
    assert_eq!(ours, contract);
}
