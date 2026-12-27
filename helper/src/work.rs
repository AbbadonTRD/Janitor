//! What the helper really does. It looks everything up itself, right before it starts it.

use crate::free::{free, shared_folder};
use crate::order::{program_id, Because, Chore, Keeping, Refusal};
use crate::serve::Work;
use crate::{msi, place, point, screen, trust};
use janitor_core::location::is_inside;
use janitor_core::merge::{scan, Context};
use janitor_core::model::{Program, ProgramId};
use janitor_core::registry::Roots;
use janitor_core::run::{Live, RestorePoint, RunKind};
use janitor_packages::catalog::Scope;
use janitor_packages::managers::ask::call;
use janitor_packages::managers::{act, Manager};
use janitor_packages::run::{arguments, is_id, Package};
use janitor_packages::window::{begun, shown, NOTHING_YET};
use janitor_removal::flow::{Job, State};
use janitor_removal::plan::{by_hand, full_path, needs_administrator, step, Step};
use janitor_removal::process::{Look, StartError, Tree};
use janitor_removal::system::{closely, state, system_folder};
use janitor_safety::backup::Error;
use janitor_safety::cabinet::Cabinet;
use janitor_safety::guard::Held;
use janitor_safety::search::Places;
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Management::Deployment::PackageManager;
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;

const WINGET: &str = "Microsoft.DesktopAppInstaller_8wekyb3d8bbwe";

/// A file that only administrators can change, and what it is told.
#[derive(Debug)]
pub struct Command {
    pub file: String,
    pub arguments: String,
    pub hidden: bool,
    /// Nobody can swap the files while this lives.
    _held: Vec<Held>,
}

fn safe(file: &Path, arguments: String, hidden: bool) -> Result<Command, Refusal> {
    let held = trust::hold(file).map_err(|_| Refusal::NotMine(Because::File))?;
    Ok(Command { file: held.path().to_string_lossy().into_owned(), arguments, hidden, _held: vec![held] })
}

/// How the helper removes a program. `NotMine` for everything the app has to do without these rights.
pub fn command(p: &Program) -> Result<Command, Refusal> {
    checked(p, step(p).map_err(|_| Refusal::NotMine(Because::Entry))?)
}

/// How it removes the same program with the window of its maker, after it did not go without one.
pub fn window(p: &Program) -> Result<Command, Refusal> {
    let first = step(p).map_err(|_| Refusal::NotMine(Because::Entry))?;
    checked(p, by_hand(p, &first).ok_or(Refusal::NotMine(Because::Entry))?)
}

fn checked(p: &Program, step: Step) -> Result<Command, Refusal> {
    if !needs_administrator(p) {
        return Err(Refusal::NotMine(Because::NoNeed));
    }
    let system = system_folder();
    let silent = !step.has_window();
    match step {
        Step::Msi { product } | Step::MsiWindow { product } => {
            let package = msi::package(&product).ok_or(Refusal::NotMine(Because::Package))?;
            let line = format!("/x {product}{}", if silent { " /qn /norestart" } else { "" });
            let mut command = safe(&Path::new(&system).join("msiexec.exe"), line, silent)?;
            command._held.push(package);
            Ok(command)
        }
        Step::Winget { product } => {
            safe(&winget_file().ok_or(Refusal::NotMine(Because::NoWinget))?, winget_removal(&product), true)
        }
        Step::Vendor { command, silent } => {
            let file = full_path(&command.file, &system).ok_or(Refusal::NotMine(Because::Entry))?;
            let found = safe(Path::new(&file), command.arguments, silent)?;
            // Windows opens anything else, a .bat for example, with a tool that the account can set up.
            let program = Path::new(&found.file).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
            // A tool of Windows runs whatever it is told, and nobody has looked at that.
            let windows = Path::new(&system).parent().unwrap_or(Path::new(&system)).to_string_lossy();
            if !program || is_inside(&found.file, &windows) || !arguments_are_safe(&found.arguments) {
                return Err(Refusal::NotMine(Because::Command));
            }
            Ok(found)
        }
        Step::Entry | Step::Steam { .. } | Step::Store { .. } => Err(Refusal::NotMine(Because::NoNeed)),
    }
}

/// Whether the helper will do it, as far as the app can tell. Only administrators can look into the
/// folder of winget, so the last word there is with the helper.
pub fn takes(p: &Program) -> bool {
    match step(p) {
        Ok(Step::Winget { .. }) => needs_administrator(p) && winget_file().is_some(),
        _ => command(p).is_ok(),
    }
}

/// An uninstaller may read or run what its arguments name, so that must be out of reach as well.
pub fn arguments_are_safe(arguments: &str) -> bool {
    if arguments.contains(r"\\") {
        return false;
    }
    let bytes = arguments.as_bytes();
    let starts = (1..bytes.len().saturating_sub(1))
        .filter(|&i| bytes[i] == b':' && matches!(bytes[i + 1], b'\\' | b'/') && bytes[i - 1].is_ascii_alphabetic());
    starts.into_iter().all(|i| {
        let rest = &arguments[i - 1..];
        let path = rest.split(['"', ',', ';']).next().unwrap_or(rest).trim();
        trust::hold(Path::new(path)).is_ok()
    })
}

/// `winget.exe` where Windows keeps it. The link in the profile could be swapped.
pub fn winget_file() -> Option<PathBuf> {
    let manager = PackageManager::new().ok()?;
    // An empty text means this account.
    let found = manager.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(WINGET)).ok()?;
    let folder = found.into_iter().find_map(|p| p.InstalledPath().ok())?;
    let file = PathBuf::from(folder.to_string()).join("winget.exe");
    file.to_string_lossy().to_lowercase().contains(r"\windowsapps\").then_some(file)
}

/// This PC.
pub struct Machine {
    /// The folder of Janitor itself. What it keeps for the whole PC lies there too.
    pub home: PathBuf,
    /// The temp folder of this helper, spelled out.
    pub temp: PathBuf,
}

fn started(result: Result<Tree, StartError>) -> Result<Tree, Refusal> {
    result.map_err(|e| match e {
        StartError::Windows(e) => Refusal::Windows(e.code().0),
        StartError::Denied => Refusal::NotMine(Because::File),
    })
}

fn start(id: &ProgramId, way: fn(&Program) -> Result<Command, Refusal>) -> Result<Box<dyn Job>, Refusal> {
    let program = match closely(&Context::system(), id) {
        State::There(program) => program,
        State::Gone => return Err(Refusal::Gone),
        State::Unknown => return Err(Refusal::NotMine(Because::Entry)),
    };
    let command = way(&program)?;
    Ok(Box::new(started(Tree::start(&command.file, &command.arguments, command.hidden))?))
}

impl Work for Machine {
    fn remove(&self, id: &ProgramId) -> Result<Box<dyn Job>, Refusal> {
        start(id, command)
    }

    fn window(&self, id: &ProgramId) -> Result<Box<dyn Job>, Refusal> {
        start(id, window)
    }

    fn update(&self, id: &str) -> Result<Box<dyn Job>, Refusal> {
        self.winget(RunKind::Update, id)
    }

    fn install(&self, id: &str) -> Result<Box<dyn Job>, Refusal> {
        self.winget(RunKind::Install, id)
    }

    fn choco(&self, what: Chore, name: &str) -> Result<Box<dyn Job>, Refusal> {
        let folder = Path::new(&shared_folder()).join("chocolatey");
        let line = choco_line(&folder, what, name)?;
        // Without the second one its PowerShell would also load modules out of the folder of the account.
        let modules = Path::new(&system_folder()).join(r"WindowsPowerShell\v1.0\Modules");
        std::env::set_var("ChocolateyInstall", &folder);
        std::env::set_var("PSModulePath", modules);
        act::begin(&line).map_err(|e| match e {
            StartError::Windows(e) => Refusal::Windows(e.code().0),
            StartError::Denied => Refusal::NotMine(Because::File),
        })
    }

    fn free(&self, id: &ProgramId) -> bool {
        let State::There(program) = state(&Context::system(), id) else { return false };
        // The folder of the helper itself. Only administrators get in there, and the next helper sweeps it.
        free(&program, &scan(&Context::system()).programs, &shared_folder(), &self.temp)
    }

    fn keep(&self, backup: i64, what: &Keeping) -> Result<(), String> {
        let folder = place::kept(&self.home).map_err(|_| "unreadable")?;
        let cabinet = Cabinet::new(folder.path().into(), Places::system(), Roots::system());
        let there = |id: &str| match program_id(id).map(|id| closely(&Context::system(), &id)) {
            Some(State::There(program)) => Ok(*program),
            _ => Err("gone".to_string()),
        };
        let done = match what {
            Keeping::Remember { id } => cabinet.remember(backup, &there(id)?),
            Keeping::ClearEntry { id } => cabinet.clear_entry(backup, &there(id)?),
            Keeping::PutAway { id, find } => {
                let id = program_id(id).ok_or("gone")?;
                cabinet.put(backup, &id, find, &scan(&Context::system()).programs)
            }
            Keeping::PutBack { number } => cabinet.back(backup, *number),
            Keeping::Forget => cabinet.forget(backup),
        };
        done.map_err(|e: Error| e.code())
    }

    fn point(&self) -> RestorePoint {
        point::make("Janitor")
    }
}

impl Machine {
    fn winget(&self, kind: RunKind, id: &str) -> Result<Box<dyn Job>, Refusal> {
        let line = winget_line(kind, id).ok_or(Refusal::Invalid)?;
        let settings = winget_settings()?;
        let command = safe(&winget_file().ok_or(Refusal::NotMine(Because::NoWinget))?, line, true)?;
        let tree = started(Tree::start(&command.file, &command.arguments, true))?;
        Ok(Box::new(Winget { tree, _settings: settings }))
    }
}

/// What Chocolatey is told, if no normal account can change any part of it. Its packages are scripts that may do
/// everything, so there is no safe half of it.
pub fn choco_line(folder: &Path, what: Chore, name: &str) -> Result<String, Refusal> {
    let command = Manager::Choco.command(what.kind(), name).ok_or(Refusal::Invalid)?;
    let file = folder.join("choco.exe");
    if !file.is_file() {
        return Err(Refusal::NotMine(Because::NoChoco));
    }
    // Only looked at and let go again: it swaps this file itself when it is updated.
    trust::hold(&file).map_err(|_| Refusal::NotMine(Because::File))?;
    parts_are_safe(folder)?;
    Ok(call(&file, &command.arguments))
}

/// Everything it takes scripts or programs from. The rest, like its logs, it only writes.
pub fn parts_are_safe(folder: &Path) -> Result<(), Refusal> {
    for part in ["bin", "config", "extensions", "helpers", "hooks", "lib", "redirects", "tools"] {
        let part = folder.join(part);
        if part.exists() {
            trust::hold_folder(&part).map_err(|_| Refusal::NotMine(Because::File))?;
        }
    }
    Ok(())
}

/// The account can tell winget where to put programs, and that could be a folder of its own.
/// Afterwards nobody can change the file until winget is done.
fn winget_settings() -> Result<Option<File>, Refusal> {
    let folder = std::env::var_os("LOCALAPPDATA").ok_or(Refusal::NotMine(Because::WingetSettings))?;
    let path = Path::new(&folder).join("Packages").join(WINGET).join(r"LocalState\settings.json");
    match OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(Refusal::NotMine(Because::WingetSettings)),
        Ok(mut file) => {
            let mut text = String::new();
            file.read_to_string(&mut text).map_err(|_| Refusal::NotMine(Because::WingetSettings))?;
            settings_are_safe(&text).then_some(Some(file)).ok_or(Refusal::NotMine(Because::WingetSettings))
        }
    }
}

/// All settings with a folder are called "root". Letters can also be written as numbers.
pub fn settings_are_safe(text: &str) -> bool {
    !text.to_lowercase().contains("root") && !text.contains(r"\u")
}

/// For the whole PC as well, see `winget_line`.
pub fn winget_removal(product: &str) -> String {
    let product = product.replace('"', "");
    let rest = "--scope machine --silent --disable-interactivity --accept-source-agreements";
    format!("uninstall --product-code \"{product}\" {rest}")
}

/// Always for the whole PC. Without it winget would also take what the account has registered for
/// itself, and run its command. Nobody sees the window, so it must never ask there.
pub fn winget_line(kind: RunKind, id: &str) -> Option<String> {
    // Apps of the Store have an id of their own, and they belong to the account.
    if !is_id(id) {
        return None;
    }
    let package =
        Package { id: id.into(), name: String::new(), from: None, to: None, scope: Scope::Machine, location: None, shown: false };
    arguments(kind, &package, true)
}

/// winget without a window. Nobody sees its numbers, but they stand there.
struct Winget {
    tree: Tree,
    _settings: Option<File>,
}

impl Job for Winget {
    fn look(&mut self) -> Look {
        self.tree.look()
    }
    fn exit_code(&self) -> Option<u32> {
        self.tree.exit_code()
    }
    fn show(&self) -> bool {
        self.tree.show()
    }
    fn end(&mut self) {
        self.tree.end()
    }
    fn live(&self) -> Option<Live> {
        let live = screen::read(self.tree.id()).map_or(NOTHING_YET, |text| shown(&text));
        Some(begun(live, || self.tree.works_for("winget.exe")))
    }
}
