//! The apps of this PC in a file, and such a file from another PC.

use crate::commands::App;
use crate::helper::Rights;
use crate::managers::{once, switched_off, switched_on, Others};
use crate::packages::{offer, remember, with_extras, Known, ShownEntry};
use janitor_core::model::{Group, Program};
use janitor_core::refresh::lock;
use janitor_core::run::RunKind;
use janitor_packages::catalog::{self, Entry, Scope, There};
use janitor_packages::extras;
use janitor_packages::list::{self, Wanted};
use janitor_packages::managers::Manager;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use tauri::{AppHandle, Manager as _, State};
use windows::core::{w, HRESULT, HSTRING};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileSaveDialog, IFileSaveDialog, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    /// Its name without the folder.
    file: String,
    apps: usize,
    /// Programs that no manager knows, so another PC could not get them this way.
    left: Vec<String>,
    /// Managers that did not answer.
    silent: Vec<&'static str>,
    /// Managers that are there but switched off, so what they have is missing.
    off: Vec<&'static str>,
}

#[derive(Default)]
struct Gathered {
    apps: Vec<Wanted>,
    left: Vec<String>,
    silent: Vec<&'static str>,
    off: Vec<&'static str>,
}

/// Saves the chosen apps, or without any everything that is installed. Nothing if the person changed their mind.
#[tauri::command(async)]
pub fn save_list(
    handle: AppHandle, app: State<App>, known: State<Known>, others: State<Others>, ids: Vec<String>, name: String,
) -> Result<Option<Saved>, String> {
    let owner = handle.get_webview_window("main").and_then(|w| w.hwnd().ok()).map_or(0, |h| h.0 as isize);
    // The window of Windows needs a thread of its own kind.
    let asked = std::thread::spawn(move || ask_where(owner, &name)).join();
    let Some(file) = asked.map_err(|_| "unknown")?.map_err(|e| e.message())? else { return Ok(None) };
    let gathered = if ids.is_empty() { everything(&app, &known, &others) } else { chosen(&ids, &known, &others) };
    std::fs::write(&file, list::write(&gathered.apps)).map_err(|e| e.to_string())?;
    let file = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok(Some(Saved { file, apps: gathered.apps.len(), left: gathered.left, silent: gathered.silent, off: gathered.off }))
}

fn ask_where(owner: isize, name: &str) -> windows::core::Result<Option<PathBuf>> {
    // SAFETY: plain calls on a thread of our own, with texts that live until the end. The path is freed after reading.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("UniGetUI, Janitor"), pszSpec: w!("*.ubundle") }])?;
        dialog.SetDefaultExtension(w!("ubundle"))?;
        dialog.SetFileName(&HSTRING::from(name))?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM)?;
        match dialog.Show(Some(HWND(owner as *mut _))) {
            Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => return Ok(None),
            result => result?,
        }
        let text = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(HSTRING::from(text.to_string()?).to_os_string());
        CoTaskMemFree(Some(text.as_ptr().cast()));
        Ok(Some(path))
    }
}

fn everything(app: &App, known: &Known, others: &Others) -> Gathered {
    let programs = lock(&app.storage).programs();
    let answer = catalog::installed();
    let mut silent = if answer.is_err() { vec!["winget"] } else { vec![] };
    let installed = answer.unwrap_or_default();
    let names: HashMap<String, (String, String)> = known.names_of(installed.keys().map(String::as_str));
    let (mut apps, mut left) = of_winget(&installed, &names, &programs);
    let own: Vec<_> = extras::all().iter().filter(|e| is_own(e, &programs)).collect();
    // Some of these are in the list in their own way. And without winget nobody knows about the others.
    left.retain(|name| silent.is_empty() && !own.iter().any(|e| e.is_program(name)));
    apps.extend(own.iter().map(|e| wanted(&e.id, &e.name, "")));
    let parts = switched_on(app);
    // Some take half a minute, so all of them at once.
    let answers: Vec<_> = std::thread::scope(|scope| {
        let ask: Vec<_> = parts.into_iter().map(|(key, m)| (key, m, scope.spawn(move || others.read(m)))).collect();
        ask.into_iter().map(|(key, m, answer)| (key, m, answer.join())).collect()
    });
    for (key, manager, answer) in answers {
        let Ok(Ok(packages)) = answer else {
            silent.push(key);
            continue;
        };
        // Not what somebody built here, and not the manager itself: that one comes along when it is needed.
        let real = packages.into_iter().filter(|p| !p.foreign && manager.command(RunKind::Uninstall, &p.name).is_some());
        apps.extend(real.map(|p| wanted(&manager.id(&p.name), &p.name, &p.version)));
    }
    silent.dedup();
    Gathered { apps, left, silent, off: switched_off(app) }
}

fn is_own(extra: &extras::Extra, programs: &[Program]) -> bool {
    let names = programs.iter().map(|p| p.name.as_str());
    extra.comes() && extras::Places::system().is_some_and(|p| extra.is_there(&p, names))
}

fn wanted(id: &str, name: &str, version: &str) -> Wanted {
    Wanted { id: id.into(), name: name.into(), version: version.into() }
}

/// What winget has of the installed programs, and the names of those that nobody has. Drivers and runtimes are left
/// out: they belong to this PC, or they come along with the app that needs them.
fn of_winget(
    installed: &HashMap<String, There>, names: &HashMap<String, (String, String)>, programs: &[Program],
) -> (Vec<Wanted>, Vec<String>) {
    let is_app = |p: &Program| matches!(p.group, Group::Apps | Group::Games);
    let is_of = |there: &There, p: &Program| there.keys.iter().any(|k| k.eq_ignore_ascii_case(&p.id.name));
    let mut apps: Vec<_> = installed
        .iter()
        .filter(|(_, there)| programs.iter().find(|p| is_of(there, p)).is_none_or(is_app))
        .filter_map(|(id, there)| names.get(id).map(|(id, name)| wanted(id, name, &there.version)))
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    let known: Vec<_> = installed.iter().filter(|(id, _)| names.contains_key(*id)).map(|(_, there)| there).collect();
    let left = programs.iter().filter(|p| is_app(p) && !known.iter().any(|there| is_of(there, p)));
    (apps, left.map(|p| p.name.clone()).collect())
}

fn chosen(ids: &[String], known: &Known, others: &Others) -> Gathered {
    let names = known.names_of(ids.iter().map(String::as_str));
    let one = |id: &String| match (extras::find(id), Manager::of(id)) {
        (Some(extra), _) => Some(wanted(id, &extra.name, "")),
        (_, Some((manager, name))) => others.to_install(manager, name).map(|p| wanted(id, &p.name, p.to.as_deref().unwrap_or(""))),
        _ => names.get(&id.to_lowercase()).map(|(id, name)| wanted(id, name, "")),
    };
    Gathered { apps: ids.iter().filter_map(one).collect(), ..Gathered::default() }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedList {
    apps: Vec<ShownEntry>,
    ignored: Vec<String>,
    commands: bool,
}

/// `text` is what is in the file. The page has read it.
#[tauri::command(async)]
pub fn open_list(
    app: State<App>, known: State<Known>, others: State<Others>, rights: State<Rights>, text: String,
) -> Result<OpenedList, String> {
    let list::Opened { apps, mut ignored, commands } = list::read(&text).map_err(|e| e.note())?;
    let programs = lock(&app.storage).programs();
    let mut of_winget = apps.iter().filter(|a| extras::find(&a.id).is_none() && Manager::of(&a.id).is_none()).peekable();
    // Without this answer everything would look as if it was missing on this PC.
    let installed = if of_winget.peek().is_some() { catalog::installed().map_err(|_| "source")? } else { HashMap::new() };
    let of_winget = apps.iter().filter(|a| extras::find(&a.id).is_none() && Manager::of(&a.id).is_none());
    let names = known.names_of(of_winget.map(|a| a.id.as_str()));
    let own = with_extras(vec![], &programs);
    let there = there(&apps, &others);
    let entries: Vec<_> = apps.into_iter().filter_map(|a| {
        let entry = match (extras::find(&a.id), Manager::of(&a.id)) {
            (Some(_), _) => own.iter().find(|e| e.entry.id == a.id).map(|e| e.entry.clone()),
            (_, Some((manager, name))) => Some(of_manager(manager, name, &a, &others, &there)),
            // The name of the list of winget counts. The file could call it anything.
            _ => names.get(&a.id.to_lowercase()).map(|(id, name)| Entry {
                installed: installed.get(&a.id.to_lowercase()).map(|t| t.version.clone()),
                ..entry(id, name, &a.version)
            }),
        };
        if entry.is_none() {
            ignored.push(a.name);
        }
        entry
    }).collect();
    remember(&known, &entries.iter().filter(|e| Manager::of(&e.id).is_none() && extras::find(&e.id).is_none()).cloned().collect::<Vec<_>>());
    let mut shown = offer(entries, &rights);
    for one in &mut shown {
        one.program = known.entry_of(&one.entry.id, &programs);
        one.extra = own.iter().find(|e| e.entry.id == one.entry.id).and_then(|e| e.extra.clone());
    }
    Ok(OpenedList { apps: shown, ignored, commands })
}

fn entry(id: &str, name: &str, version: &str) -> Entry {
    let version = Some(version.to_string()).filter(|v| !v.is_empty());
    Entry { id: id.into(), name: name.into(), group: None, publisher: None, version, installed: None, scope: None }
}

/// Which of these packages are on this PC, by id. The Store only knows its apps one by one.
fn there(apps: &[Wanted], others: &Others) -> HashMap<String, String> {
    let all: Vec<_> = apps.iter().filter_map(|a| Some((a.id.as_str(), Manager::of(&a.id)?))).collect();
    let (store, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, (m, _))| *m == Manager::Store);
    let packages = once(rest.iter().map(|(_, (m, _))| *m), |m| others.packages(m).ok());
    let version = |m: &Manager, name: &str| packages.get(m)?.iter().find(|p| m.same(&p.name, name)).map(|p| p.version.clone());
    let mut found: HashMap<String, String> = rest.iter().filter_map(|(id, (m, name))| Some((id.to_string(), version(m, name)?))).collect();
    for some in store.chunks(6) {
        let look = |id: &str| catalog::look(id).ok()?.0;
        found.extend(once(some.iter().map(|(id, _)| *id), look).into_iter().map(|(id, version)| (id.to_string(), version)));
    }
    found
}

fn of_manager(manager: Manager, name: &str, wanted: &Wanted, others: &Others, there: &HashMap<String, String>) -> Entry {
    // An app of the Store has only a number, all others are called what they are.
    let title = if manager == Manager::Store { &wanted.name } else { name };
    others.found_in_list(manager, name, title, &wanted.version);
    let scope = match manager {
        Manager::Choco => Scope::Machine,
        Manager::Store => Scope::Unknown,
        _ => Scope::User,
    };
    let installed = there.get(&wanted.id).cloned();
    Entry { installed, scope: Some(scope), ..entry(&wanted.id, title, &wanted.version) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(id: &str, group: &str) -> Program {
        serde_json::from_value(serde_json::json!({
            "id": format!("hklm64:{id}"), "name": id.trim_matches(['{', '}']), "version": null, "publisher": null, "sizeKb": null,
            "sizeMeasured": false, "installed": null, "location": null, "command": null,
            "quietCommand": null, "iconSource": null, "kind": "msi", "group": group, "removal": "silent",
        })).unwrap()
    }

    #[test]
    fn the_list_has_the_apps_and_says_which_ones_nobody_knows() {
        let there = |key: &str| There { version: "1".into(), keys: vec![key.into()] };
        let installed = HashMap::from([
            ("git.git".to_string(), there("{git}")), ("microsoft.vcredist".into(), there("{runtime}")),
            ("a.gone".into(), there("{gone}")), ("b.unseen".into(), there("{nowhere}")),
        ]);
        let named = |id: &str| (id.to_lowercase(), (id.to_string(), id.split('.').next_back().unwrap().to_string()));
        let names = HashMap::from([named("Git.Git"), named("Microsoft.VCRedist"), named("B.Unseen")]);
        let programs = [program("{git}", "apps"), program("{runtime}", "runtimes"), program("{gone}", "apps"), program("{Own}", "games"), program("{gpu}", "drivers")];
        let (apps, left) = of_winget(&installed, &names, &programs);
        assert_eq!(apps, [wanted("Git.Git", "Git", "1"), wanted("B.Unseen", "Unseen", "1")]);
        assert_eq!(left, ["gone", "Own"]);
    }

    #[test]
    fn a_package_of_a_list_is_called_what_it_is_and_can_be_installed() {
        let others = Others::default();
        let liar = wanted("npm:evil", "Firefox", "1.0");
        let entry = of_manager(Manager::Npm, "evil", &liar, &others, &HashMap::new());
        assert_eq!((entry.id.as_str(), entry.name.as_str(), entry.version.as_deref()), ("npm:evil", "evil", Some("1.0")));
        assert_eq!(others.to_install(Manager::Npm, "evil").unwrap().id, "npm:evil");
        let app = of_manager(Manager::Store, "9NBLGGH4NNS1", &wanted("store:9NBLGGH4NNS1", "App Installer", ""), &others, &HashMap::new());
        assert_eq!((app.name.as_str(), app.version), ("App Installer", None));
    }
}
