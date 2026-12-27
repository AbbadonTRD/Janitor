mod common;
use common::program;
use janitor_core::model::Program;
use janitor_core::run::{Run, RunKind, RunPhase};
use janitor_core::storage::{AiChoice, AiService, Align, Brightness, Icon, Origin, Plate, Settings, Storage, WindowState};
use rusqlite::Connection;
use serde_json::json;
use std::fs;
use std::time::{Duration, Instant};
use tempfile::{tempdir, TempDir};

fn file(dir: &TempDir) -> std::path::PathBuf {
    dir.path().join("janitor.db")
}

#[test]
fn survives_a_restart() {
    let dir = tempdir().unwrap();
    let list = vec![Program { size_kb: Some(7), ..program("hklm64:b") }, program("store:a")];
    let window = WindowState { x: -5, y: 7, width: 900, height: 650, maximized: true };
    {
        let (mut s, origin) = Storage::open(&dir.path().join("new folder"));
        assert_eq!(origin, Origin::New);
        s.set_programs(&list).unwrap();
        s.set("color", &json!("teal")).unwrap();
        s.set("window", &serde_json::to_value(window).unwrap()).unwrap();
        s.set_icon(&list[0].id, "a.exe,0", &Icon { png: vec![1, 2], plate: Plate::White }).unwrap();
    }
    let (s, origin) = Storage::open(&dir.path().join("new folder"));
    assert_eq!(origin, Origin::Existing);
    assert_eq!(s.programs(), list);
    assert_eq!(s.settings(), Settings { color: "teal".into(), window: Some(window), ..Settings::default() });
    assert_eq!(s.icon_state(), [(list[0].id.clone(), "a.exe,0".into(), Plate::White)]);
    assert_eq!(s.icon(&list[0].id).unwrap().png, [1, 2]);
    assert!(s.icon(&list[1].id).is_none());
}

#[test]
fn icons_of_removed_programs_go_too() {
    let dir = tempdir().unwrap();
    let (mut s, _) = Storage::open(dir.path());
    let list = [program("hkcu:a"), program("hkcu:b")];
    s.set_programs(&list).unwrap();
    for p in &list {
        s.set_icon(&p.id, "x", &Icon { png: vec![1], plate: Plate::None }).unwrap();
    }
    s.set_programs(&list[..1]).unwrap();
    assert_eq!(s.icon_state().len(), 1);
}

#[test]
fn damaged_file_is_put_aside() {
    let dir = tempdir().unwrap();
    fs::write(file(&dir), b"not sqlite, but long enough to look like a real file".repeat(40)).unwrap();
    let (mut s, origin) = Storage::open(dir.path());
    assert_eq!(origin, Origin::Replaced);
    assert!(s.programs().is_empty());
    s.set_programs(&[program("hkcu:a")]).unwrap();
    let aside = fs::read_dir(dir.path()).unwrap().filter_map(Result::ok);
    assert_eq!(aside.filter(|f| f.file_name().to_string_lossy().starts_with("janitor-damaged-")).count(), 1);
    drop(s);
    assert_eq!(Storage::open(dir.path()).1, Origin::Existing);
}

#[test]
fn newer_version_stays_untouched() {
    let dir = tempdir().unwrap();
    Connection::open(file(&dir)).unwrap().execute_batch("PRAGMA user_version = 999").unwrap();
    let before = fs::read(file(&dir)).unwrap();
    let (s, origin) = Storage::open(dir.path());
    assert_eq!(origin, Origin::NewerVersion);
    s.set("color", &json!("green")).unwrap();
    assert_eq!(s.settings().color, "green");
    drop(s);
    assert_eq!(fs::read(file(&dir)).unwrap(), before);
}

#[test]
fn locked_file_does_not_block_the_start() {
    let dir = tempdir().unwrap();
    drop(Storage::open(dir.path()));
    let other = Connection::open(file(&dir)).unwrap();
    other.execute_batch("PRAGMA journal_mode = DELETE; BEGIN EXCLUSIVE").unwrap();
    let start = Instant::now();
    let (_, origin) = Storage::open(dir.path());
    assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
    assert_eq!(origin, Origin::Locked);
}

#[test]
fn a_broken_value_only_resets_itself() {
    let dir = tempdir().unwrap();
    drop(Storage::open(dir.path()));
    Connection::open(file(&dir))
        .unwrap()
        .execute_batch(
            r#"INSERT INTO settings VALUES ('brightness', '"purple"'), ('columns', '[1]'), ('sort', 'no json'), ('color', '"teal"')"#,
        )
        .unwrap();
    let settings = Storage::open(dir.path()).0.settings();
    assert_eq!((settings.brightness, settings.color.as_str()), (Brightness::Auto, "teal"));
    assert_eq!((settings.columns, settings.sort), (Settings::default().columns, Settings::default().sort));
}

#[test]
fn invalid_settings_are_rejected() {
    let dir = tempdir().unwrap();
    let (s, _) = Storage::open(dir.path());
    for (key, value) in [
        ("nothing", json!(1)),
        ("color", json!("purple")),
        ("customColor", json!("red")),
        ("language", json!("es")),
        ("columns", json!([96, 72, 82])),
        ("columns", json!([96, 72, 82, 0])),
        ("panes", json!({ "left": 196 })),
        ("align", json!("top")),
        ("installHelp", json!("no")),
        ("managers", json!({ "scoop": "on" })),
        ("managers", json!({ "winget": false })),
        ("managers", json!({ "../x": true })),
        ("managers", json!(["scoop"])),
        ("ai", json!("claude")),
        ("ai", json!({ "service": "other", "model": null })),
        ("ai", json!({ "service": "ollama", "model": "" })),
        ("ai", json!({ "service": "ollama", "model": "a\nb" })),
        ("ai", json!({ "service": "ollama", "model": "a".repeat(300) })),
        // The key has its place elsewhere, so it cannot get in here by mistake.
        ("ai", json!({ "service": "claude", "model": null, "key": "sk-1" })),
    ] {
        assert!(s.set(key, &value).is_err(), "{key} {value}");
    }
    assert_eq!(s.settings(), Settings::default());
    s.set("language", &json!("it")).unwrap();
    s.set("language", &json!(null)).unwrap();
    assert_eq!(s.settings().language, None);
    s.set("align", &json!("center")).unwrap();
    assert_eq!(s.settings().align, Align::Center);
    assert!(s.settings().install_help);
    s.set("installHelp", &json!(false)).unwrap();
    assert!(!s.settings().install_help);
}

#[test]
fn a_switched_package_manager_stays_as_it_is() {
    let dir = tempdir().unwrap();
    let (s, _) = Storage::open(dir.path());
    assert!(s.settings().managers.is_empty());
    s.set("managers", &json!({ "scoop": false, "choco": true })).unwrap();
    drop(s);
    let settings = Storage::open(dir.path()).0.settings();
    assert_eq!(serde_json::to_value(settings).unwrap()["managers"], json!({ "choco": true, "scoop": false }));
}

#[test]
fn the_own_ai_is_off_until_somebody_chooses_one() {
    let dir = tempdir().unwrap();
    let (s, _) = Storage::open(dir.path());
    assert_eq!(s.settings().ai, None);
    s.set("ai", &json!({ "service": "ollama", "model": "gemma4:12b" })).unwrap();
    let ollama = AiChoice { service: AiService::Ollama, model: Some("gemma4:12b".into()) };
    assert_eq!(s.settings().ai, Some(ollama));
    s.set("ai", &json!({ "service": "chatGpt", "model": null })).unwrap();
    assert_eq!(s.settings().ai, Some(AiChoice { service: AiService::ChatGpt, model: None }));
    assert_eq!(serde_json::to_value(s.settings()).unwrap()["ai"], json!({ "service": "chatGpt", "model": null }));
    s.set("ai", &json!(null)).unwrap();
    assert_eq!(s.settings().ai, None);
}

#[test]
fn one_program_is_saved_without_the_others() {
    let dir = tempdir().unwrap();
    let mut storage = Storage::open(dir.path()).0;
    storage.set_programs(&[program("hkcu:a"), program("hkcu:b")]).unwrap();
    let measured = Program { size_kb: Some(7), ..program("hkcu:a") };
    storage.set_program(&measured).unwrap();
    storage.set_program(&program("hkcu:unknown")).unwrap();
    assert_eq!(storage.programs(), [measured, program("hkcu:b")]);
}

#[test]
fn a_file_of_version_1_keeps_everything() {
    let dir = TempDir::new().unwrap();
    let old = Connection::open(file(&dir)).unwrap();
    old.execute_batch(
        "CREATE TABLE programs (id TEXT PRIMARY KEY, data TEXT NOT NULL);
         CREATE TABLE icons (id TEXT PRIMARY KEY, source TEXT NOT NULL, png BLOB NOT NULL, plate TEXT NOT NULL);
         CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         INSERT INTO settings VALUES ('color', '\"teal\"');
         PRAGMA user_version = 1;",
    )
    .unwrap();
    drop(old);
    let (storage, origin) = Storage::open(dir.path());
    assert_eq!(origin, Origin::Existing);
    assert_eq!((storage.settings().color.as_str(), storage.settings().ai), ("teal", None));
    storage.save_run(&run(7)).unwrap();
    drop(storage);
    let (storage, origin) = Storage::open(dir.path());
    assert_eq!(origin, Origin::Existing);
    assert_eq!(storage.runs(), [run(7)]);
    assert_eq!(storage.settings().color, "teal");
}

#[test]
fn runs_come_newest_first_and_are_replaced_by_id() {
    let dir = TempDir::new().unwrap();
    let (storage, _) = Storage::open(dir.path());
    storage.save_run(&run(1)).unwrap();
    storage.save_run(&run(2)).unwrap();
    let mut changed = run(1);
    changed.phase = RunPhase::Done;
    storage.save_run(&changed).unwrap();
    assert_eq!(storage.runs(), [run(2), changed]);
}

fn run(id: i64) -> Run {
    Run { id, at: "2026-12-23T18:00:00".into(), ..Run::new(id, RunKind::Remove, Vec::new()) }
}
