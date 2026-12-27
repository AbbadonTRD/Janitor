//! Updates and new apps. Reading and installing share the one run with `removal`.

use crate::commands::App;
use crate::helper::{self, Denied, Rights};
use crate::managers::Others;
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
use janitor_packages::managers::rows::Row;
use janitor_packages::managers::{self, act, Here};
use janitor_helper::client::Helper;
use janitor_helper::free::{free, shared_folder};
use janitor_helper::order::{Chore, Refusal};
use janitor_helper::place::sweep;
use janitor_packages::run::{for_helper, new_run, own_folder, Attempt, Flow, Package, World, REFRESH};
use janitor_removal::flow::{Job, Timing};
use janitor_removal::holders::{folders, holders};
use janitor_removal::preview::open_programs;
use janitor_removal::process::StartError;
use janitor_packages::window::Window;
use serde::Serialize;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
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
    pages: Mutex<HashMap<String, String>>,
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

    pub fn remember_pages(&self, pages: impl IntoIterator<Item = (String, String)>) {
        self.pages.lock().unwrap_or_else(PoisonError::into_inner).extend(pages);
    }

    /// The only program in the list that came with an id of winget that begins like this.
    pub fn only_program(&self, start: &str, programs: &[Program]) -> Option<ProgramId> {
        let mut installed = self.installed.lock().unwrap_or_else(PoisonError::into_inner);
        if installed.is_empty() {
            *installed = catalog::installed().unwrap_or_default();
        }
        only_program(&installed, start, programs)
    }

    /// The id as winget writes it and the name, by id in small letters. Only for those it still has.
    pub fn names_of<'a>(&self, ids: impl Iterator<Item = &'a str>) -> HashMap<String, (String, String)> {
        let ids: HashSet<String> = ids.map(str::to_lowercase).collect();
        if let Ok(index) = self.index() {
            let all = index.part(0, index.len()).iter().map(|a| (a.id.to_lowercase(), a));
            return all.filter(|(id, _)| ids.contains(id)).map(|(id, a)| (id, (a.id.clone(), a.name.clone()))).collect();
        }
        let found = catalog::entries(ids.iter().map(String::as_str)).unwrap_or_default();
        found.into_iter().map(|e| (e.id.to_lowercase(), (e.id, e.name))).collect()
    }

    /// The entry of an app in the program list.
    pub fn entry_of(&self, id: &str, programs: &[Program]) -> Option<ProgramId> {
        let installed = self.installed.lock().unwrap_or_else(PoisonError::into_inner);
        entry_of(&installed.get(&id.to_lowercase())?.keys, programs).map(|p| p.id.clone())
    }
}

/// With two versions of Python on the PC nobody can say which one is meant.
fn only_program(installed: &HashMap<String, There>, start: &str, programs: &[Program]) -> Option<ProgramId> {
    let mut found = installed.iter().filter(|(id, _)| id.starts_with(start));
    let (Some((_, there)), None) = (found.next(), found.next()) else { return None };
    entry_of(&there.keys, programs).map(|p| p.id.clone())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownUpdate {
    #[serde(flatten)]
    pub update: Update,
    pub running: Vec<String>,
    /// It goes through the helper, so one question at the start is enough for all of these.
    pub asks_once: bool,
    /// The entry in the program list, for its picture.
    pub program: Option<ProgramId>,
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
    pub entry: Entry,
    /// As with the updates.
    asks_once: bool,
    /// What winget does not have.
    pub extra: Option<ShownExtra>,
    /// Its entry in the program list, for the picture of an app Janitor has no logo of.
    pub program: Option<ProgramId>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownExtra {
    page: String,
    /// Otherwise only its page is left.
    can: bool,
    /// Ids in winget of what is missing for it. Janitor can bring them.
    needs: Vec<&'static str>,
    /// Its installer shows a window and wants to be clicked through.
    window: bool,
    commands: Vec<String>,
}

/// The apps and skills that do not come through winget.
pub fn with_extras(mut apps: Vec<ShownEntry>, programs: &[Program]) -> Vec<ShownEntry> {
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
        extra: Some(ShownExtra {
            page: e.page.clone(),
            can: places.as_ref().is_some_and(|p| e.can(p)),
            needs: places.as_ref().map(|p| e.needs(p)).unwrap_or_default(),
            window: e.is_shown(),
            commands: e.commands(),
        }),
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

pub fn offer(apps: Vec<Entry>, rights: &Rights) -> Vec<ShownEntry> {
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
    if managers::Manager::of(&id).is_some_and(|(m, _)| m != managers::Manager::Store) {
        return Ok(None);
    }
    let about = catalog::about(&id).map_err(|e| e.to_string())?;
    known.remember_pages(about.as_ref().and_then(|a| Some((id, a.homepage.clone()?))));
    Ok(about)
}

#[tauri::command(async)]
pub fn open_homepage(known: State<Known>, id: String) -> Result<(), String> {
    let pages = known.pages.lock().unwrap_or_else(PoisonError::into_inner);
    let page = match (extras::find(&id), Row::by_key(&id)) {
        (Some(extra), _) => extra.page.as_str(),
        (_, Some(manager)) => manager.page,
        _ => pages.get(&id).ok_or("unknown")?,
    };
    std::process::Command::new("explorer.exe").arg(page).spawn().map(drop).map_err(|e| e.to_string())
}

pub fn remember(known: &Known, apps: &[Entry]) {
    let mut all = known.apps.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|old| !apps.iter().any(|new| new.id == old.id));
    all.extend_from_slice(apps);
}

#[tauri::command(async)]
pub fn start_update(handle: AppHandle, known: State<Known>, others: State<Others>, ids: Vec<String>, shown: bool) -> Result<(), String> {
    let mut all = known.updates.lock().unwrap_or_else(PoisonError::into_inner);
    // Tried again right after Janitor was opened: the updates have not been read yet.
    if ids.iter().any(|id| managers::Manager::of(id).is_none() && !all.iter().any(|u| u.id == *id)) {
        *all = catalog::updates().map_err(|e| e.to_string())?;
    }
    let of_winget: HashMap<String, Package> = all.iter().map(|u| (u.id.clone(), Package { shown, ..package(u) })).collect();
    // The others can take minutes, and the page with the updates waits for this lock.
    drop(all);
    others.catch_up(&ids.iter().filter_map(|id| managers::Manager::of(id)).collect::<Vec<_>>());
    let one = |id: &String| match managers::Manager::of(id) {
        Some((manager, name)) => others.to_renew(manager, name),
        None => of_winget.get(id).cloned(),
    };
    let chosen = ids.iter().filter_map(one).collect();
    start(handle, RunKind::Update, chosen)
}

#[tauri::command(async)]
pub fn start_install(
    handle: AppHandle, app: State<App>, known: State<Known>, others: State<Others>, ids: Vec<String>, shown: bool,
) -> Result<(), String> {
    // Clicked before winget had answered, or tried again after Janitor was opened. Until then it is not known
    // whether the helper can do it.
    let is_known = |id: &&str| known.apps.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|e| e.id == **id && e.scope.is_some());
    let elsewhere = |id: &str| extras::find(id).is_some() || managers::Manager::of(id).is_some();
    let missing: Vec<&str> = ids.iter().map(String::as_str).filter(|id| !elsewhere(id) && !is_known(id)).collect();
    if !missing.is_empty() {
        // If winget does not answer, the start itself says what is wrong.
        remember(&known, &catalog::entries(missing).unwrap_or_default());
    }
    let all = known.apps.lock().unwrap_or_else(PoisonError::into_inner);
    // Tried again from an earlier run.
    let before: Vec<_> = lock(&app.storage).runs().into_iter().flat_map(|r| r.items).collect();
    let one = |id: &String| match (extras::find(id), managers::Manager::of(id)) {
        (Some(extra), _) => Some(package_of(extra, shown)),
        (_, Some((manager, name))) => {
            let name_then = before.iter().find(|i| i.id == *id).map(|i| i.name.clone());
            others.to_install(manager, name).or_else(|| Some(Others::package(manager, name, name_then?)))
        }
        _ => all.iter().find(|e| e.id == *id).map(|e| Package { shown, ..new(e) }),
    };
    let chosen = ids.iter().filter_map(one).collect();
    drop(all);
    start(handle, RunKind::Install, chosen)
}

/// Everything else goes past winget, and then it does not have to be there.
fn needs_winget(id: &str) -> bool {
    extras::find(id).is_none() && managers::Manager::of(id).is_none_or(|(m, _)| m == managers::Manager::Store)
}

pub fn start(handle: AppHandle, kind: RunKind, packages: Vec<Package>) -> Result<(), String> {
    if packages.is_empty() {
        return Err("nothing".into());
    }
    let (id, at) = now();
    let window = packages.iter().any(|p| needs_winget(&p.id)).then(|| open_window(id)).transpose()?;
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
        if let Some(window) = &world.window {
            window.finish();
        }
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
    /// Only if winget has something to do in this run.
    window: Option<Window>,
    handle: AppHandle,
    /// Comes at the beginning, or once winget says that it needs these rights.
    helper: RefCell<Option<Helper>>,
}

fn nowhere() -> StartError {
    StartError::Windows(std::io::Error::from(std::io::ErrorKind::NotFound).into())
}

impl Winget {
    /// The one of this run, or `None` if there is none here.
    fn with_helper<T>(&self, work: impl FnOnce(&Helper) -> T) -> Result<Option<T>, StartError> {
        let mut helper = self.helper.borrow_mut();
        if helper.is_none() {
            *helper = self.handle.state::<Rights>().open().map_err(|Denied| StartError::Denied)?;
        }
        Ok(helper.as_ref().map(work))
    }
}

impl World for Winget {
    fn start(&self, attempt: &Attempt) -> Result<Box<dyn Job>, StartError> {
        match managers::Manager::of(&attempt.package.id) {
            Some((managers::Manager::Store, _)) | None => {}
            // Never without the helper: nobody else looks whether its folder is still safe.
            Some((managers::Manager::Choco, name)) => {
                let what = Chore::of(attempt.kind).ok_or_else(nowhere)?;
                let unsafe_now = || StartError::Windows(std::io::Error::from(std::io::ErrorKind::PermissionDenied).into());
                return match self.with_helper(|h| h.choco(what, name))? {
                    None | Some(Err(Refusal::NotMine(_))) => Err(unsafe_now()),
                    Some(result) => result.map_err(StartError::from),
                };
            }
            Some((manager, name)) => return act::start(attempt.kind, manager, name),
        }
        if let Some(extra) = extras::find(&attempt.package.id) {
            let moment = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
            let folder = std::env::temp_dir().join(format!("janitor-get-{}-{moment:x}", std::process::id()));
            return extra.start(Places::system().ok_or_else(nowhere)?, folder, move || is_there(extra));
        }
        if attempt.administrator {
            let id = &attempt.package.id;
            match self.with_helper(|h| if attempt.kind == RunKind::Install { h.install(id) } else { h.update(id) })? {
                None | Some(Err(Refusal::NotMine(_))) => {}
                Some(result) => return result.map_err(StartError::from),
            }
        }
        self.window.as_ref().ok_or_else(nowhere)?.start(attempt.arguments)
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

    fn folder(&self, kind: RunKind, package: &Package) -> Option<PathBuf> {
        match kind {
            // Anywhere else there would be two of them afterwards.
            RunKind::Update => self.program(package).1?.location.map(PathBuf::from),
            _ => own_folder(&package.name, package.scope),
        }
    }

    fn refresh(&self) -> Option<Box<dyn Job>> {
        self.window.as_ref()?.start(REFRESH).ok()
    }

    fn look(&self, id: &str) -> Result<(Option<String>, Option<String>), String> {
        if let Some(extra) = extras::find(id) {
            return Ok((is_there(extra).then(String::new), None));
        }
        if let Some((manager, name)) = managers::Manager::of(id).filter(|(m, _)| *m != managers::Manager::Store) {
            return managers::look(manager, name, &Here).map(|there| (there, None)).map_err(|t| t.note());
        }
        catalog::look(id).map_err(|e| e.to_string())
    }

    fn everything(&self) -> Vec<(String, String)> {
        scan(&Context::system()).programs.into_iter().map(|p| (p.id.to_string(), p.name)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_winget_and_the_store_need_winget() {
        assert!(needs_winget("Git.Git") && needs_winget("store:9NBLGGH4NNS1"));
        assert!(!needs_winget("npm:cowsay") && !needs_winget("choco:git") && !needs_winget("scoop:scoop"));
    }

    #[test]
    fn a_program_is_only_named_if_there_is_no_doubt() {
        let there = |key: &str| There { version: "1".into(), keys: vec![key.into()] };
        let node = serde_json::json!({
            "id": "hklm64:{N}", "name": "Node.js", "version": null, "publisher": null, "sizeKb": null,
            "sizeMeasured": false, "installed": null, "location": null, "command": null,
            "quietCommand": null, "iconSource": null, "kind": "msi", "group": "apps", "removal": "silent",
        });
        let programs = [serde_json::from_value::<Program>(node).unwrap()];
        let mut installed = HashMap::from([("openjs.nodejs.lts".to_string(), there("{N}")), ("git.git".into(), there("{G}"))]);
        assert_eq!(only_program(&installed, "openjs.nodejs", &programs), Some(programs[0].id.clone()));
        assert_eq!(only_program(&installed, "git.git", &programs), None);
        installed.insert("openjs.nodejs.24".into(), there("{M}"));
        assert_eq!(only_program(&installed, "openjs.nodejs", &programs), None);
    }
}
