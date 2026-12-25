#![allow(dead_code)]
use janitor_core::model::{Group, Kind, Program, ProgramId, Removal, Root};
use janitor_core::registry::{Branch, Roots};

use janitor_safety::backup::Backups;
use janitor_safety::guard::Protected;
use janitor_safety::search::Places;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use tempfile::TempDir;
use windows_registry::{Key, CURRENT_USER};

const BASE: &str = r"Software\JanitorTest";
static NEXT: AtomicU32 = AtomicU32::new(0);

/// A key of our own under HKCU. Dropping removes only it.
pub struct TestKey {
    pub path: String,
}

impl TestKey {
    pub fn new() -> Self {
        let path = format!(r"{BASE}\safety-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        CURRENT_USER.create(&path).unwrap();
        Self { path }
    }

    pub fn branch(&self, name: &str) -> Branch {
        Branch { machine: false, path: format!(r"{}\{name}", self.path) }
    }

    pub fn create(&self, name: &str) -> Key {
        CURRENT_USER.create(format!(r"{}\{name}", self.path)).unwrap()
    }

    pub fn exists(&self, name: &str) -> bool {
        CURRENT_USER.open(format!(r"{}\{name}", self.path)).is_ok()
    }
}

impl Drop for TestKey {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.path);
    }
}

/// A whole account in a temp folder and one test key.
pub struct World {
    pub temp: TempDir,
    pub base: PathBuf,
    pub key: TestKey,
}

impl World {
    pub fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(temp.path()).unwrap();
        let base = PathBuf::from(real.to_str().unwrap().trim_start_matches(r"\\?\"));
        for folder in ["Local", "Roaming", "LocalLow", r"Local\Packages", "Documents", "Programs", "Menu", "Machine"] {
            std::fs::create_dir_all(base.join(folder)).unwrap();
        }
        let key = TestKey::new();
        for name in ["hklm64", "hklm32", "hkcu", "Software"] {
            key.create(name);
        }
        Self { temp, base, key }
    }

    pub fn protected(&self) -> Protected {
        let at = |name: &str| self.base.join(name).to_str().unwrap().to_string();
        Protected {
            folders: vec![at("Local"), at("Roaming"), at("LocalLow"), at(r"Local\Packages"), at("Programs"), at("Menu"), at("Machine"), at(r"Local\Microsoft")],
            trees: vec![at("Documents")],
        }
    }

    pub fn places(&self) -> Places {
        Places {
            local: self.base.join("Local"),
            roaming: self.base.join("Roaming"),
            local_low: self.base.join("LocalLow"),
            packages: self.base.join(r"Local\Packages"),
            software: format!(r"{}\Software", self.key.path),
            runs: vec![self.key.branch("Run")],
            menus: vec![self.base.join("Menu")],
            shared_files: self.key.branch("SharedDLLs"),
            programs: vec![self.base.join("Programs"), self.base.join("Machine")],
            common: vec![self.base.join(r"Programs\Common Files")],
            machine: vec![self.base.join("Machine")],
            protected: self.protected(),
        }
    }

    pub fn roots(&self) -> Roots {
        Roots { hklm64: self.key.branch("hklm64"), hklm32: self.key.branch("hklm32"), hkcu: self.key.branch("hkcu") }
    }

    pub fn folder(&self) -> PathBuf {
        self.base.join("backups")
    }

    pub fn backups(&self) -> Backups {
        Backups::new(self.folder(), self.places(), self.roots())
    }

    pub fn write(&self, path: &str, text: &str) -> PathBuf {
        let path = self.base.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    pub fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.base.join(path)).unwrap()
    }

    pub fn exists(&self, path: &str) -> bool {
        std::fs::symlink_metadata(self.base.join(path)).is_ok()
    }

    /// A program with an uninstall entry.
    pub fn install(&self, id: &str, name: &str) -> Program {
        let program = Program { name: name.into(), ..program(id) };
        let branch = match program.id.root {
            Root::Hklm64 => "hklm64",
            Root::Hklm32 => "hklm32",
            Root::Hkcu => "hkcu",
            Root::Store => return program,
        };
        let key = self.key.create(&format!(r"{branch}\{}", program.id.name));
        key.set_string("DisplayName", name).unwrap();
        key.set_string("UninstallString", r"C:\Probe\un.exe").unwrap();
        program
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

pub fn junction(link: &Path, target: &Path) {
    let done = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(target).output().unwrap();
    assert!(done.status.success(), "{done:?}");
}

pub fn read_only(path: &Path, on: bool) {
    let mut rights = std::fs::metadata(path).unwrap().permissions();
    rights.set_readonly(on);
    std::fs::set_permissions(path, rights).unwrap();
}

pub fn shortcut(link: &Path, target: &str) {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    // SAFETY: COM is ready on this thread, and nothing leaves the function.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let new: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        new.SetPath(&HSTRING::from(target)).unwrap();
        new.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(link), true).unwrap();
    }
}

/// A real program that runs until it is dropped. It only talks to this PC.
pub struct Running(std::process::Child);

impl Running {
    pub fn new(file: &Path) -> Self {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::copy(r"C:\Windows\System32\PING.EXE", file).unwrap();
        let mut child = std::process::Command::new(file);
        let child = child.args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));
        let mut running = Self(child);
        assert!(running.0.try_wait().unwrap().is_none(), "it runs");
        running
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
