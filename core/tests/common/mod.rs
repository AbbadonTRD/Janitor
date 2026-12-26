#![allow(dead_code)]
use janitor_core::classify::{Drive, Files};
use janitor_core::model::{Group, Kind, Program, ProgramId, RawEntry, Removal, Root};
use janitor_core::registry::{Branch, Roots, Scan};
use std::sync::atomic::{AtomicU32, Ordering};
use windows_registry::{Key, CURRENT_USER};

const BASE: &str = r"Software\JanitorTest";
static NEXT: AtomicU32 = AtomicU32::new(0);

/// Three registry branches of our own under HKCU. Dropping removes only them.
pub struct TestRoots {
    pub roots: Roots,
    path: String,
}

impl TestRoots {
    pub fn new() -> Self {
        let path = format!(r"{BASE}\{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let branch = |name: &str| {
            let path = format!(r"{path}\{name}");
            CURRENT_USER.create(&path).unwrap();
            Branch { machine: false, path }
        };
        let roots = Roots { hklm64: branch("hklm64"), hklm32: branch("hklm32"), hkcu: branch("hkcu") };
        Self { roots, path }
    }

    pub fn key(&self, root: Root, name: &str) -> Key {
        let branch = match root {
            Root::Hklm64 => &self.roots.hklm64,
            Root::Hklm32 => &self.roots.hklm32,
            Root::Hkcu => &self.roots.hkcu,
            Root::Store => panic!("Store apps are not in the registry"),
        };
        CURRENT_USER.create(format!(r"{}\{name}", branch.path)).unwrap()
    }
}

impl Drop for TestRoots {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.path);
    }
}

pub fn app(key: &Key) {
    key.set_string("DisplayName", "Probe").unwrap();
    key.set_string("UninstallString", r"C:\Probe\un.exe").unwrap();
}

pub fn ids(scan: &Scan) -> Vec<String> {
    let mut ids: Vec<_> = scan.entries.iter().map(|e| e.id.to_string()).collect();
    ids.sort();
    ids
}

pub fn only(scan: Scan) -> RawEntry {
    assert_eq!(scan.entries.len(), 1);
    scan.entries.into_iter().next().unwrap()
}

pub fn raw(root: Root, key: &str) -> RawEntry {
    RawEntry {
        id: ProgramId { root, name: key.into() },
        name: "Probe".into(),
        version: None,
        publisher: None,
        size_kb: None,
        installed: None,
        location: None,
        command: None,
        quiet_command: None,
        icon_source: None,
        system_component: false,
        parent: None,
        is_update: false,
        msi: false,
        winget_portable: false,
    }
}

pub fn program(id: &str) -> Program {
    let id: ProgramId = id.parse().unwrap();
    Program {
        name: id.name.clone(),
        id,
        version: None,
        publisher: None,
        size_kb: None,
        size_measured: false,
        installed: None,
        location: None,
        command: None,
        quiet_command: None,
        icon_source: None,
        kind: Kind::Other,
        group: Group::Apps,
        removal: Removal::OwnWindow,
    }
}

/// Files that exist only in the test. Panics when something touches a network path.
#[derive(Default)]
pub struct FakeFiles {
    pub missing: Vec<char>,
    pub network: Vec<char>,
    pub existing: Vec<&'static str>,
    /// Made with NSIS.
    pub nsis: Vec<&'static str>,
    /// There, but no programs.
    pub broken: Vec<&'static str>,
}

impl Files for FakeFiles {
    fn drive(&self, letter: char) -> Drive {
        match letter {
            l if self.missing.contains(&l) => Drive::Missing,
            l if self.network.contains(&l) => Drive::Network,
            _ => Drive::Present,
        }
    }

    fn exists(&self, path: &str) -> bool {
        let network = path.starts_with(r"\\") || self.network.iter().any(|l| path.starts_with(*l));
        assert!(!network, "touched {path}");
        self.existing.iter().any(|e| e.eq_ignore_ascii_case(path))
    }

    fn is_nsis(&self, path: &str) -> bool {
        assert!(self.exists(path), "read {path}");
        self.nsis.contains(&path)
    }

    fn runs(&self, path: &str) -> bool {
        assert!(self.exists(path), "read {path}");
        !self.broken.contains(&path)
    }
}
