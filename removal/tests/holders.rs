//! Who has files of a program loaded. Children of the test load one, so that somebody does.
use janitor_removal::holders::{folders, holders};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::LoadLibraryW;

const HOLD: &str = "JANITOR_TEST_HOLD";

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(command: &mut Command) -> Running {
    Running(command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap())
}

/// Only does something as a child of the other tests.
#[test]
fn child_that_holds() {
    let Some(file) = std::env::var_os(HOLD) else { return };
    // SAFETY: a copy of a file of Windows.
    unsafe { LoadLibraryW(&HSTRING::from(file.as_os_str())) }.unwrap();
    std::thread::sleep(Duration::from_secs(60));
}

fn myself(file: &Path) -> Running {
    start(Command::new(std::env::current_exe().unwrap()).args(["--exact", "child_that_holds"]).env(HOLD, file))
}

fn own_name() -> String {
    std::env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().into_owned()
}

fn wait_for(folder: &[String], others: &[String], names: &[&str]) {
    let start = Instant::now();
    loop {
        let found = holders(folder, others);
        if found == names {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "{found:?} instead of {names:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A folder without links and short names in it.
fn folder(parent: &Path, name: &str) -> String {
    let path = parent.join(name);
    std::fs::create_dir_all(&path).unwrap();
    path.canonicalize().unwrap().to_str().unwrap().trim_start_matches(r"\\?\").to_string()
}

#[test]
fn names_who_uses_a_file_and_forgets_it_afterwards() {
    let temp = tempfile::tempdir().unwrap();
    let (used, other) = ([folder(temp.path(), "north-wind")], [folder(temp.path(), "north-window")]);
    let file = Path::new(&used[0]).join("hook.dll");
    std::fs::copy(r"C:\Windows\System32\version.dll", &file).unwrap();

    wait_for(&used, &[], &[]);
    let child = myself(&file);
    wait_for(&used, &[], &[&own_name()]);
    assert_eq!(holders(&other, &[]), Vec::<String>::new(), "a name that only begins the same is another folder");
    assert_eq!(holders(&[], &[]), Vec::<String>::new());
    drop(child);
    wait_for(&used, &[], &[]);
}

#[test]
fn a_game_in_the_folder_of_its_launcher_is_another_program() {
    let temp = tempfile::tempdir().unwrap();
    let (launcher, game) = ([folder(temp.path(), "launcher")], [folder(temp.path(), r"launcher\game")]);
    let file = Path::new(&game[0]).join("game.exe");
    std::fs::copy(r"C:\Windows\System32\PING.EXE", &file).unwrap();
    let _game = start(Command::new(&file).args(["-n", "60", "127.0.0.1"]));
    wait_for(&launcher, &[], &["game"]);
    assert_eq!(holders(&launcher, &game), Vec::<String>::new());
    assert_eq!(holders(&game, &launcher), ["game"], "the folder around it takes nothing away");
    assert_eq!(holders(&game, &game), ["game"], "neither does a second entry for the same folder");
}

#[test]
fn never_names_janitor_or_a_part_of_windows() {
    let temp = tempfile::tempdir().unwrap();
    let used = [folder(temp.path(), "north-wind")];
    let file = Path::new(&used[0]).join("hook.dll");
    std::fs::copy(r"C:\Windows\System32\version.dll", &file).unwrap();
    // SAFETY: a copy of a file of Windows.
    let own = unsafe { LoadLibraryW(&HSTRING::from(file.as_os_str())) }.unwrap();
    assert_eq!(holders(&used, &[]), Vec::<String>::new());

    let ready = Path::new(&used[0]).join("ready");
    let script = format!(
        "Add-Type -Name L -Namespace T -MemberDefinition '[DllImport(\"kernel32\", CharSet = CharSet.Unicode)] public static extern IntPtr LoadLibraryW(string f);'; \
         if ([T.L]::LoadLibraryW('{}') -ne 0) {{ [IO.File]::WriteAllText('{}', '') }}; Start-Sleep 60",
        file.display(),
        ready.display()
    );
    let shell = start(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]));
    let start = Instant::now();
    while !ready.exists() {
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(holders(&used, &[]), Vec::<String>::new(), "nobody can close Windows");
    drop(shell);
    // SAFETY: loaded above and used by nobody. Otherwise the folder could not be deleted.
    unsafe { FreeLibrary(own) }.unwrap();
}

#[test]
fn finds_the_folder_and_what_the_program_keeps_for_everybody() {
    let temp = tempfile::tempdir().unwrap();
    for name in ["obs-studio-hook", "OBS-Studio", "obs-studios", "obs", "other"] {
        std::fs::create_dir(temp.path().join(name)).unwrap();
    }
    std::fs::write(temp.path().join("obs-studio.txt"), "").unwrap();
    let shared = temp.path().to_str().unwrap();
    let names = |location: Option<&str>, command: Option<&str>| {
        let mut list: Vec<String> = folders(location, command, shared).iter().map(|f| f.replace(shared, "*")).collect();
        list.sort();
        list
    };
    let all = [r"*\OBS-Studio", r"*\obs-studio-hook", r"C:\Program Files\obs-studio"];
    assert_eq!(names(Some(r"C:\Program Files\obs-studio"), None), all);
    assert_eq!(names(None, Some(r#""C:\Program Files\obs-studio\uninstall.exe" /S"#)), all, "OBS does not say where it is");
    for nowhere in [r"MsiExec.exe /X{0}", r"C:\Windows\System32\msiexec.exe /X{0}", r"C:\Program Files\uninstall.exe", r"C:\u.exe"] {
        assert_eq!(names(None, Some(nowhere)), Vec::<String>::new(), "{nowhere}");
    }
    assert_eq!(names(Some(r"C:\Windows"), None), Vec::<String>::new());
    assert_eq!(names(None, None), Vec::<String>::new());
}
