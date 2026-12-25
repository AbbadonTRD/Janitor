use janitor_core::model::{Group, Kind, Program, Removal};
use janitor_removal::plan::Windows;
use janitor_removal::preview::{preview, Rights};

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
    assert_eq!(without.items[0].games, ["hklm64:Steam App 2"]);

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

#[test]
fn finds_what_is_open() {
    let me = std::env::current_exe().unwrap();
    let mut p = program("hkcu:Own", Kind::Other, Removal::OwnWindow);
    p.location = Some(me.parent().unwrap().display().to_string());
    let open = preview(&[p], &[], &Windows::built_in(), None, &|_| None, 0).items.remove(0).running;
    assert!(open.contains(&me.file_stem().unwrap().to_string_lossy().into_owned()), "{open:?}");
}
