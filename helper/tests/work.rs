//! Which uninstallers the helper starts itself. Nothing is started here.

use janitor_core::model::{Group, Kind, Program, Removal};
use janitor_helper::order::Refusal;
use janitor_helper::trust;
use janitor_helper::work::{command, window, winget_file};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn program(id: &str, line: &str) -> Program {
    Program {
        id: id.parse().unwrap(),
        name: "P".into(),
        version: None,
        publisher: None,
        size_kb: None,
        size_measured: false,
        installed: None,
        location: None,
        command: Some(line.into()),
        quiet_command: None,
        icon_source: None,
        kind: Kind::Other,
        group: Group::Apps,
        removal: Removal::OwnWindow,
    }
}

fn takes(p: &Program) -> bool {
    match command(p) {
        Ok(_) => true,
        Err(Refusal::NotMine(_)) => false,
        Err(e) => panic!("{e:?}"),
    }
}

/// One that Windows Installer has for the whole PC, if there is any here.
fn installed_package() -> Option<Program> {
    use janitor_core::merge::{scan, Context};
    scan(&Context::system()).programs.into_iter().find(|p| p.id.to_string().starts_with("hklm") && p.kind == Kind::Msi && takes(p))
}

#[test]
fn packages_of_windows_installer_only_if_they_belong_to_the_whole_pc() {
    // Nobody knows this one, so an account could register its own under the same number.
    assert!(!takes(&program("hklm64:P", "MsiExec.exe /X{12345678-1234-1234-1234-123456789012}")));
    let Some(p) = installed_package() else { return };
    let c = command(&p).unwrap();
    assert!(c.file.to_lowercase().ends_with(r"\system32\msiexec.exe"));
    assert!(c.arguments.starts_with("/x {") && c.arguments.ends_with("} /qn /norestart"), "{}", c.arguments);
    let w = window(&p).unwrap();
    assert!(c.hidden && !w.hidden && w.file == c.file);
    assert!(w.arguments.starts_with("/x {") && w.arguments.ends_with('}'), "{}", w.arguments);
}

/// The window comes from another command, and that one is looked at just the same.
#[test]
fn a_window_is_opened_only_if_nobody_else_can_change_it() {
    let line = |file: &Path, rest: &str| format!("\"{}\" {rest}", file.display());
    let exe = find(Path::new(&std::env::var("ProgramFiles").unwrap()), "exe", 3).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let own = folder.path().join("un.exe");
    std::fs::write(&own, "x").unwrap();
    let with = |id: &str, command: String| Program { quiet_command: Some(line(&exe, "/quiet")), ..program(id, &command) };
    let opened = window(&with("hklm64:P", line(&exe, "/x"))).unwrap();
    assert!(!opened.hidden && opened.arguments == "/x");
    for no in [
        with("hkcu:P", line(&exe, "/x")),
        with("hklm64:P", line(&own, "/x")),
        with("hklm64:P", line(&exe, &format!("/x \"{}\"", own.display()))),
        with("hklm64:P", r"C:\Windows\System32\cmd.exe /c x".into()),
        // It has a window anyway, or there is only the silent one.
        program("hklm64:P", &line(&exe, "/x")),
        with("hklm64:P", line(&exe, "/quiet")),
    ] {
        assert!(matches!(window(&no), Err(Refusal::NotMine(_))), "{:?}", no.command);
    }
}

/// Windows opens them with cmd.exe, and that runs what the account has set for it.
#[test]
fn only_programs_and_no_scripts() {
    let root = std::env::var("ProgramFiles").unwrap();
    // Any file there that only administrators can change will do.
    let safe = |ending: &str| find(Path::new(&root), ending, 3);
    if let Some(script) = safe("bat").or_else(|| safe("cmd")) {
        assert!(!takes(&program("hklm64:P", &format!("\"{}\"", script.display()))), "{}", script.display());
    }
    let exe = safe("exe").unwrap();
    assert!(takes(&program("hklm64:P", &format!("\"{}\"", exe.display()))), "{}", exe.display());
}

fn find(folder: &Path, ending: &str, deep: u32) -> Option<PathBuf> {
    let entries: Vec<_> = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).collect();
    let fits = |p: &&PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) && trust::hold(p).is_ok();
    entries.iter().find(fits).cloned().or_else(|| {
        entries.iter().filter(|p| deep > 0 && p.is_dir()).find_map(|p| find(p, ending, deep - 1))
    })
}

#[test]
fn what_anybody_may_change_stays_with_the_app() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("uninstall.exe");
    std::fs::write(&file, "x").unwrap();
    assert!(!takes(&program("hklm64:P", &format!("\"{}\"", file.display()))));
}

/// The file belongs to Windows, but what it would run does not.
#[test]
fn a_tool_that_runs_something_else_stays_with_the_app() {
    for line in [
        r#""C:\Windows\System32\cmd.exe" /c C:\Users\Public\x.bat"#,
        r#"C:\Windows\System32\rundll32.exe C:\Users\Public\x.dll,Uninstall"#,
        r#""C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe" -Command x"#,
        "cmd.exe /c x",
    ] {
        assert!(!takes(&program("hklm64:P", line)), "{line}");
    }
}

#[test]
fn only_programs_of_the_whole_pc() {
    let line = "MsiExec.exe /X{12345678-1234-1234-1234-123456789012}";
    assert!(!takes(&program("hkcu:P", line)));
    let mut entry = program("hklm64:P", line);
    entry.removal = Removal::EntryOnly;
    assert!(!takes(&entry));
    let mut steam = program("hklm64:Steam App 1", line);
    steam.kind = Kind::Steam;
    assert!(!takes(&steam));
}

#[test]
fn paths_in_the_arguments_count_too() {
    use janitor_helper::work::arguments_are_safe;
    for fine in ["", "/S", "-runfromtemp -l0x0409", r#"/log "C:\Windows\System32\msiexec.exe""#, "/D=1:2"] {
        assert!(arguments_are_safe(fine), "{fine}");
    }
    let own = tempfile::NamedTempFile::new().unwrap();
    for bad in [format!("/x \"{}\"", own.path().display()), format!("/x={}", own.path().display()), r"\\server\share\x".into()] {
        assert!(!arguments_are_safe(&bad), "{bad}");
    }
}

/// Not the link in the profile, that one anybody may change.
#[test]
fn winget_comes_from_the_protected_folder() {
    let Some(file) = winget_file() else { return };
    let text = file.to_string_lossy().to_lowercase();
    assert!(text.contains(r"\windowsapps\microsoft.desktopappinstaller_") && text.ends_with(r"\winget.exe"), "{text}");
    assert!(!text.contains(r"\appdata\"));
}

#[test]
fn chocolatey_only_runs_where_no_normal_account_can_change_it() {
    use janitor_helper::order::{Because, Chore};
    use janitor_helper::work::{choco_line, parts_are_safe};
    let folder = tempfile::tempdir().unwrap();
    let why = || choco_line(folder.path(), Chore::Install, "git").unwrap_err();
    assert_eq!(why(), Refusal::NotMine(Because::NoChoco));
    // This account made the file, so it could also swap it.
    std::fs::write(folder.path().join("choco.exe"), "x").unwrap();
    assert_eq!(why(), Refusal::NotMine(Because::File));
    assert_eq!(choco_line(folder.path(), Chore::Install, "-y").unwrap_err(), Refusal::Invalid);
    // Chocolatey runs scripts and programs out of these. Whoever made one of them before it came still owns it.
    for part in ["hooks", "tools", "bin", "lib"] {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(parts_are_safe(folder.path()), Ok(()));
        std::fs::create_dir(folder.path().join("logs")).unwrap();
        assert_eq!(parts_are_safe(folder.path()), Ok(()));
        std::fs::create_dir(folder.path().join(part)).unwrap();
        assert_eq!(parts_are_safe(folder.path()), Err(Refusal::NotMine(Because::File)), "{part}");
    }
    // Windows has a file that nobody can change, in a folder like that. Its name is another one.
    let line = choco_line(std::path::Path::new(r"C:\Windows\System32"), Chore::Install, "git");
    assert_eq!(line.unwrap_err(), Refusal::NotMine(Because::NoChoco));
}

#[test]
fn winget_stays_with_the_whole_pc_and_never_asks() {
    use janitor_core::run::RunKind;
    use janitor_helper::work::{winget_line, winget_removal};
    for (kind, verb) in [(RunKind::Update, "upgrade"), (RunKind::Install, "install")] {
        let line = winget_line(kind, "Git.Git").unwrap();
        assert!(line.starts_with(&format!("{verb} --id Git.Git --exact --source winget --silent")), "{line}");
        assert!(line.contains("--scope machine") && line.contains("--disable-interactivity"), "{line}");
        assert_eq!(winget_line(kind, "--all"), None);
        assert_eq!(winget_line(kind, "store:9NBLGGH4NNS1"), None);
    }
    assert_eq!(
        winget_removal("A\" --all \"B"),
        r#"uninstall --product-code "A --all B" --scope machine --silent --disable-interactivity --accept-source-agreements"#
    );
}

#[test]
fn winget_puts_nothing_where_the_account_wants_it() {
    use janitor_helper::work::settings_are_safe;
    for fine in ["", "{}", r#"{ "visual": { "progressBar": "accent" } }"#] {
        assert!(settings_are_safe(fine), "{fine}");
    }
    for bad in [
        r#"{"installBehavior":{"portablePackageMachineRoot":"C:/x"}}"#,
        r#"{"installBehavior":{"defaultInstallRoot":"C:/x"}}"#,
        r#"{"installBehavior":{"defaultInstallR\u006fot":"C:/x"}}"#,
    ] {
        assert!(!settings_are_safe(bad), "{bad}");
    }
}

/// Only folders that nobody uses any more.
#[test]
fn old_folders_are_swept_up() {
    use janitor_helper::place::sweep;
    let folder = tempfile::tempdir().unwrap();
    let old = folder.path().join("old");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(old.join("a"), "x").unwrap();
    sweep(folder.path(), Duration::from_secs(60));
    assert!(old.exists());
    sweep(folder.path(), Duration::ZERO);
    assert!(!old.exists() && folder.path().exists());
}

/// Some installers pass the path of their temp folder on without quotes. That of Java removed the old version and
/// then found nothing to install.
#[test]
fn the_temp_folder_has_no_space_in_its_path() {
    use janitor_helper::place::without_spaces;
    let folder = tempfile::tempdir().unwrap();
    let (real, plain) = (folder.path().join("Program Files").join("Temp"), folder.path().join("none here"));
    std::fs::create_dir_all(&real).unwrap();
    let short = without_spaces(&real);
    std::fs::write(short.join("a.txt"), "x").unwrap();
    assert!(!short.display().to_string().contains(' ') && real.join("a.txt").exists(), "{short:?}");
    assert_eq!(without_spaces(&plain), plain);
}

/// What the account has set for itself does not reach a program with administrator rights.
#[test]
fn variables_of_the_account_stay_out() {
    std::env::set_var("COR_PROFILER_PATH", r"C:\Users\Public\x.dll");
    let all = janitor_helper::place::variables().unwrap();
    let has = |name: &str| all.iter().filter(|(n, _)| n.eq_ignore_ascii_case(name)).count();
    assert_eq!(has("COR_PROFILER_PATH"), 0);
    for name in ["SystemRoot", "Path", "ProgramData", "USERPROFILE", "LOCALAPPDATA"] {
        assert_eq!(has(name), 1, "{name}");
    }
}
