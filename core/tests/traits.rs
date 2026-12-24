mod common;
use common::{program, TestRoots};
use janitor_core::model::{Program, Root};
use janitor_core::traits::{browser_commands, owners, run_commands};
use windows_registry::{Type, CURRENT_USER};

fn at(id: &str, location: &str) -> Program {
    Program { location: Some(location.into()), ..program(id) }
}

#[test]
fn a_command_belongs_to_the_closest_folder() {
    let list = [
        at("hkcu:Launcher", r"C:\Games"),
        at("hkcu:Game", r"C:\Games\Common\Game"),
        at("hkcu:Other", r"C:\Game"),
        program("hkcu:Nowhere"),
    ];
    let owners = |commands: &[&str]| -> Vec<String> {
        let commands: Vec<String> = commands.iter().map(|c| c.to_string()).collect();
        owners(&commands, &list).iter().map(|id| id.name.clone()).collect()
    };
    assert_eq!(owners(&[r#""C:\Games\Common\Game\game.exe" -silent"#]), ["Game"]);
    assert_eq!(owners(&[r"C:\Games\launcher.exe --tray", r"C:\Games\x.exe"]), ["Launcher"]);
    assert!(owners(&["rundll32.exe x.dll", r"C:\Windows\a.exe", ""]).is_empty());
}

#[test]
fn what_is_switched_off_does_not_start() {
    let roots = TestRoots::new();
    let run = roots.key(Root::Hkcu, "Run");
    for name in ["never touched", "on", "off"] {
        run.set_string(name, name).unwrap();
    }
    let approved = roots.key(Root::Hkcu, "Approved");
    approved.set_bytes("on", Type::Bytes, &[2, 0, 0, 0]).unwrap();
    approved.set_bytes("off", Type::Bytes, &[3, 0, 0, 0]).unwrap();
    let path = |name: &str| format!(r"{}\{name}", roots.roots.hkcu.path);
    let mut found = run_commands(CURRENT_USER, &path("Run"), &path("Approved"));
    found.sort();
    assert_eq!(found, ["never touched", "on"]);
    assert!(run_commands(CURRENT_USER, &path("Missing"), &path("Approved")).is_empty());
}

#[test]
fn browsers_register_themselves() {
    let roots = TestRoots::new();
    roots.key(Root::Hkcu, r"Fox\shell\open\command").set_string("", r"C:\Fox\fox.exe").unwrap();
    roots.key(Root::Hkcu, "Broken");
    assert_eq!(browser_commands(CURRENT_USER, &roots.roots.hkcu.path), [r"C:\Fox\fox.exe"]);
}
