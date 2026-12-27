//! Where a package manager lies on this PC. Only looks for files, starts nothing.

use super::Manager;
use janitor_core::environment::{expand, winget};
use std::path::{Path, PathBuf};
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

/// The folders of this account and of Windows, and the search path.
#[derive(Debug, Clone, Default)]
pub struct Spots {
    pub home: PathBuf,
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub programs: PathBuf,
    /// For all accounts.
    pub data: PathBuf,
    pub windows: PathBuf,
    pub path: Vec<PathBuf>,
    /// Folders that a variable names, such as `SCOOP`.
    pub named: Vec<(String, PathBuf)>,
    /// The Linux inside of Windows, if there is one.
    pub linux: Option<String>,
}

/// Variables with which a manager says where it is.
const NAMED: [&str; 6] = ["SCOOP", "CARGO_HOME", "BUN_INSTALL", "PNPM_HOME", "VCPKG_ROOT", "VCPKG_INSTALLATION_ROOT"];
const MACHINE: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
const ACCOUNT: &str = "Environment";

impl Spots {
    pub fn system() -> Option<Self> {
        let folder = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute());
        Some(Self {
            home: folder("USERPROFILE")?,
            local: folder("LOCALAPPDATA")?,
            roaming: folder("APPDATA")?,
            programs: folder("ProgramFiles")?,
            data: folder("ProgramData")?,
            windows: folder("SystemRoot")?,
            path: std::env::var_os("PATH").map(|p| std::env::split_paths(&p).filter(|p| p.is_absolute()).collect()).unwrap_or_default(),
            named: NAMED.iter().filter_map(|n| Some((n.to_string(), folder(n)?))).collect(),
            linux: super::linux::system(),
        })
    }

    pub fn named(&self, name: &str) -> Option<&Path> {
        self.named.iter().find(|(n, _)| n == name).map(|(_, p)| p.as_path())
    }

    /// The first of these files in one of these folders, then in the search path.
    fn command(&self, files: &[&str], folders: &[PathBuf]) -> Option<PathBuf> {
        let first = folders.iter().chain(&self.path).flat_map(|folder| files.iter().map(move |f| folder.join(f)));
        first.into_iter().find(|f| is_program(f))
    }
}

/// Windows puts empty files with the names of apps into the search path. The one for Python is there without Python
/// and only leads to the Store.
fn is_program(file: &Path) -> bool {
    std::fs::symlink_metadata(file).is_ok_and(|m| !m.is_dir() && (m.len() > 0 || !is_python(file)))
}

fn is_python(file: &Path) -> bool {
    file.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("python"))
}

/// Folders in `parent` whose name begins like this, the highest version first.
fn versions(parent: &Path, start: &str) -> Vec<PathBuf> {
    let number = |p: &PathBuf| {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        name.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<u64>().ok()).collect::<Vec<_>>()
    };
    let named = |p: &PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with(&start.to_lowercase()));
    let mut all: Vec<_> = parent.read_dir().into_iter().flatten().flatten().map(|e| e.path()).filter(named).collect();
    all.sort_by_key(|p| std::cmp::Reverse(number(p)));
    all
}

/// The program to start for this manager. Those in Linux are asked for elsewhere.
pub fn find(manager: Manager, spots: &Spots) -> Option<PathBuf> {
    let (home, local, programs) = (&spots.home, &spots.local, &spots.programs);
    let links = local.join(r"Microsoft\WinGet\Links");
    let own = |name: &str, folder: &str| spots.named(name).map(|p| p.join(folder));
    match manager {
        Manager::Npm => spots.command(&["npm.cmd"], &[programs.join("nodejs")]),
        Manager::Pnpm => {
            let folders: Vec<_> = spots.named("PNPM_HOME").map(Path::to_path_buf).into_iter().chain([local.join("pnpm"), links]).collect();
            spots.command(&["pnpm.exe", "pnpm.cmd"], &folders)
        }
        Manager::Bun => {
            let folders: Vec<_> = own("BUN_INSTALL", "bin").into_iter().chain([home.join(r".bun\bin"), links]).collect();
            spots.command(&["bun.exe", "bun.cmd"], &folders)
        }
        Manager::Pip => spots.command(&["python.exe"], &[]).or_else(|| {
            let mut folders = versions(&local.join(r"Programs\Python"), "Python3");
            folders.extend(versions(programs, "Python3"));
            // The one from the Store has a folder of its own there once it is installed.
            folders.extend(versions(&local.join(r"Microsoft\WindowsApps"), "PythonSoftwareFoundation.Python.3"));
            folders.into_iter().map(|f| f.join("python.exe")).find(|f| std::fs::symlink_metadata(f).is_ok())
        }),
        Manager::Uv => spots.command(&["uv.exe"], &[home.join(r".local\bin"), links]),
        // Without an SDK it can only run programs. The tools need one.
        Manager::Dotnet => {
            let file = spots.command(&["dotnet.exe"], &[programs.join("dotnet")])?;
            let sdk = file.parent()?.join("sdk");
            sdk.read_dir().is_ok_and(|mut all| all.any(|e| e.is_ok_and(|e| e.path().is_dir()))).then_some(file)
        }
        Manager::Cargo => {
            let folders: Vec<_> = own("CARGO_HOME", "bin").into_iter().chain([home.join(r".cargo\bin")]).collect();
            spots.command(&["cargo.exe"], &folders)
        }
        Manager::Ps5 => Some(spots.windows.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")).filter(|f| f.is_file()),
        Manager::Ps7 => {
            let mut folders = versions(&programs.join("PowerShell"), "7");
            folders.push(local.join(r"Microsoft\WindowsApps"));
            spots.command(&["pwsh.exe"], &folders)
        }
        Manager::Vcpkg => {
            let folders: Vec<_> = ["VCPKG_ROOT", "VCPKG_INSTALLATION_ROOT"].iter().filter_map(|n| spots.named(n)).map(Path::to_path_buf).collect();
            spots.command(&["vcpkg.exe"], &folders)
        }
        Manager::Scoop => {
            let root = scoop_root(spots);
            Some(root.join(r"shims\scoop.cmd")).filter(|f| f.is_file())
        }
        Manager::Choco => Some(spots.data.join(r"chocolatey\bin\choco.exe")).filter(|f| f.is_file()),
        Manager::Store => winget().map(PathBuf::from),
        Manager::Brew | Manager::Snap | Manager::Apt => spots.linux.as_ref().map(|_| spots.windows.join(r"System32\wsl.exe")).filter(|f| f.is_file()),
        Manager::Wsl => Some(spots.windows.join(r"System32\wsl.exe")).filter(|f| f.is_file()),
    }
}

/// Cargo builds each program on this PC, and for the last step it needs the tools of Visual Studio.
pub fn has_linker(spots: &Spots) -> bool {
    let inside = |folder: PathBuf| folder.read_dir().into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    // Most versions still install into the folder for old programs.
    let roots = ["Program Files (x86)", "Program Files"].iter().filter_map(|n| Some(spots.programs.parent()?.join(n)));
    let editions = roots.flat_map(|r| inside(r.join("Microsoft Visual Studio"))).flat_map(&inside);
    let tools = editions.flat_map(|e| inside(e.join(r"VC\Tools\MSVC")));
    tools.flat_map(|t| inside(t.join("bin"))).flat_map(&inside).any(|t| t.join("link.exe").is_file())
}

pub fn scoop_root(spots: &Spots) -> PathBuf {
    spots.named("SCOOP").map_or_else(|| spots.home.join("scoop"), Path::to_path_buf)
}

/// Windows tells a running program nothing about a new search path. What was installed since Janitor was opened would
/// stay unknown until it is opened again.
pub fn freshen() {
    let read = |key: windows_registry::Result<windows_registry::Key>, name: &str| {
        key.and_then(|k| k.get_string(name)).ok().map(|v| expand(&v)).filter(|v| !v.trim().is_empty())
    };
    let own = std::env::var("PATH").unwrap_or_default();
    let new = join(&own, &[read(LOCAL_MACHINE.open(MACHINE), "Path"), read(CURRENT_USER.open(ACCOUNT), "Path")]);
    // SAFETY: on Windows the system itself guards these variables against several threads.
    unsafe {
        if new != own {
            std::env::set_var("PATH", new);
        }
        for name in NAMED {
            if let Some(value) = read(CURRENT_USER.open(ACCOUNT), name).or_else(|| read(LOCAL_MACHINE.open(MACHINE), name)) {
                std::env::set_var(name, value);
            }
        }
    }
}

/// Bun puts its programs into a folder that Windows does not know, and pnpm does nothing without such a folder.
/// It counts for everything that is started from here, and for new windows once the registry has it.
pub fn make_known(folder: &Path) {
    if append(CURRENT_USER, ACCOUNT, folder) == Ok(true) {
        tell_windows();
    }
    let own = std::env::var("PATH").unwrap_or_default();
    // SAFETY: on Windows the system itself guards these variables against several threads.
    unsafe { std::env::set_var("PATH", join(&own, &[Some(folder.display().to_string())])) };
}

/// Adds the folder at the end of the search path of this account, unless it is in there. The rest stays as it is
/// written, with the names of variables in it.
fn append(root: &windows_registry::Key, key: &str, folder: &Path) -> windows_registry::Result<bool> {
    let key = root.create(key)?;
    let before = match key.get_value("Path") {
        Ok(value) => String::try_from(value)?,
        Err(_) => String::new(),
    };
    let folder = folder.display().to_string();
    let plain = |p: &str| expand(p).trim().trim_end_matches('\\').to_lowercase();
    if before.split(';').any(|p| plain(p) == plain(&folder)) {
        return Ok(false);
    }
    let gap = if before.is_empty() || before.ends_with(';') { "" } else { ";" };
    key.set_expand_string("Path", format!("{before}{gap}{folder}"))?;
    Ok(true)
}

/// Open windows such as the Explorer read the search path again, and what is started from there has it.
fn tell_windows() {
    // SAFETY: the text lives until the call returns, and nobody waits longer than a second for a window.
    unsafe {
        let what = w!("Environment");
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.as_ptr() as isize), SMTO_ABORTIFHUNG, 1000, None);
    }
}

/// What there was stays in front, in its order. Nothing twice.
fn join(own: &str, more: &[Option<String>]) -> String {
    let same = |a: &str| a.trim().trim_end_matches('\\').to_lowercase();
    let mut all: Vec<&str> = Vec::new();
    for part in std::iter::once(own).chain(more.iter().flatten().map(String::as_str)).flat_map(|p| p.split(';')) {
        if !part.trim().is_empty() && !all.iter().any(|a| same(a) == same(part)) {
            all.push(part);
        }
    }
    all.join(";")
}

#[cfg(test)]
mod tests {
    use super::*;
    use Manager::*;

    fn pc(files: &[(&str, &str)]) -> (tempfile::TempDir, Spots) {
        let folder = tempfile::tempdir().unwrap();
        let at = |p: &str| folder.path().join(p);
        for (file, text) in files {
            std::fs::create_dir_all(at(file).parent().unwrap()).unwrap();
            std::fs::write(at(file), text).unwrap();
        }
        let spots = Spots {
            home: at("home"), local: at("local"), roaming: at("roaming"), programs: at("programs"), data: at("data"), windows: at("windows"),
            path: vec![at("path"), at(r"local\Microsoft\WindowsApps")],
            ..Default::default()
        };
        (folder, spots)
    }

    #[test]
    fn cargo_needs_the_tools_of_visual_studio() {
        let at = |file: &str| {
            let (folder, mut spots) = pc(&[(file, "x")]);
            spots.programs = folder.path().join("Program Files");
            has_linker(&spots)
        };
        assert!(at(r"Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.1\bin\Hostx64\x64\link.exe"));
        assert!(at(r"Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.50.1\bin\Hostarm64\arm64\link.exe"));
        assert!(!at(r"Program Files\Microsoft Visual Studio\18\Community\Common7\IDE\devenv.exe"));
    }

    #[test]
    fn finds_what_the_search_path_and_the_usual_folders_have() {
        let (folder, mut spots) = pc(&[
            (r"programs\nodejs\npm.cmd", "x"), (r"local\Microsoft\WinGet\Links\bun.exe", "x"), (r"path\uv.exe", "x"), (r"home\.cargo\bin\cargo.exe", "x"),
            (r"programs\PowerShell\7\pwsh.exe", "x"), (r"home\scoop\shims\scoop.cmd", "x"), (r"data\chocolatey\bin\choco.exe", "x"),
            (r"windows\System32\WindowsPowerShell\v1.0\powershell.exe", "x"), (r"else\shims\scoop.cmd", "x"),
        ]);
        let there = |m| find(m, &spots).map(|p| p.strip_prefix(folder.path()).unwrap().to_string_lossy().into_owned());
        assert_eq!(there(Npm).as_deref(), Some(r"programs\nodejs\npm.cmd"));
        assert_eq!(there(Bun).as_deref(), Some(r"local\Microsoft\WinGet\Links\bun.exe"));
        assert_eq!(there(Uv).as_deref(), Some(r"path\uv.exe"));
        assert_eq!(there(Cargo).as_deref(), Some(r"home\.cargo\bin\cargo.exe"));
        assert_eq!(there(Ps7).as_deref(), Some(r"programs\PowerShell\7\pwsh.exe"));
        assert_eq!(there(Choco).as_deref(), Some(r"data\chocolatey\bin\choco.exe"));
        assert_eq!(there(Scoop).as_deref(), Some(r"home\scoop\shims\scoop.cmd"));
        assert!(there(Ps5).is_some());
        for m in [Pnpm, Pip, Dotnet, Vcpkg, Brew, Snap, Apt, Wsl] {
            assert_eq!(there(m), None, "{m:?}");
        }
        spots.named = vec![("SCOOP".into(), folder.path().join("else"))];
        assert_eq!(find(Scoop, &spots), Some(folder.path().join(r"else\shims\scoop.cmd")));
    }

    #[test]
    fn the_placeholder_of_the_store_is_no_python() {
        let placeholder = (r"local\Microsoft\WindowsApps\python.exe", "");
        let (_keep, spots) = pc(&[placeholder]);
        assert_eq!(find(Pip, &spots), None);
        // Once it is really installed there is a folder with its name.
        let store = r"local\Microsoft\WindowsApps\PythonSoftwareFoundation.Python.3.13_qbz5n2kfra8p0\python.exe";
        let (folder, spots) = pc(&[placeholder, (store, "")]);
        assert_eq!(find(Pip, &spots), Some(folder.path().join(store)));
        let (folder, spots) = pc(&[placeholder, (r"local\Programs\Python\Python39\python.exe", "x"), (r"local\Programs\Python\Python314\python.exe", "x")]);
        assert_eq!(find(Pip, &spots), Some(folder.path().join(r"local\Programs\Python\Python314\python.exe")));
        // Others of these empty files are real.
        let (_keep, spots) = pc(&[(r"local\Microsoft\WindowsApps\pwsh.exe", "")]);
        assert!(find(Ps7, &spots).is_some());
    }

    #[test]
    fn dotnet_needs_more_than_what_runs_programs() {
        let (_keep, spots) = pc(&[(r"programs\dotnet\dotnet.exe", "x")]);
        assert_eq!(find(Dotnet, &spots), None);
        let (_keep, spots) = pc(&[(r"programs\dotnet\dotnet.exe", "x"), (r"programs\dotnet\sdk\10.0.100\dotnet.dll", "x")]);
        assert!(find(Dotnet, &spots).is_some());
    }

    #[test]
    fn a_new_folder_comes_after_the_known_ones_and_never_twice() {
        let new = Some(r"C:\Windows;C:\b\;;C:\New".to_string());
        assert_eq!(join(r"C:\A;c:\windows\;C:\B", &[new, None, Some(r"D:\x".into())]), r"C:\A;c:\windows\;C:\B;C:\New;D:\x");
        assert_eq!(join("", &[None]), "");
    }

    /// The names of variables in it stay names, or every folder would be nailed to where it is today.
    #[test]
    fn a_folder_is_added_once_and_the_rest_stays_as_it_was() {
        let at = r"Software\JanitorTest\path";
        let _ = CURRENT_USER.remove_tree(at);
        let folder = Path::new(r"C:\Some where\.bun\bin");
        assert!(append(CURRENT_USER, at, folder).unwrap());
        let key = CURRENT_USER.create(at).unwrap();
        assert_eq!(key.get_string("Path").unwrap(), r"C:\Some where\.bun\bin");
        key.set_expand_string("Path", r"%SystemRoot%\x;D:\Tools").unwrap();
        assert!(append(CURRENT_USER, at, folder).unwrap());
        assert!(!append(CURRENT_USER, at, folder).unwrap());
        assert!(!append(CURRENT_USER, at, &Path::new(&std::env::var("SystemRoot").unwrap()).join("X\\")).unwrap());
        let value = key.get_value("Path").unwrap();
        assert_eq!(value.ty(), windows_registry::Type::ExpandString);
        assert_eq!(String::try_from(value).unwrap(), r"%SystemRoot%\x;D:\Tools;C:\Some where\.bun\bin");
        CURRENT_USER.remove_tree(at).unwrap();
    }

    /// Only reads the real one.
    #[test]
    fn the_search_path_of_windows_is_in_there_afterwards() {
        freshen();
        let all = Spots::system().unwrap().path;
        assert!(all.iter().any(|p| p.join("cmd.exe").is_file()));
    }
}
