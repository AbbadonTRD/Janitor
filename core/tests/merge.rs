mod common;
use common::{program, TestRoots};
use janitor_core::classify::{RealFiles, Rules};
use janitor_core::location::Protected;
use janitor_core::merge::{merge, scan, Context};
use janitor_core::model::{Kind, Program, Removal, Root};

fn version(id: &str, version: &str) -> Program {
    Program { version: Some(version.into()), ..program(id) }
}

fn ids(list: &[Program]) -> Vec<String> {
    list.iter().map(|p| p.id.to_string()).collect()
}

#[test]
fn finds_added_changed_and_removed() {
    let old = [program("hklm64:a"), version("hklm64:b", "6.10.0"), program("hklm64:c")];
    let fresh = vec![program("hklm64:a"), version("hklm64:b", "7.0.0"), program("hklm64:d")];
    let (list, change) = merge(&old, fresh, &[], &[]);
    assert_eq!(ids(&list), ["hklm64:a", "hklm64:b", "hklm64:d"]);
    assert_eq!((ids(&change.added), ids(&change.changed)), (vec!["hklm64:d".into()], vec!["hklm64:b".into()]));
    assert_eq!(change.removed, ["hklm64:c".parse().unwrap()]);
}

#[test]
fn unreadable_root_keeps_its_old_entries() {
    let old = [program("hklm64:a"), program("store:s")];
    let (list, change) = merge(&old, vec![], &[Root::Hklm64, Root::Store], &[]);
    assert_eq!(list.len(), 2);
    assert!(change.removed.is_empty() && change.is_empty());
}

#[test]
fn measured_size_stays_for_the_same_version() {
    let old = [Program { size_kb: Some(500), size_measured: true, ..version("hklm64:a", "1") }];
    let (list, change) = merge(&old, vec![version("hklm64:a", "1")], &[], &[]);
    assert_eq!((list[0].size_kb, list[0].size_measured), (Some(500), true));
    assert!(change.is_empty());
    let (list, change) = merge(&old, vec![version("hklm64:a", "2")], &[], &[]);
    assert_eq!((list[0].size_kb, change.changed.len()), (None, 1));
}

/// A list does not look into the files. Otherwise the word in it would change twice with every reading.
#[test]
fn what_a_file_told_stays_for_the_same_version() {
    let plain = |version_: &str| Program { command: Some(r"C:\P\un.exe".into()), ..version("hklm64:a", version_) };
    let known = [Program { kind: Kind::Nsis, removal: Removal::Silent, ..plain("1") }];
    let (list, change) = merge(&known, vec![plain("1")], &[], &[]);
    assert_eq!(list, known);
    assert!(change.is_empty());
    let moved = Program { command: Some(r"C:\Q\un.exe".into()), ..plain("1") };
    let gone = Program { removal: Removal::EntryOnly, ..plain("1") };
    for other in [plain("2"), moved, gone] {
        let (list, _) = merge(&known, vec![other.clone()], &[], &[]);
        assert_eq!(list, [other]);
    }
}

#[test]
fn scan_reads_and_classifies() {
    let t = TestRoots::new();
    common::app(&t.key(Root::Hkcu, "Probe_is1"));
    let context = Context {
        roots: t.roots.clone(),
        rules: Rules::built_in(),
        protected: Protected::system(),
        files: Box::new(RealFiles),
        steam: None,
    };
    let snapshot = scan(&context);
    assert_eq!(ids(&snapshot.programs), ["hkcu:Probe_is1"]);
    assert!(snapshot.unreadable.is_empty());
}

#[test]
fn locked_key_keeps_its_old_entry() {
    let old = vec![program("hklm64:locked"), program("hklm64:gone")];
    let (list, change) = merge(&old, vec![], &[], &[old[0].id.clone()]);
    assert_eq!(list, [old[0].clone()]);
    assert_eq!(change.removed, [old[1].id.clone()]);
}
