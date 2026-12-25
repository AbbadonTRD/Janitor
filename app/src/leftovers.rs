//! What removed programs left behind. Shows it, clears what the person chose, and brings it back.

use crate::commands::App;
use crate::helper::{self, Denied, Rights};
use crate::outside;
use crate::removal::{backups, now, Runs};
use janitor_ai::{Question, Trouble};
use janitor_core::environment::{data_dir, display_language};
use janitor_core::merge::{scan, Context};
use janitor_core::model::ProgramId;
use janitor_core::refresh::lock;
use janitor_core::registry::Roots;
use janitor_core::run::{ItemState, Run};
use janitor_helper::client::Helper;
use janitor_helper::order::Keeping;
use janitor_safety::backup::Saved;
use janitor_safety::cabinet::Cabinet;
use janitor_safety::leftovers::{Find, Group, Kind};
use janitor_safety::search::Places;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use windows::Win32::System::SystemInformation::GetTickCount64;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leftovers {
    finds: Vec<Leftover>,
    /// Names of programs that Windows only finishes with after a restart.
    restart: Vec<String>,
    /// Windows asks once if something of the whole PC goes.
    asks_windows: bool,
}

#[derive(Serialize)]
struct Leftover {
    mark: String,
    /// Name of the program it belonged to.
    program: String,
    #[serde(flatten)]
    find: Find,
}

/// Something that lies where it was, and a code that says why.
#[derive(Serialize)]
pub struct Stayed {
    path: String,
    note: String,
}

/// What the own AI of the person says about one of them. Only text, it chooses nothing.
#[derive(Debug, PartialEq, Serialize)]
pub struct Said {
    mark: String,
    text: String,
}

/// Something that can come back.
#[derive(Serialize)]
pub struct Cleared {
    program: String,
    kind: Kind,
    path: String,
    kb: u64,
}

/// `None` where Janitor is not installed. Then there is no helper either.
fn cabinet() -> Option<Cabinet> {
    helper::kept().map(|folder| Cabinet::new(folder, Places::system(), Roots::system()))
}

/// Programs that Windows only finishes with after a restart, as long as there was none: id and name.
fn waiting(runs: &[Run], backup: i64, started: i64) -> Vec<(String, String)> {
    let run = runs.iter().find(|r| r.backup == Some(backup) && started < r.id);
    let items = run.into_iter().flat_map(|r| &r.items).filter(|i| i.state == ItemState::Restart);
    items.map(|i| (i.id.to_string(), i.name.clone())).collect()
}

fn waits(app: &App, backup: i64) -> Vec<(String, String)> {
    // SAFETY: plain call.
    let running = unsafe { GetTickCount64() };
    let started = now().0 - i64::try_from(running).unwrap_or(0);
    waiting(&lock(&app.storage).runs(), backup, started)
}

/// Each find once, sure ones first. `known` are the programs the helper wrote down before they went.
fn sorted(found: Vec<(ProgramId, String, Find)>, known: &dyn Fn(&ProgramId) -> bool) -> Vec<(ProgramId, String, Find)> {
    let mut all: Vec<(ProgramId, String, Find)> = Vec::new();
    for (id, name, find) in found {
        // Two programs of one vendor can lead to the same folder.
        if all.iter().any(|(_, _, f)| f.mark() == find.mark()) {
            continue;
        }
        let find = if find.machine && !known(&id) { find.out_of_reach("rights") } else { find };
        all.push((id, name, find));
    }
    all.sort_by_key(|(_, _, f)| f.group);
    all
}

fn look(app: &App, backup: i64) -> Result<Vec<(ProgramId, String, Find)>, String> {
    let backups = backups();
    let saved = backups.list().into_iter().find(|b| b.id == backup).ok_or("noBackup")?;
    let (all, cabinet, waits) = (scan(&Context::system()).programs, cabinet(), waits(app, backup));
    let ready = |id: &ProgramId| !waits.iter().any(|(w, _)| *w == id.to_string());
    let programs = saved.programs.into_iter().map(|p| p.program).filter(|p| ready(&p.id));
    // Still installed, or installed again: nothing of it is a leftover.
    let finds = |id: &ProgramId| backups.leftovers(backup, id, &all).unwrap_or_default();
    let found = programs.flat_map(|p| finds(&p.id).into_iter().map(move |f| (p.id.clone(), p.name.clone(), f)));
    Ok(sorted(found.collect(), &|id| cabinet.as_ref().is_some_and(|c| c.knows(backup, id))))
}

#[tauri::command(async)]
pub fn leftovers(app: State<App>, rights: State<Rights>, backup: i64) -> Result<Leftovers, String> {
    let finds = look(&app, backup)?;
    let machine = finds.iter().any(|(_, _, f)| f.machine && f.group != Group::Untouched);
    let show = |(_, program, find): (ProgramId, String, Find)| Leftover { mark: find.mark(), program, find };
    Ok(Leftovers {
        asks_windows: machine && rights.asks(),
        finds: finds.into_iter().map(show).collect(),
        restart: waits(&app, backup).into_iter().map(|(_, name)| name).collect(),
    })
}

/// Only names of files go along, never what is in them.
const NAMES: usize = 50;

/// Asks the own AI of the person about some of the unclear ones. Whatever it leaves out is missing.
#[tauri::command(async)]
pub fn explain_leftovers(app: State<App>, backup: i64, marks: Vec<String>) -> Result<Vec<Said>, Trouble> {
    let settings = lock(&app.storage).settings();
    if settings.ai.is_none() {
        return Err(Trouble::Off);
    }
    let finds = look(&app, backup).unwrap_or_default();
    let language = settings.language.clone().unwrap_or_else(display_language);
    let language = language.get(..2).unwrap_or("en");
    explain(&finds, &marks, |program, finds| crate::ai::explain(&settings, &Question { program, finds, language }))
}

/// One question for each program, and nothing but what is unclear is ever in it.
fn explain(
    finds: &[(ProgramId, String, Find)],
    marks: &[String],
    ask: impl Fn(&str, &[janitor_ai::Find]) -> Result<Vec<janitor_ai::Explained>, Trouble>,
) -> Result<Vec<Said>, Trouble> {
    let asked: Vec<_> = finds.iter().filter(|(_, _, f)| f.group == Group::Unclear && marks.contains(&f.mark())).collect();
    let mut said = Vec::new();
    for part in asked.chunk_by(|a, b| a.0 == b.0) {
        let find = |(id, (_, _, f)): (u32, &&(ProgramId, String, Find))| janitor_ai::Find {
            id,
            kind: format!("{:?}", f.kind).to_lowercase(),
            path: f.path.clone(),
            kb: f.kb,
            files: f.names(NAMES),
        };
        let question: Vec<_> = (0..).zip(part).map(find).collect();
        for answer in ask(&part[0].1, &question)? {
            if let Some((_, _, f)) = part.get(answer.id as usize) {
                said.push(Said { mark: f.mark(), text: answer.text });
            }
        }
    }
    Ok(said)
}

/// The helper for something short outside of a run. A no comes back as a code.
fn bring(app: &AppHandle) -> Result<Helper, String> {
    match app.state::<Rights>().open() {
        Ok(Some(helper)) => Ok(helper),
        Ok(None) => Err("needsSetup".into()),
        Err(Denied) => Err("denied".into()),
    }
}

/// It stays only as long as the result of a run is open, as after every run.
fn dismiss(app: &AppHandle, helper: &Helper) {
    sweep(app, helper);
    helper.end();
    if !app.state::<Runs>().is_shown() {
        app.state::<Rights>().give_back();
    }
}

/// Clears what the person chose. The list is made anew, and only what is found again goes.
#[tauri::command(async)]
pub fn clear_leftovers(
    handle: AppHandle,
    app: State<App>,
    runs: State<Runs>,
    backup: i64,
    marks: Vec<String>,
) -> Result<Vec<Stayed>, String> {
    let _aside = runs.aside(backup).ok_or("busy")?;
    let mut finds = look(&app, backup)?;
    finds.retain(|(_, _, f)| marks.contains(&f.mark()) && f.group != Group::Untouched);
    let (machine, own): (Vec<_>, Vec<_>) = finds.into_iter().partition(|(_, _, f)| f.machine);
    let shelf = backups().shelf(backup).map_err(|e| e.code())?;
    let mut stayed = Vec::new();
    let mut stays = |find: &Find, note: String| stayed.push(Stayed { path: find.path.clone(), note });
    // The question of Windows comes before anything has changed.
    let helper = (!machine.is_empty()).then(|| {
        outside::watch(&handle, backup);
        bring(&handle)
    });
    for (id, _, find) in &own {
        if let Err(e) = shelf.put(id, find) {
            stays(find, e.code());
        }
    }
    match helper {
        Some(Ok(helper)) => {
            for (id, _, find) in &machine {
                let order = Keeping::PutAway { id: id.to_string(), find: find.mark() };
                if let Err(why) = helper.keep(backup, order) {
                    stays(find, why);
                }
            }
            dismiss(&handle, &helper);
        }
        Some(Err(why)) => machine.iter().for_each(|(_, _, f)| stays(f, why.clone())),
        None => {}
    }
    refresh(handle);
    Ok(stayed)
}

/// Everything of a program that was cleared from this backup, back to where it was.
#[tauri::command(async)]
pub fn restore_leftovers(
    handle: AppHandle,
    runs: State<Runs>,
    backup: i64,
    program: String,
) -> Result<Vec<Stayed>, String> {
    let _aside = runs.aside(backup).ok_or("busy")?;
    let shelf = backups().shelf(backup).map_err(|e| e.code())?;
    let machine = cabinet().map_or(vec![], |c| c.list(backup));
    let machine: Vec<_> = machine.into_iter().filter(|k| k.program == program).collect();
    let helper = (!machine.is_empty()).then(|| {
        outside::watch(&handle, backup);
        bring(&handle)
    });
    let mut stayed = Vec::new();
    let mut stays = |path: String, note: String| stayed.push(Stayed { path, note });
    for kept in shelf.list().into_iter().filter(|k| k.program == program) {
        if let Err(e) = shelf.back(kept.number) {
            stays(kept.path, e.code());
        }
    }
    match helper {
        Some(Ok(helper)) => {
            for kept in machine {
                if let Err(why) = helper.keep(backup, Keeping::PutBack { number: kept.number }) {
                    stays(kept.path, why);
                }
            }
            dismiss(&handle, &helper);
        }
        Some(Err(why)) => machine.into_iter().for_each(|k| stays(k.path, why.clone())),
        None => {}
    }
    refresh(handle);
    Ok(stayed)
}

/// An entry may have gone or come back.
fn refresh(app: AppHandle) {
    std::thread::spawn(move || crate::commands::read_again(&app));
}

/// What was cleared, for the account and for the whole PC.
pub fn cleared(backup: &Saved) -> Vec<Cleared> {
    let machine = cabinet().map_or(vec![], |c| c.list(backup.id));
    let all = backup.cleared.iter().cloned().chain(machine);
    all.map(|k| Cleared { program: k.program, kind: k.kind, path: k.path, kb: k.kb }).collect()
}

/// Before a backup goes. After a no it stays, otherwise something would be left that nobody can reach.
pub fn forget(app: &AppHandle, backup: i64) -> Result<(), String> {
    // Notes alone wait for the next time the helper is there anyway.
    if cabinet().is_none_or(|c| c.list(backup).is_empty()) {
        return Ok(());
    }
    outside::watch(app, backup);
    let helper = bring(app)?;
    let done = helper.keep(backup, Keeping::Forget);
    dismiss(app, &helper);
    done
}

/// While the helper is there: what it kept for backups of this account that are gone.
pub fn sweep(app: &AppHandle, helper: &Helper) {
    let Some(cabinet) = cabinet() else { return };
    let mine: Vec<i64> = lock(&app.state::<App>().storage).runs().into_iter().filter_map(|r| r.backup).collect();
    let folder = data_dir().join("Backups");
    // Other accounts have backups too, and only they know about them.
    let gone = |b: &i64| mine.contains(b) && std::fs::symlink_metadata(folder.join(b.to_string())).is_err();
    for backup in cabinet.backups().into_iter().filter(gone) {
        let _ = helper.keep(backup, Keeping::Forget);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use janitor_core::model::Program;
    use janitor_removal::flow::new_run;
    use janitor_safety::guard::Protected;
    use janitor_safety::leftovers::{find, Traces};

    fn program(id: &str) -> Program {
        let json = serde_json::json!({
            "id": id, "name": id.to_uppercase(), "version": null, "publisher": null, "sizeKb": null,
            "sizeMeasured": false, "installed": null, "location": null, "command": null,
            "quietCommand": null, "iconSource": null, "kind": "other", "group": "apps", "removal": "silent",
        });
        serde_json::from_value(json).unwrap()
    }

    /// The person asks about what is unclear. Everything else is nobody's business, and so is an answer to it.
    #[test]
    fn an_ai_only_hears_of_what_is_unclear_and_was_asked() {
        let dir = tempfile::tempdir().unwrap();
        // Without a short name such as `RUNNER~1` in it, that is never a place of its own.
        let real = std::fs::canonicalize(dir.path()).unwrap().to_string_lossy().trim_start_matches(r"\\?\").to_string();
        let at = |path: &str| std::path::Path::new(&real).join(path);
        let find = |name: &str, files: &[&str]| {
            std::fs::create_dir_all(at(name)).unwrap();
            files.iter().for_each(|f| std::fs::write(at(name).join(f), "secret").unwrap());
            let traces = Traces { home: Some(at(name).to_string_lossy().into()), ..Traces::default() };
            let places = Places { protected: Protected { folders: vec![], trees: vec![] }, ..Places::system() };
            let found = find(&program(&format!("hkcu:{name}")), &traces, &[], &places);
            let found = found.into_iter().find(|f| f.path.ends_with(name)).unwrap();
            (format!("hkcu:{name}").parse().unwrap(), name.to_string(), found)
        };
        let finds = [
            find("janitor-sure", &["a.dll"]),
            find("janitor-one", &["notes.txt"]),
            find("janitor-two", &["cat.txt"]),
            find("janitor-quiet", &["dog.txt"]),
        ];
        let marks: Vec<String> = finds[..3].iter().map(|(_, _, f)| f.mark()).collect();
        let heard = std::cell::RefCell::new(Vec::new());
        let ask = |program: &str, finds: &[janitor_ai::Find]| {
            let files: Vec<_> = finds.iter().flat_map(|f| f.files.clone()).collect();
            heard.borrow_mut().push((program.to_string(), files));
            assert!(!format!("{finds:?}").contains("secret"));
            let say = |id: u32| janitor_ai::Explained { id, text: format!("about {program}") };
            Ok(vec![say(0), say(9)])
        };
        let said = explain(&finds, &marks, ask).unwrap();
        let of = |name: &str, file: &str| (name.to_string(), vec![file.to_string()]);
        assert_eq!(*heard.borrow(), [of("janitor-one", "notes.txt"), of("janitor-two", "cat.txt")]);
        let about = |i: usize, name: &str| Said { mark: marks[i].clone(), text: format!("about {name}") };
        assert_eq!(said, [about(1, "janitor-one"), about(2, "janitor-two")]);
        assert_eq!(explain(&finds, &marks, |_, _| Err(Trouble::Time)), Err(Trouble::Time));
    }

    #[test]
    fn nothing_is_a_leftover_before_the_restart_it_needs() {
        let mut run = new_run(1000, String::new(), &[program("hkcu:a"), program("hkcu:b")]);
        run.backup = Some(1000);
        run.items[0].state = ItemState::Restart;
        run.items[1].state = ItemState::Done;
        let runs = [run];
        // Windows has been running since before the run.
        assert_eq!(waiting(&runs, 1000, 900), [("hkcu:a".into(), "HKCU:A".into())]);
        assert!(waiting(&runs, 1000, 1100).is_empty());
        assert!(waiting(&runs, 7, 900).is_empty());
    }
}
