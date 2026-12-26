//! Updates and new apps. Reading and installing share the one run with `removal`.

use crate::commands::App;
use crate::helper::{self, Denied, Rights};
use crate::removal::{now, report, Runs};
use janitor_core::environment::winget;
use janitor_core::merge::{scan, Context};
use janitor_core::model::{Program, ProgramId};
use janitor_core::refresh::lock;
use janitor_core::run::{Run, RunKind};
use janitor_packages::apps::built_in;
use janitor_packages::catalog::{self, About, Entry, Scope, Update};
use janitor_helper::client::Helper;
use janitor_helper::free::{free, shared_folder};
use janitor_helper::order::Refusal;
use janitor_helper::place::sweep;
use janitor_packages::run::{for_helper, new_run, Attempt, Flow, Package, World, REFRESH};
use janitor_removal::flow::{Job, Timing};
use janitor_removal::holders::{folders, holders};
use janitor_removal::preview::open_programs;
use janitor_removal::process::StartError;
use janitor_packages::window::Window;
use serde::Serialize;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

/// What winget said last. Starting only accepts ids from here.
#[derive(Default)]
pub struct Known {
    updates: Mutex<Vec<Update>>,
    apps: Mutex<Vec<Entry>>,
    /// Pages of apps the person looked at. Only these can be opened.
    pages: Mutex<Vec<(String, String)>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownUpdate {
    #[serde(flatten)]
    update: Update,
    running: Vec<String>,
    /// It goes through the helper, so one question at the start is enough for all of these.
    asks_once: bool,
    /// The entry in the program list, for its picture.
    program: Option<ProgramId>,
}

#[tauri::command(async)]
pub fn updates(app: State<App>, known: State<Known>, rights: State<Rights>) -> Result<Vec<ShownUpdate>, String> {
    let found = catalog::updates().map_err(|e| e.to_string())?;
    let programs = lock(&app.storage).programs();
    let shown: Vec<_> = found.iter().map(|u| ShownUpdate { asks_once: rights.usable() && for_helper(&package(u)), ..show(u, &programs) }).collect();
    *known.updates.lock().unwrap_or_else(PoisonError::into_inner) = found;
    Ok(shown)
}

fn package(u: &Update) -> Package {
    Package {
        id: u.id.clone(),
        name: u.name.clone(),
        from: Some(u.from.clone()),
        to: Some(u.to.clone()),
        scope: u.scope,
        location: u.location.clone(),
        shown: false,
    }
}

/// The entry of an update in the program list.
fn entry_of<'a>(update: &Update, programs: &'a [Program]) -> Option<&'a Program> {
    programs.iter().find(|p| update.keys.iter().any(|k| k.eq_ignore_ascii_case(&p.id.name)))
}

fn show(update: &Update, programs: &[Program]) -> ShownUpdate {
    let program = entry_of(update, programs);
    ShownUpdate {
        update: update.clone(),
        asks_once: false,
        running: program.map(|p| open_programs(p, programs)).unwrap_or_default(),
        program: program.map(|p| p.id.clone()),
    }
}

/// The picked apps without asking winget, so that the page is never empty.
#[tauri::command(async)]
pub fn catalog_at_once(app: State<App>, known: State<Known>, rights: State<Rights>) -> Vec<ShownEntry> {
    let entry = |a: janitor_packages::apps::App| Entry {
        id: a.id,
        name: a.name,
        group: Some(a.group),
        publisher: None,
        version: None,
        installed: None,
        scope: Scope::Unknown,
    };
    let mut apps = built_in().into_iter().map(entry).collect::<Vec<_>>();
    find_installed(&mut apps, &lock(&app.storage).programs());
    remember(&known, &apps);
    offer(apps, &rights)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEntry {
    #[serde(flatten)]
    entry: Entry,
    /// As with the updates.
    asks_once: bool,
}

fn offer(apps: Vec<Entry>, rights: &Rights) -> Vec<ShownEntry> {
    let usable = rights.usable();
    apps.into_iter().map(|entry| ShownEntry { asks_once: usable && for_helper(&new(&entry)), entry }).collect()
}

/// To be installed for the first time.
fn new(e: &Entry) -> Package {
    Package {
        id: e.id.clone(),
        name: e.name.clone(),
        from: None,
        to: e.version.clone(),
        scope: e.scope,
        location: None,
        shown: false,
    }
}

#[tauri::command(async)]
pub fn catalog(app: State<App>, known: State<Known>, rights: State<Rights>) -> Result<Vec<ShownEntry>, String> {
    let mut apps = catalog::picked().map_err(|e| e.to_string())?;
    find_installed(&mut apps, &lock(&app.storage).programs());
    remember(&known, &apps);
    Ok(offer(apps, &rights))
}

/// winget does not recognize everything, the names in the program list help.
fn find_installed(apps: &mut [Entry], programs: &[Program]) {
    for (entry, rule) in apps.iter_mut().zip(built_in()) {
        if entry.installed.is_none() {
            entry.installed = programs
                .iter()
                .find(|p| rule.matches.is_match(&p.name))
                .map(|p| p.version.clone().unwrap_or_default());
        }
    }
}

#[tauri::command(async)]
pub fn search_catalog(known: State<Known>, rights: State<Rights>, query: String) -> Result<Vec<ShownEntry>, String> {
    let found = catalog::search(&query).map_err(|e| e.to_string())?;
    remember(&known, &found);
    Ok(offer(found, &rights))
}

#[tauri::command(async)]
pub fn about(known: State<Known>, id: String) -> Result<Option<About>, String> {
    let about = catalog::about(&id).map_err(|e| e.to_string())?;
    if let Some(page) = about.as_ref().and_then(|a| a.homepage.clone()) {
        let mut pages = known.pages.lock().unwrap_or_else(PoisonError::into_inner);
        pages.retain(|(old, _)| *old != id);
        pages.push((id, page));
    }
    Ok(about)
}

#[tauri::command(async)]
pub fn open_homepage(known: State<Known>, id: String) -> Result<(), String> {
    let pages = known.pages.lock().unwrap_or_else(PoisonError::into_inner);
    let (_, page) = pages.iter().find(|(own, _)| *own == id).ok_or("unknown")?;
    std::process::Command::new("explorer.exe").arg(page).spawn().map(drop).map_err(|e| e.to_string())
}

fn remember(known: &Known, apps: &[Entry]) {
    let mut all = known.apps.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|old| !apps.iter().any(|new| new.id == old.id));
    all.extend_from_slice(apps);
}

#[tauri::command(async)]
pub fn start_update(handle: AppHandle, known: State<Known>, ids: Vec<String>, shown: bool) -> Result<(), String> {
    let mut all = known.updates.lock().unwrap_or_else(PoisonError::into_inner);
    // Tried again right after Janitor was opened: the updates have not been read yet.
    if ids.iter().any(|id| !all.iter().any(|u| u.id == *id)) {
        *all = catalog::updates().map_err(|e| e.to_string())?;
    }
    let chosen = ids.iter().filter_map(|id| all.iter().find(|u| u.id == *id)).map(|u| Package { shown, ..package(u) }).collect();
    drop(all);
    start(handle, RunKind::Update, chosen)
}

#[tauri::command(async)]
pub fn start_install(handle: AppHandle, known: State<Known>, ids: Vec<String>, shown: bool) -> Result<(), String> {
    // Clicked before winget had answered, or tried again after Janitor was opened. Without the version it is
    // not known either whether the helper can do it.
    let is_known = |id: &&str| known.apps.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|e| e.id == **id && e.version.is_some());
    let missing: Vec<&str> = ids.iter().map(String::as_str).filter(|id| !is_known(id)).collect();
    if !missing.is_empty() {
        // If winget does not answer, the start itself says what is wrong.
        remember(&known, &catalog::entries(missing).unwrap_or_default());
    }
    let all = known.apps.lock().unwrap_or_else(PoisonError::into_inner);
    let chosen = ids.iter().filter_map(|id| all.iter().find(|e| e.id == *id)).map(|e| Package { shown, ..new(e) }).collect();
    drop(all);
    start(handle, RunKind::Install, chosen)
}

fn start(handle: AppHandle, kind: RunKind, packages: Vec<Package>) -> Result<(), String> {
    if packages.is_empty() {
        return Err("nothing".into());
    }
    let (id, at) = now();
    let window = open_window(id)?;
    let run = new_run(id, at, kind, &packages);
    let answers = handle.state::<Runs>().begin(run.clone())?;
    crate::outside::watch(&handle, id);
    std::thread::spawn(move || {
        let wanted = packages.iter().any(for_helper);
        let Ok(helper) = helper::ask(&handle, &run, wanted) else { return };
        let world = Winget { window, handle: handle.clone(), helper: RefCell::new(helper) };
        let flow = Flow {
            world: &world,
            timing: Timing::default(),
            answers: &answers,
            report: &mut |run: &Run| report(&handle, run),
        };
        flow.go(run, &packages);
        if let Some(helper) = world.helper.take() {
            helper.end();
        }
        world.window.finish();
        handle.state::<Runs>().end(id);
        crate::commands::read_again(&handle);
    });
    Ok(())
}

fn open_window(id: i64) -> Result<Window, String> {
    let folder: PathBuf = std::env::temp_dir().join(format!("janitor-install-{}-{id}", std::process::id()));
    Window::new(winget().ok_or("noWinget")?, folder).map_err(|e| e.to_string())
}

impl Winget {
    /// Everything on this PC, and the one that belongs to a package if it is there already.
    fn program(&self, package: &Package) -> (Vec<Program>, Option<Program>) {
        let updates = self.handle.state::<Known>().updates.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let programs = lock(&self.handle.state::<App>().storage).programs();
        let program = updates.iter().find(|u| u.id == package.id).and_then(|u| entry_of(u, &programs)).cloned();
        (programs, program)
    }
}

/// Where others hold files of this program. Without the helper only what this account may change anyway.
pub fn make_room(program: &Program, all: &[Program]) -> bool {
    let away = std::env::temp_dir().join("janitor-aside");
    sweep(&away, Duration::ZERO);
    let own = away.join(std::process::id().to_string());
    std::fs::create_dir_all(&own).is_ok() && free(program, all, &shared_folder(), &own)
}

struct Winget {
    window: Window,
    handle: AppHandle,
    /// Comes at the beginning, or once winget says that it needs these rights.
    helper: RefCell<Option<Helper>>,
}

impl World for Winget {
    fn start(&self, attempt: &Attempt) -> Result<Box<dyn Job>, StartError> {
        if attempt.administrator {
            let mut helper = self.helper.borrow_mut();
            if helper.is_none() {
                *helper = self.handle.state::<Rights>().open().map_err(|Denied| StartError::Denied)?;
            }
            if let Some(helper) = &*helper {
                let id = &attempt.package.id;
                match if attempt.kind == RunKind::Install { helper.install(id) } else { helper.update(id) } {
                    Err(Refusal::NotMine(_)) => {}
                    result => return result.map_err(StartError::from),
                }
            }
        }
        self.window.start(attempt.arguments)
    }

    fn has_helper(&self) -> bool {
        self.handle.state::<Rights>().usable()
    }

    fn holders(&self, package: &Package) -> Vec<String> {
        let (programs, Some(program)) = self.program(package) else { return Vec::new() };
        let others: Vec<String> = programs.iter().filter(|p| p.id != program.id).filter_map(|p| p.location.clone()).collect();
        holders(&folders(program.location.as_deref(), program.command.as_deref(), &shared_folder()), &others)
    }

    fn free(&self, package: &Package, administrator: bool) -> bool {
        let (programs, Some(program)) = self.program(package) else { return false };
        match &*self.helper.borrow() {
            Some(helper) if administrator => helper.free(&program.id),
            _ => make_room(&program, &programs),
        }
    }

    fn runs(&self, package: &Package) -> bool {
        let (programs, program) = self.program(package);
        program.is_some_and(|p| !open_programs(&p, &programs).is_empty())
    }

    fn gone(&self, package: &Package) -> bool {
        let (_, Some(program)) = self.program(package) else { return false };
        let same = |p: &Program| p.id == program.id || p.name == program.name;
        !scan(&Context::system()).programs.iter().any(same) && matches!(self.look(&package.id), Ok((None, _)))
    }

    fn refresh(&self) -> Option<Box<dyn Job>> {
        self.window.start(REFRESH).ok()
    }

    fn look(&self, id: &str) -> Result<(Option<String>, Option<String>), String> {
        catalog::look(id).map_err(|e| e.to_string())
    }

    fn everything(&self) -> Vec<(String, String)> {
        scan(&Context::system()).programs.into_iter().map(|p| (p.id.to_string(), p.name)).collect()
    }
}
