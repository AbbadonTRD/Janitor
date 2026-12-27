//! Package managers next to winget: which ones there are, what they have, and what can be found with them.

use crate::commands::App;
use crate::helper::Rights;
use crate::packages::{start, Known, ShownUpdate};
use janitor_core::model::ProgramId;
use janitor_core::refresh::lock;
use janitor_core::run::RunKind;
use janitor_packages::catalog::{Scope, Update};
use janitor_packages::managers::find::{freshen, has_linker, scoop_root, Spots};
use janitor_packages::managers::read::{Installed, Newer};
use janitor_packages::managers::rows::{Row, ROWS};
use janitor_packages::managers::web::{self, Hit};
use janitor_packages::managers::{installed, newer, search, Here, Manager, Outside, Trouble};
use janitor_packages::run::{arguments, Package};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::{AppHandle, State};

/// What they said last. Starting only takes what is in here.
#[derive(Default)]
pub struct Others {
    packages: Mutex<HashMap<Manager, Vec<Installed>>>,
    newer: Mutex<HashMap<Manager, Vec<Newer>>>,
    /// Everything that was found, by id, with its name and version.
    found: Mutex<HashMap<String, (String, String)>>,
}

fn open<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads outside of the lock, some take half a minute and the others must not wait for that.
fn keep<K: Hash + Eq, V: Clone>(kept: &Mutex<HashMap<K, V>>, key: K, read: impl FnOnce() -> Result<V, Trouble>) -> Result<V, Trouble> {
    let new = read()?;
    open(kept).insert(key, new.clone());
    Ok(new)
}

/// Asks about each one once, all at the same time. One that does not answer costs its time only once then, however
/// many of its packages are meant.
pub fn once<K: Copy + Eq + Hash + Send, T: Send>(all: impl IntoIterator<Item = K>, ask: impl Fn(K) -> Option<T> + Sync) -> HashMap<K, T> {
    let each: HashSet<K> = all.into_iter().collect();
    let ask = &ask;
    std::thread::scope(|scope| {
        let started: Vec<_> = each.into_iter().map(|key| (key, scope.spawn(move || ask(key)))).collect();
        started.into_iter().filter_map(|(key, answer)| Some((key, answer.join().ok()??))).collect()
    })
}

impl Others {
    pub fn read(&self, manager: Manager) -> Result<Vec<Installed>, Trouble> {
        keep(&self.packages, manager, || installed(manager, &Here))
    }

    pub fn packages(&self, manager: Manager) -> Result<Vec<Installed>, Trouble> {
        let known = open(&self.packages).get(&manager).cloned();
        known.map_or_else(|| self.read(manager), Ok)
    }

    /// With what was read last. The interface reads first, so nothing is asked twice.
    fn compare(&self, manager: Manager) -> Result<Vec<Newer>, Trouble> {
        let known = self.packages(manager)?;
        keep(&self.newer, manager, || newer(manager, &known, &Here))
    }

    pub fn package(manager: Manager, name: &str, title: String) -> Package {
        Package {
            id: manager.id(name),
            name: title,
            from: None,
            to: None,
            // Its packages are there for the whole PC, those of all others only for this account.
            scope: if manager == Manager::Choco { Scope::Machine } else { Scope::User },
            location: None,
            shown: false,
        }
    }

    /// Asks again about those that are not known, for another try right after Janitor was opened.
    pub fn catch_up(&self, wanted: &[(Manager, &str)]) {
        let known = |m: &Manager, name: &str| open(&self.newer).get(m).is_some_and(|all| all.iter().any(|n| n.name == name));
        let missing: Vec<Manager> = wanted.iter().filter(|(m, name)| !known(m, name)).map(|(m, _)| *m).collect();
        once(missing, |m| self.compare(m).ok());
    }

    pub fn to_renew(&self, manager: Manager, name: &str) -> Option<Package> {
        let one = open(&self.newer).get(&manager)?.iter().find(|n| n.name == name).cloned()?;
        Some(Package { from: Some(one.from), to: Some(one.to), ..Self::package(manager, name, name.into()) })
    }

    /// What was found, and what Janitor itself brings.
    pub fn to_install(&self, manager: Manager, name: &str) -> Option<Package> {
        if (manager, name) == (Manager::Scoop, "scoop") {
            return Some(Self::package(manager, name, "Scoop".into()));
        }
        if manager == Manager::Wsl {
            return Some(Self::package(manager, name, name.into()));
        }
        let (title, version) = open(&self.found).get(&manager.id(name)).cloned()?;
        Some(Package { to: Some(version).filter(|v| !v.is_empty()), ..Self::package(manager, name, title) })
    }

    fn to_remove(&self, manager: Manager, name: &str) -> Option<Package> {
        // The registry may write it in another way than this PC, and somebody can click on either.
        let one = self.packages(manager).ok()?.into_iter().find(|p| manager.same(&p.name, name))?;
        manager.command(RunKind::Uninstall, &one.name)?;
        Some(Package { from: Some(one.version), ..Self::package(manager, &one.name, one.name.clone()) })
    }

    /// A package that stands in an opened list, so that it can be installed.
    pub fn found_in_list(&self, manager: Manager, name: &str, title: &str, version: &str) {
        open(&self.found).insert(manager.id(name), (title.into(), version.into()));
    }

    /// What one of them finds can be installed with all that have the same source.
    fn remember(&self, manager: Manager, hits: &[ShownHit]) {
        let mut found = open(&self.found);
        for hit in hits {
            let Some((_, name)) = Manager::of(&hit.id) else { continue };
            found.extend(manager.family().iter().map(|m| (m.id(name), (hit.name.clone(), hit.version.clone()))));
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownManager {
    key: &'static str,
    there: bool,
    on: bool,
    /// The managers behind this row that are on the PC, as they stand in the ids of their packages.
    parts: Vec<&'static str>,
    /// Ids of what Janitor installs to have it.
    gets: Vec<&'static str>,
    /// The same as commands.
    commands: Vec<String>,
    /// Only where it matters: the folder it goes to.
    folder: Option<String>,
    /// `linux` or `linker`: what is missing on this PC to work with it.
    needs: Option<&'static str>,
}

/// As somebody switched it, or as Janitor thinks best.
fn is_on(row: &Row, switched: &BTreeMap<String, bool>) -> bool {
    switched.get(row.key).copied().unwrap_or_else(|| row.by_itself())
}

fn shown(row: &Row, spots: &Spots, switched: &BTreeMap<String, bool>) -> ShownManager {
    let there = row.there(spots);
    let gets = row.gets(spots);
    let command = |id: &&str| command_of(RunKind::Install, id);
    let scoop = row.key == "scoop";
    let needs = match row.key {
        _ if row.in_linux() && spots.linux.is_none() => Some("linux"),
        "cargo" if !has_linker(spots) => Some("linker"),
        _ => None,
    };
    ShownManager {
        key: row.key,
        there: !there.is_empty(),
        on: is_on(row, switched) && !there.is_empty(),
        parts: there.iter().map(|m| m.key()).collect(),
        commands: gets.iter().filter_map(command).collect(),
        gets,
        folder: scoop.then(|| scoop_root(spots).display().to_string()),
        needs,
    }
}

/// Only looks for files, so it is quick and starts nothing.
#[tauri::command(async)]
pub fn managers(app: State<App>) -> Vec<ShownManager> {
    freshen();
    let switched = app.settings().managers;
    let Some(spots) = Spots::system() else { return vec![] };
    ROWS.iter().map(|r| shown(r, &spots, &switched)).collect()
}

/// All that somebody uses, with the row they stand in. Not the Store: its apps are programs like all others.
pub fn switched_on(app: &App) -> Vec<(&'static str, Manager)> {
    freshen();
    let switched = app.settings().managers;
    let Some(spots) = Spots::system() else { return vec![] };
    let on = ROWS.iter().filter(|r| r.key != "store" && is_on(r, &switched));
    on.flat_map(|r| r.there(&spots).into_iter().map(|m| (r.key, m))).collect()
}

/// Those that are there and that nobody uses, so nothing of them is in a list either.
pub fn switched_off(app: &App) -> Vec<&'static str> {
    let switched = app.settings().managers;
    let Some(spots) = Spots::system() else { return vec![] };
    ROWS.iter().filter(|r| !["store", "winget"].contains(&r.key) && !is_on(r, &switched) && !r.there(&spots).is_empty()).map(|r| r.key).collect()
}

/// Those of a row that are there. An unknown row is a mistake of the interface.
fn parts(key: &str) -> Result<Vec<Manager>, String> {
    let row = Row::by_key(key).ok_or("unknown")?;
    freshen();
    let there = Spots::system().map(|s| row.there(&s)).unwrap_or_default();
    if there.is_empty() { Err(Trouble::Missing.note()) } else { Ok(there) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPackage {
    id: String,
    name: String,
    version: String,
    /// Not from its registry, so there is nothing to compare it with.
    foreign: bool,
    /// Not the manager itself, for example.
    can_go: bool,
}

#[tauri::command(async)]
pub fn manager_packages(others: State<Others>, key: String) -> Result<Vec<ShownPackage>, String> {
    let mut all = Vec::new();
    // Apps of the Store stand in the program list like all others.
    for manager in parts(&key)?.into_iter().filter(|m| *m != Manager::Store) {
        all.extend(others.read(manager).map_err(|t| t.note())?.into_iter().map(|p| ShownPackage {
            id: manager.id(&p.name),
            can_go: manager.command(RunKind::Uninstall, &p.name).is_some(),
            name: p.name,
            version: p.version,
            foreign: p.foreign,
        }));
    }
    Ok(all)
}

#[tauri::command(async)]
pub fn manager_updates(others: State<Others>, rights: State<Rights>, key: String) -> Result<Vec<ShownUpdate>, String> {
    let mut all = Vec::new();
    for manager in parts(&key)?.into_iter().filter(|m| *m != Manager::Store) {
        let found = others.compare(manager).map_err(|t| t.note())?;
        // What this manager does not renew would only be a dead button.
        let found = found.into_iter().filter(|n| manager.command(RunKind::Update, &n.name).is_some());
        all.extend(found.map(|n| ShownUpdate {
            update: Update {
                id: manager.id(&n.name),
                source: manager.key().into(),
                name: n.name,
                from: n.from,
                to: n.to,
                scope: if manager == Manager::Choco { Scope::Machine } else { Scope::User },
                unknown_version: false,
                keys: vec![],
                location: None,
            },
            running: vec![],
            asks_once: manager == Manager::Choco && rights.usable(),
            program: None,
        }));
    }
    Ok(all)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownHit {
    id: String,
    name: String,
    version: String,
    text: String,
    maker: Option<String>,
    /// How often it was loaded, where somebody counts that.
    loads: Option<u64>,
    asks_once: bool,
}

fn hit(manager: Manager, h: Hit, usable: bool) -> ShownHit {
    // Only the Store has names that differ from the ids.
    let (name, text) = if manager == Manager::Store { (h.text, String::new()) } else { (h.name.clone(), h.text) };
    ShownHit {
        id: manager.id(&h.name),
        name,
        text,
        version: h.version,
        maker: h.maker,
        loads: h.loads,
        asks_once: manager == Manager::Choco && usable,
    }
}

#[tauri::command(async)]
pub fn manager_search(
    known: State<Known>, others: State<Others>, rights: State<Rights>, key: String, query: String,
) -> Result<Vec<ShownHit>, String> {
    let manager = *parts(&key)?.first().ok_or("unknown")?;
    let found = search(manager, &query, &Here).map_err(|t| t.note())?;
    let pages: Vec<_> = found.iter().flat_map(|h| manager.family().iter().map(|m| (m.id(&h.name), h.page.clone()))).collect();
    known.remember_pages(pages.into_iter().filter(|(_, page)| page.starts_with("https://")));
    let shown: Vec<_> = found.into_iter().map(|h| hit(manager, h, rights.usable())).collect();
    others.remember(manager, &shown);
    Ok(shown)
}

/// Whether there is a program in this package. Nothing if nobody can say it.
#[tauri::command(async)]
pub fn package_has_program(id: String, version: String) -> Option<bool> {
    let (manager, name) = Manager::of(&id)?;
    web::has_program(&Here.fetch(&web::program_address(manager, name, &version)?).ok()??)
}

/// The program to remove if somebody wants to be rid of a manager.
#[tauri::command(async)]
pub fn manager_program(app: State<App>, known: State<Known>, key: String) -> Option<ProgramId> {
    let start = Row::by_key(&key)?.comes_with()?;
    let programs = lock(&app.storage).programs();
    known.only_program(start, &programs)
}

/// What Janitor would tell which program.
fn command_of(kind: RunKind, id: &str) -> Option<String> {
    if let Some((manager, name)) = Manager::of(id) {
        return manager.command(kind, name).map(|c| c.to_string());
    }
    let package = Package {
        id: id.into(), name: String::new(), from: None, to: None, scope: Scope::Unknown, location: None, shown: false,
    };
    arguments(kind, &package, false).map(|line| format!("winget {line}"))
}

#[tauri::command(async)]
pub fn package_command(kind: RunKind, id: String) -> Option<String> {
    command_of(kind, &id)
}

#[tauri::command(async)]
pub fn start_uninstall(handle: AppHandle, others: State<Others>, ids: Vec<String>) -> Result<(), String> {
    let chosen = ids.iter().filter_map(|id| Manager::of(id)).filter_map(|(m, name)| others.to_remove(m, name)).collect();
    start(handle, RunKind::Uninstall, chosen)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(name: &str) -> Installed {
        Installed { name: name.into(), version: "1.0".into(), foreign: false }
    }

    #[test]
    fn a_row_follows_its_switch_but_only_if_it_is_there() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(r"chocolatey\bin\choco.exe");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut spots = Spots { data: folder.path().into(), programs: folder.path().into(), ..Default::default() };
        let row = Row::by_key("choco").unwrap();
        let on = |spots: &Spots, switched: &[(&str, bool)]| {
            let switched = switched.iter().map(|(k, on)| (k.to_string(), *on)).collect();
            let shown = shown(row, spots, &switched);
            (shown.there, shown.on)
        };
        assert_eq!(on(&spots, &[("choco", true)]), (false, false));
        assert_eq!(shown(row, &spots, &BTreeMap::new()).gets, ["Chocolatey.Chocolatey"]);
        std::fs::write(file, "x").unwrap();
        assert_eq!((on(&spots, &[]), on(&spots, &[("choco", true)])), ((true, false), (true, true)));
        spots.linux = None;
        assert_eq!(shown(Row::by_key("snap").unwrap(), &spots, &BTreeMap::new()).needs, Some("linux"));
        assert_eq!(shown(Row::by_key("cargo").unwrap(), &spots, &BTreeMap::new()).needs, Some("linker"));
    }

    /// Thirty packages of a manager that hangs would else take thirty times as long.
    #[test]
    fn each_manager_is_asked_once_and_all_at_the_same_time() {
        let asked = Mutex::new(Vec::new());
        let start = std::time::Instant::now();
        let answers = once([Manager::Npm, Manager::Pip, Manager::Npm, Manager::Cargo, Manager::Npm], |m| {
            open(&asked).push(m);
            std::thread::sleep(std::time::Duration::from_millis(300));
            (m != Manager::Pip).then_some(m.key())
        });
        assert!(start.elapsed().as_millis() < 800, "{:?}", start.elapsed());
        assert_eq!(answers, HashMap::from([(Manager::Npm, "npm"), (Manager::Cargo, "cargo")]));
        assert_eq!(open(&asked).len(), 3);
    }

    #[test]
    fn only_what_was_found_can_be_installed() {
        let others = Others::default();
        assert!(others.to_install(Manager::Npm, "cowsay").is_none());
        let found = hit(Manager::Npm, Hit { name: "cowsay".into(), version: "1.6.0".into(), text: "says".into(), maker: None, loads: Some(5), page: String::new() }, true);
        others.remember(Manager::Npm, &[found]);
        for manager in [Manager::Npm, Manager::Pnpm, Manager::Bun] {
            let package = others.to_install(manager, "cowsay").unwrap();
            assert_eq!((package.id, package.to.as_deref()), (manager.id("cowsay"), Some("1.6.0")));
        }
        assert!(others.to_install(Manager::Cargo, "cowsay").is_none());
        assert_eq!(others.to_install(Manager::Scoop, "scoop").unwrap().name, "Scoop");
    }

    #[test]
    fn a_manager_does_not_remove_itself() {
        let others = Others::default();
        open(&others.packages).insert(Manager::Npm, vec![thing("npm"), thing("cowsay")]);
        assert!(others.to_remove(Manager::Npm, "npm").is_none());
        assert_eq!(others.to_remove(Manager::Npm, "cowsay").unwrap().from.as_deref(), Some("1.0"));
        assert!(others.to_remove(Manager::Npm, "left-pad").is_none());
        // The registry says `GitVersion.Tool`.
        open(&others.packages).insert(Manager::Dotnet, vec![thing("gitversion.tool")]);
        assert_eq!(others.to_remove(Manager::Dotnet, "GitVersion.Tool").unwrap().id, "dotnet:gitversion.tool");
    }

    #[test]
    fn only_chocolatey_is_there_for_the_whole_pc() {
        use janitor_packages::run::for_helper;
        for manager in Manager::ALL {
            let package = Others::package(manager, "abc", "abc".into());
            assert_eq!(for_helper(&package), manager == Manager::Choco, "{manager:?}");
        }
    }

    #[test]
    fn an_app_of_the_store_has_a_name_of_its_own() {
        let app = Hit { name: "9NBLGGH4NNS1".into(), version: String::new(), text: "App Installer".into(), maker: None, loads: None, page: String::new() };
        let shown = hit(Manager::Store, app, true);
        assert_eq!((shown.id.as_str(), shown.name.as_str(), shown.text.as_str()), ("store:9NBLGGH4NNS1", "App Installer", ""));
        assert!(command_of(RunKind::Install, &shown.id).unwrap().contains("--source msstore"));
        assert!(command_of(RunKind::Install, "Git.Git").unwrap().starts_with("winget install --id Git.Git --exact --source winget"));
    }
}
