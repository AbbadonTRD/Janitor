mod common;
use common::{program, FakeFiles};
use janitor_core::steam::complete;
use std::fs;
use tempfile::TempDir;

/// Two libraries. The first holds manifest 99, the second manifest 10.
fn steam(manifest: &str) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let second = dir.path().join("second");
    fs::create_dir_all(dir.path().join("steamapps")).unwrap();
    fs::create_dir_all(second.join("steamapps")).unwrap();
    let escaped = |p: &std::path::Path| p.display().to_string().replace('\\', r"\\");
    let folders = format!(
        "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
        escaped(dir.path()),
        escaped(&second)
    );
    fs::write(dir.path().join(r"steamapps\libraryfolders.vdf"), folders).unwrap();
    fs::write(dir.path().join(r"steamapps\appmanifest_99.acf"), "").unwrap();
    fs::write(second.join(r"steamapps\appmanifest_10.acf"), manifest).unwrap();
    dir
}

const MANIFEST: &str = "\"AppState\"\n{\n\t\"appid\"\t\t\"10\"\n\t\"name\"\t\t\"A \\\"B\\\"\"\n\t\"installdir\"\t\t\"Probe\"\n\t\"SizeOnDisk\"\t\t\"2097152\"\n}\n";

#[test]
fn only_completes_known_games() {
    let dir = steam(MANIFEST);
    let mut list = vec![program("hklm64:Steam App 10"), program("hklm64:Steam App 77"), program("hklm64:other")];
    complete(&mut list, dir.path(), &FakeFiles::default());
    assert_eq!(list.len(), 3);
    assert_eq!(list[0].size_kb, Some(2048));
    assert!(list[0].location.as_deref().unwrap().ends_with(r"second\steamapps\common\Probe"));
    assert_eq!((list[1].size_kb, list[2].size_kb), (None, None));
}

#[test]
fn broken_manifest_changes_nothing() {
    for broken in ["", "\"AppState\"\n{\n\t\"installdir\"\t\t\"Pro", "\"installdir\" \"..\\\\..\"\n\"SizeOnDisk\" \"-1\""] {
        let dir = steam(broken);
        let mut list = vec![program("hklm64:Steam App 10")];
        let before = list.clone();
        complete(&mut list, dir.path(), &FakeFiles::default());
        assert_eq!(list, before, "{broken}");
    }
}

#[test]
fn library_on_a_missing_or_network_drive_is_skipped() {
    let dir = steam(MANIFEST);
    let letter = dir.path().display().to_string().chars().next().unwrap().to_ascii_uppercase();
    for files in [
        FakeFiles { missing: vec![letter], ..Default::default() },
        FakeFiles { network: vec![letter], ..Default::default() },
    ] {
        let mut list = vec![program("hklm64:Steam App 10")];
        complete(&mut list, dir.path(), &files);
        assert_eq!(list[0].size_kb, None);
    }
}
