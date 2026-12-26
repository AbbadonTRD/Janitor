//! The real PC behind a run, with the rights this process has.

use crate::flow::{Job, State, World};
use crate::plan::{self, full_path, needs_administrator, Step};
use crate::preview::wants_rights;
use crate::process::{Look, StartError, Tree};
use janitor_core::classify::{classify, look_inside};
use janitor_core::location::{clean, is_program_folder};
use janitor_core::merge::{scan, Context};
use janitor_core::model::{Program, ProgramId, Root};
use janitor_core::run::{RestorePoint, Run};
use janitor_core::{registry, steam, store};
use std::path::PathBuf;
use std::time::Instant;
use windows::core::{h, HRESULT, HSTRING, PCWSTR};
use windows::ApplicationModel::Package;
use windows_future::{AsyncStatus, IAsyncOperationWithProgress};
use windows::Management::Deployment::{DeploymentProgress, DeploymentResult, PackageManager};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, E_ACCESSDENIED};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_registry::CURRENT_USER;

/// Where the settings of a program are kept safe before it goes.
pub trait Vault {
    fn save(
        &self,
        id: i64,
        at: &str,
        programs: &[Program],
        step: &mut dyn FnMut(&ProgramId, u64, u64),
    ) -> Result<Vec<(ProgramId, String)>, String>;
    fn clear_entry(&self, id: i64, program: &ProgramId) -> Result<(), String>;
    /// Makes room where others hold files of this program, with the rights of this account.
    fn free(&self, _program: &Program, _all: &[Program]) -> bool {
        false
    }
}

/// Starts programs with administrator rights after one single question for all of them.
pub trait Administrator {
    /// `None` if the app has to start this one itself.
    fn remove(&self, id: &ProgramId) -> Option<Result<Box<dyn Job>, StartError>>;
    /// The same with the window of its maker, after it did not go without one.
    fn window(&self, _id: &ProgramId) -> Option<Result<Box<dyn Job>, StartError>> {
        None
    }
    /// Whether it would open that window, as far as the app can tell.
    fn opens(&self, _program: &Program) -> bool {
        false
    }
    /// Makes room where others hold files of this program. True if something was in the way and is not any more.
    fn free(&self, _id: &ProgramId) -> bool {
        false
    }
    /// Writes down what nobody can tell any more once the program is gone.
    fn remember(&self, backup: i64, id: &ProgramId);
    fn clear_entry(&self, backup: i64, id: &ProgramId) -> Result<(), String>;
    fn restore_point(&self) -> RestorePoint;
}

pub struct System<V> {
    pub context: Context,
    pub vault: V,
    /// Without it Windows asks for every program.
    pub helper: Option<Box<dyn Administrator>>,
}

impl<V: Vault> World for System<V> {
    fn state(&self, id: &ProgramId) -> State {
        state(&self.context, id)
    }

    fn closely(&self, id: &ProgramId) -> State {
        closely(&self.context, id)
    }

    fn everything(&self) -> Vec<(ProgramId, String)> {
        scan(&self.context).programs.into_iter().map(|p| (p.id, p.name)).collect()
    }

    fn save(
        &self,
        run: &Run,
        programs: &[Program],
        step: &mut dyn FnMut(&ProgramId, u64, u64),
    ) -> Result<Vec<(ProgramId, String)>, String> {
        let failed = self.vault.save(run.id, &run.at, programs, step)?;
        let saved = |p: &&Program| needs_administrator(p) && !failed.iter().any(|(id, _)| *id == p.id);
        if let Some(helper) = &self.helper {
            programs.iter().filter(saved).for_each(|p| helper.remember(run.id, &p.id));
        }
        Ok(failed)
    }

    fn folder(&self, program: &Program) -> Option<PathBuf> {
        let folder = clean(program.location.as_deref()?)?;
        let own = is_program_folder(&folder, &self.context.protected) && !folder.starts_with(r"\\");
        own.then(|| folder.into())
    }

    fn clear_entry(&self, run: &Run, program: &Program) -> Result<(), String> {
        match &self.helper {
            Some(helper) if needs_administrator(program) => helper.clear_entry(run.id, &program.id),
            _ => self.vault.clear_entry(run.id, &program.id),
        }
    }

    fn start(&self, program: &Program, step: &Step) -> Result<Box<dyn Job>, StartError> {
        let administrator = needs_administrator(program);
        // The helper finds the command itself, it only has to hear which of the two ways is meant.
        let first = plan::step(program).is_ok_and(|first| first == *step);
        let helped = self.helper.as_ref().filter(|_| administrator);
        let helped = helped.and_then(|h| {
            if first {
                return h.remove(&program.id);
            }
            // Where the app counted on the helper, nobody agreed to another question.
            let refused = || h.opens(program).then(|| Err(windows::core::Error::from(E_ACCESSDENIED).into()));
            h.window(&program.id).or_else(refused)
        });
        helped.unwrap_or_else(|| start(step, administrator))
    }

    fn asks(&self, program: &Program, step: &Step) -> bool {
        match &self.helper {
            _ if !needs_administrator(program) => wants_rights(step),
            Some(helper) => !helper.opens(program),
            None => true,
        }
    }

    fn free(&self, program: &Program) -> bool {
        match &self.helper {
            Some(helper) if needs_administrator(program) => helper.free(&program.id),
            _ => self.vault.free(program, &scan(&self.context).programs),
        }
    }

    fn steam_button(&self) -> Option<String> {
        let language = CURRENT_USER.open(r"Software\Valve\Steam").ok()?.get_string("Language").ok()?;
        let label = match language.as_str() {
            "english" => "Uninstall",
            "german" => "Deinstallieren",
            _ => return None,
        };
        Some(label.into())
    }

    fn may_use_helper(&self) -> bool {
        self.helper.is_some()
    }

    fn restore_point(&self) -> Option<RestorePoint> {
        self.helper.as_ref().map(|h| h.restore_point())
    }
}

pub fn state(context: &Context, id: &ProgramId) -> State {
    if id.root == Root::Store {
        if matches!(store::is_installed(&id.name), Ok(false)) {
            return State::Gone;
        }
        return match store::read(&context.rules, &[]) {
            Ok(apps) => apps.into_iter().find(|p| p.id == *id).map_or(State::Gone, |p| State::There(Box::new(p))),
            Err(_) => State::Unknown,
        };
    }
    match registry::read_one(&context.roots, id) {
        Ok(Some(entry)) if registry::visible(&entry) => {
            State::There(Box::new(classify(entry, &context.rules, &context.protected, &*context.files)))
        }
        Ok(_) => {
            let number = id.name.strip_prefix("Steam App ");
            match (&context.steam, number) {
                (Some(folder), Some(number)) if steam::has_manifest(folder, number) => State::Unknown,
                _ => State::Gone,
            }
        }
        Err(_) => State::Unknown,
    }
}

/// The same with a look into its uninstaller, right before something happens.
pub fn closely(context: &Context, id: &ProgramId) -> State {
    let mut state = state(context, id);
    if let State::There(program) = &mut state {
        look_inside(program, &*context.files);
    }
    state
}

pub fn start(step: &Step, administrator: bool) -> Result<Box<dyn Job>, StartError> {
    let run = |file: &str, arguments: &str, hidden: bool| -> Result<Box<dyn Job>, StartError> {
        let file = full_path(file, &system_folder()).ok_or_else(missing)?;
        let tree = if administrator {
            Tree::start_as_administrator(&file, arguments)
        } else {
            Tree::start(&file, arguments, hidden)
        };
        Ok(Box::new(tree?))
    };
    match step {
        Step::Vendor { command, silent } => run(&command.file, &command.arguments, *silent),
        Step::Msi { product } => run("msiexec.exe", &format!("/x {product} /qn /norestart"), true),
        Step::MsiWindow { product } => run("msiexec.exe", &format!("/x {product}"), false),
        Step::Winget { product } => {
            let file = janitor_core::environment::winget().ok_or_else(missing)?;
            let product = product.replace('"', "");
            let rest = "--silent --disable-interactivity --accept-source-agreements";
            run(&file, &format!("uninstall --product-code \"{product}\" {rest}"), true)
        }
        Step::Steam { number } => {
            let address = HSTRING::from(format!("steam://uninstall/{number}"));
            // SAFETY: plain call with valid texts.
            let result = unsafe {
                ShellExecuteW(None, h!("open"), &address, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
            };
            if result.0 as usize <= 32 {
                return Err(missing().into());
            }
            Ok(Box::new(SteamJob(Instant::now())))
        }
        Step::Store { family } => Ok(Box::new(StoreJob::start(family)?)),
        Step::Entry => Err(missing().into()),
    }
}

fn missing() -> windows::core::Error {
    ERROR_FILE_NOT_FOUND.into()
}

pub fn system_folder() -> String {
    let mut buffer = [0u16; 260];
    // SAFETY: Windows writes at most the length of the buffer.
    let length = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    String::from_utf16_lossy(&buffer[..length.min(buffer.len())])
}

impl Job for Tree {
    fn look(&mut self) -> Look {
        Tree::look(self)
    }
    fn exit_code(&self) -> Option<u32> {
        Tree::exit_code(self)
    }
    fn show(&self) -> bool {
        Tree::show(self)
    }
    fn end(&mut self) {
        Tree::end(self)
    }
}

/// Steam shows its own question. Whether it is done only shows in the list, and nobody ends Steam.
struct SteamJob(Instant);

impl Job for SteamJob {
    fn look(&mut self) -> Look {
        Look { running: true, idle: self.0.elapsed(), window: true }
    }
    fn exit_code(&self) -> Option<u32> {
        None
    }
    fn show(&self) -> bool {
        // SAFETY: plain call with valid texts.
        let result = unsafe {
            ShellExecuteW(None, h!("open"), h!("steam://open/main"), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
        };
        result.0 as usize > 32
    }
    fn end(&mut self) {}
}

/// Removes every package of one family for this account.
struct StoreJob {
    work: Vec<IAsyncOperationWithProgress<DeploymentResult, DeploymentProgress>>,
    started: Instant,
}

impl StoreJob {
    fn start(family: &str) -> windows::core::Result<Self> {
        let manager = PackageManager::new()?;
        let packages: Vec<Package> = manager
            .FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family))?
            .into_iter()
            .collect();
        if packages.is_empty() {
            return Err(missing());
        }
        let work = packages
            .iter()
            .map(|p| manager.RemovePackageAsync(&p.Id()?.FullName()?))
            .collect::<windows::core::Result<_>>()?;
        Ok(Self { work, started: Instant::now() })
    }
}

impl Job for StoreJob {
    fn look(&mut self) -> Look {
        let running = self.work.iter().any(|w| w.Status() == Ok(AsyncStatus::Started));
        Look { running, idle: self.started.elapsed(), window: false }
    }
    fn exit_code(&self) -> Option<u32> {
        let failed = |w: &IAsyncOperationWithProgress<_, _>| w.ErrorCode().ok().filter(|c: &HRESULT| c.is_err());
        Some(self.work.iter().find_map(failed).map_or(0, |code| code.0 as u32))
    }
    fn show(&self) -> bool {
        false
    }
    fn end(&mut self) {
        for work in &self.work {
            let _ = work.Cancel();
        }
    }
}
