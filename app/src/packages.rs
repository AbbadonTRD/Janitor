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
use janitor_packages::catalog::{self, About, Entry, Scope, There, Update};
use janitor_packages::extras::{self, Extra, Places};
use janitor_packages::index::{self, Index};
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
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

/// What winget said last. Starting only accepts ids from here.
#[derive(Default)]
pub struct Known {
    updates: Mutex<Vec<Update>>,
    apps: Mutex<Vec<Entry>>,
    /// Pages of apps the person looked at. Only these can be opened.
    pages: Mutex<Vec<(String, String)>>,
    /// Everything winget has, and the file it came from.
    index: Mutex<Option<(PathBuf, Arc<Index>)>>,
    /// What is installed, as winget sees it.
    installed: Mutex<HashMap<String, There>>,
}

impl Known {
    /// Reads the list again only if winget has a new one.
    fn index(&self) -> Result<Arc<Index>, index::Error> {
        let file = index::place().ok_or(index::Error::Missing)?;
        let mut kept = self.index.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, index)) = kept.as_ref().filter(|(old, _)| *old == file) {
            return Ok(index.clone());
        }
        let index = Arc::new(Index::read(&file)?);
        *kept = Some((file, index.clone()));
        Ok(index)
    }

    fn mark_installed(&self, apps: &mut [Entry]) {
        let installed = self.installed.lock().unwrap_or_else(PoisonError::into_inner);
        for app in apps {
            app.installed = installed.get(&app.id.to_lowercase()).map(|t| t.version.clone());
        }
    }

    /// The entry of an app in the program list.
    fn entry_of(&self, id: &str, programs: &[Program]) -> Option<ProgramId> {
        let installed = self.installed.lock().unwrap_or_else(PoisonError::into_inner);
        entry_of(&installed.get(&id.to_lowercase())?.keys, programs).map(|p| p.id.clone())
    }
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

/// The entry in the program list with one of these keys.
fn entry_of<'a>(keys: &[String], programs: &'a [Program]) -> Option<&'a Program> {
    programs.iter().find(|p| keys.iter().any(|k| k.eq_ignore_ascii_case(&p.id.name)))
}

fn show(update: &Update, programs: &[Program]) -> ShownUpdate {
    let program = entry_of(&update.keys, programs);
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
    let mut apps = catalog::picked(known.index().ok().as_deref());
    known.mark_installed(&mut apps);
    let programs = lock(&app.storage).programs();
    find_installed(&mut apps, &programs);
    remember(&known, &apps);
    with_extras(offer(apps, &rights), &programs)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEntry {
    #[serde(flatten)]
    entry: Entry,
    /// As with the updates.
    asks_once: bool,
    /// What winget does not have.
    extra: Option<ShownExtra>,
    /// Its entry in the program list, for the picture of an app Janitor has no logo of.
    program: Option<ProgramId>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownExtra {
    page: String,
    /// Otherwise only its page is left.
    can: bool,
    /// Its installer shows a window and wants to be clicked through.
    window: bool,
    commands: Vec<String>,
}

/// The apps and skills that do not come through winget.
fn with_extras(mut apps: Vec<ShownEntry>, programs: &[Program]) -> Vec<ShownEntry> {
    let places = Places::system();
    apps.extend(extras::all().iter().map(|e| ShownEntry {
        entry: Entry {
            id: e.id.clone(),
            name: e.name.clone(),
            group: Some(e.group.clone()),
            publisher: Some(e.maker.clone()),
            version: None,
            installed: places.as_ref().filter(|p| e.is_there(p, programs.iter().map(|p| p.name.as_str()))).map(|_| String::new()),
            scope: Some(Scope::User),
        },
        asks_once: false,
        extra: Some(ShownExtra { page: e.page.clone(), can: places.as_ref().is_some_and(|p| e.can(p)), window: e.is_shown(), commands: e.commands() }),
        program: None,
    }));
    apps
}

fn package_of(e: &Extra, shown: bool) -> Package {
    Package {
        id: e.id.clone(),
        name: e.name.clone(),
        from: None,
        to: None,
        scope: Scope::User,
        location: None,
        shown: shown || e.is_shown(),
    }
}

/// Looks at the PC itself, the list may be older.
fn is_there(e: &Extra) -> bool {
    let programs = scan(&Context::system()).programs;
    Places::system().is_some_and(|p| e.is_there(&p, programs.iter().map(|p| p.name.as_str())))
}

fn offer(apps: Vec<Entry>, rights: &Rights) -> Vec<ShownEntry> {
    let usable = rights.usable();
    apps.into_iter().map(|entry| ShownEntry { asks_once: usable && for_helper(&new(&entry)), entry, extra: None, program: None }).collect()
}

/// To be installed for the first time.
fn new(e: &Entry) -> Package {
    Package {
        id: e.id.clone(),
        name: e.name.clone(),
        from: None,
        to: e.version.clone(),
        scope: e.scope.unwrap_or(Scope::Unknown),
        location: None,
        shown: false,
    }
}

#[tauri::command(async)]
pub fn catalog(app: State<App>, known: State<Known>, rights: State<Rights>) -> Result<Vec<ShownEntry>, String> {
    // winget brings its list up to date when it is asked, so this comes first.
    let installed = catalog::installed().map_err(|e| e.to_string())?;
    *known.installed.lock().unwrap_or_else(PoisonError::into_inner) = installed;
    let mut apps = catalog::picked(known.index().ok().as_deref());
    known.mark_installed(&mut apps);
    let programs = lock(&app.storage).programs();
    find_installed(&mut apps, &programs);
    remember(&known, &apps);
    Ok(with_extras(offer(apps, &rights), &programs))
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

/// So many hits or apps of the whole list at once.
const PART: usize = 120;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    apps: Vec<ShownEntry>,
    /// Also what is not shown.
    total: usize,
}

impl Found {
    fn new<'a>(apps: impl IntoIterator<Item = &'a index::Listed>, total: usize, app: &App, known: &Known, rights: &Rights) -> Self {
        let mut apps: Vec<_> = apps.into_iter().map(catalog::listed).collect();
        known.mark_installed(&mut apps);
        remember(known, &apps);
        let programs = lock(&app.storage).programs();
        let mut apps = offer(apps, rights);
        for shown in &mut apps {
            shown.program = known.entry_of(&shown.entry.id, &programs);
        }
        Self { apps, total }
    }
}

#[tauri::command(async)]
pub fn search_catalog(app: State<App>, known: State<Known>, rights: State<Rights>, query: String) -> Result<Found, String> {
    if let Ok(index) = known.index() {
        let (apps, total) = index.search(&query, PART);
        return Ok(Found::new(apps, total, &app, &known, &rights));
    }
    let apps = catalog::search(&query).map_err(|e| e.to_string())?;
    remember(&known, &apps);
    Ok(Found { total: apps.len(), apps: offer(apps, &rights) })
}

/// How many apps there are in all, or 0 if winget has no list yet.
#[tauri::command(async)]
pub fn catalog_size(known: State<Known>) -> usize {
    known.index().map_or(0, |i| i.len())
}

/// A part of the whole list, by name.
#[tauri::command(async)]
pub fn browse_catalog(app: State<App>, known: State<Known>, rights: State<Rights>, start: usize) -> Result<Found, String> {
    let index = known.index().map_err(|e| e.to_string())?;
    Ok(Found::new(index.part(start, PART), index.len(), &app, &known, &rights))
}

/// For whom winget would install these. That is what it needs the network for, so only for what was chosen.
#[tauri::command(async)]
pub fn catalog_details(known: State<Known>, rights: State<Rights>, ids: Vec<String>) -> Result<Vec<ShownEntry>, String> {
    let apps = catalog::entries(ids.iter().map(String::as_str)).map_err(|e| e.to_string())?;
    remember(&known, &apps);
    Ok(offer(apps, &rights))
}

#[tauri::command(async)]
pub fn about(known: State<Known>, id: String) -> Result<Option<About>, String> {
    if extras::find(&id).is_some() {
        return Ok(None);
    }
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
    let page = match extras::find(&id) {
        Some(extra) => &extra.page,
        None => &pages.iter().find(|(own, _)| *own == id).ok_or("unknown")?.1,
    };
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
    // Clicked before winget had answered, or tried again after Janitor was opened. Until then it is not known
    // whether the helper can do it.
    let is_known = |id: &&str| known.apps.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|e| e.id == **id && e.scope.is_some());
    let missing: Vec<&str> = ids.iter().map(String::as_str).filter(|id| extras::find(id).is_none() && !is_known(id)).collect();
    if !missing.is_empty() {
        // If winget does not answer, the start itself says what is wrong.
        remember(&known, &catalog::entries(missing).unwrap_or_default());
    }
    let all = known.apps.lock().unwrap_or_else(PoisonError::into_inner);
    let one = |id: &String| match extras::find(id) {
        Some(extra) => Some(package_of(extra, shown)),
        None => all.iter().find(|e| e.id == *id).map(|e| Package { shown, ..new(e) }),
    };
    let chosen = ids.iter().filter_map(one).collect();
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
        let program = updates.iter().find(|u| u.id == package.id).and_then(|u| entry_of(&u.keys, &programs)).cloned();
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
        if let Some(extra) = extras::find(&attempt.package.id) {
            let nowhere = || StartError::Windows(std::io::Error::from(std::io::ErrorKind::NotFound).into());
            let moment = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
            let folder = std::env::temp_dir().join(format!("janitor-get-{}-{moment:x}", std::process::id()));
            return extra.start(Places::system().ok_or_else(nowhere)?, folder, move || is_there(extra));
        }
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
        if let Some(extra) = extras::find(id) {
            return Ok((is_there(extra).then(String::new), None));
        }
        catalog::look(id).map_err(|e| e.to_string())
    }

    fn everything(&self) -> Vec<(String, String)> {
        scan(&Context::system()).programs.into_iter().map(|p| (p.id.to_string(), p.name)).collect()
    }
}
