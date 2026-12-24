mod common;
use common::*;
use janitor_core::registry::Branch;
use janitor_safety::tree::{self, Error, Node, Tree, Value};

fn value(name: &str, kind: u32, data: &[u8]) -> Value {
    Value { name: name.into(), kind, data: data.into() }
}

/// Every type Windows knows, and what careless installers write.
fn difficult() -> Tree {
    let mut values: Vec<Value> = (0..=11).filter(|k| *k != 6).map(|k| value(&format!("type {k}"), k, b"\x01\x02\x03\x04")).collect();
    values.extend([
        value("", 1, b"d\0e\0f\0\0\0"),
        value("empty none", 0, b""),
        value("empty text", 1, b""),
        value("odd text", 1, b"a\0b"),
        value("one byte", 2, b"a"),
        value("unterminated", 1, b"a\0b\0"),
        value("list without end", 7, b"a\0\0\0b\0"),
        value("text after the end", 1, b"a\0\0\0b\0\0\0"),
        value("broken surrogate", 1, b"\x00\xd8\0\0"),
        value("short number", 4, b"\x01"),
        value("unknown type", 0xDEAD_BEEF, b"\0\xff\0"),
        value("large", 3, &vec![7; 200_000]),
        value(r"back\slash", 4, &[1, 0, 0, 0]),
        value("Ünïcödé 名", 1, b"x\0\0\0"),
    ]);
    values.sort_by(|a, b| a.name.cmp(&b.name));
    Tree {
        nodes: vec![
            Node { path: String::new(), values },
            Node { path: "Empty".into(), values: vec![] },
            Node { path: "Sub".into(), values: vec![value("n", 11, &[9; 8])] },
            Node { path: r"Sub\Deep/er".into(), values: vec![value("", 3, b"")] },
        ],
    }
}

#[test]
fn every_type_survives_the_round_trip() {
    let key = TestKey::new();
    let tree = difficult();
    tree::write(&key.branch("a"), &tree).unwrap();
    let read = tree::read(&key.branch("a")).unwrap();
    assert_eq!(read, tree);
    let text = serde_json::to_string(&read).unwrap();
    let back: Tree = serde_json::from_str(&text).unwrap();
    assert_eq!(back, tree);
    tree::write(&key.branch("b"), &back).unwrap();
    assert_eq!(tree::read(&key.branch("b")).unwrap(), tree);
}

#[test]
fn an_existing_key_is_never_overwritten() {
    let key = TestKey::new();
    key.create("a").set_string("mine", "x").unwrap();
    assert!(matches!(tree::write(&key.branch("a"), &difficult()), Err(Error::Exists)));
    assert_eq!(tree::read(&key.branch("a")).unwrap().nodes[0].values.len(), 1);
}

#[test]
fn only_the_expected_tree_is_deleted() {
    let key = TestKey::new();
    tree::write(&key.branch("a"), &difficult()).unwrap();
    key.create("ab").set_string("mine", "x").unwrap();
    let expected = tree::read(&key.branch("a")).unwrap();

    key.create(r"a\Sub").set_u32("new", 1).unwrap();
    assert!(matches!(tree::delete(&key.branch("a"), &expected), Err(Error::Changed)));
    key.create(r"a\Sub").remove_value("new").unwrap();
    key.create(r"a\Sub\New");
    assert!(matches!(tree::delete(&key.branch("a"), &expected), Err(Error::Changed)));
    key.create(r"a\Sub").remove_tree("New").unwrap();

    tree::delete(&key.branch("a"), &expected).unwrap();
    assert!(!key.exists("a"));
    assert!(key.exists("ab"));
    assert!(matches!(tree::read(&key.branch("a")), Err(Error::Missing)));
}

#[test]
fn careless_paths_are_refused() {
    let nothing = Tree { nodes: vec![] };
    for path in ["", "Software", r"Software\", r"Software\\x", r"\Software\x", "Software\\JanitorTest\\a\0b"] {
        let branch = Branch { machine: false, path: path.into() };
        assert!(matches!(tree::delete(&branch, &nothing), Err(Error::Path)), "{path:?}");
        assert!(matches!(tree::write(&branch, &nothing), Err(Error::Path)), "{path:?}");
    }
    let key = TestKey::new();
    let sly = Tree { nodes: vec![Node { path: String::new(), values: vec![] }, Node { path: r"a\\b".into(), values: vec![] }] };
    assert!(tree::write(&key.branch("a"), &sly).is_err());
    assert!(!key.exists("a"));
}

/// Machine wide keys are readable without admin rights.
#[test]
fn machine_keys_can_be_read() {
    let branch = Branch { machine: true, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall".into() };
    let names = tree::children(&branch).unwrap();
    let one = Branch { machine: true, path: format!(r"{}\{}", branch.path, names[0]) };
    assert!(!tree::read(&one).unwrap().nodes.is_empty());
}

/// `HKCU\Software\Classes` is a link into another hive.
#[test]
fn a_link_is_refused() {
    let branch = Branch { machine: false, path: r"Software\Classes".into() };
    assert!(matches!(tree::read(&branch), Err(Error::Link)));
}

/// Only reads. Settings are searched directly below `Software`, but the key itself is never read or changed as a whole.
#[test]
fn names_in_a_main_key_can_be_listed() {
    let branch = |path: &str| Branch { machine: false, path: path.into() };
    let names = tree::children(&branch("Software")).unwrap();
    assert!(names.iter().any(|n| n.eq_ignore_ascii_case("Microsoft")));
    assert!(matches!(tree::read(&branch("Software")), Err(Error::Path)));
    for path in ["", r"Software\", r"\Software"] {
        assert!(matches!(tree::children(&branch(path)), Err(Error::Path)), "{path:?}");
    }
}
