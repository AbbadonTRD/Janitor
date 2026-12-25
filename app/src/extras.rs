//! Memory, files nobody misses, and what the app has done and saved so far.

use crate::commands::App;
use crate::leftovers::{cleared, forget, Cleared};
use crate::removal::{backups, now, Runs};
use janitor_core::model::ProgramId;
use janitor_core::refresh::lock;
use janitor_core::run::Run;
use janitor_removal::memory::used;
use janitor_removal::process::processes;
use janitor_removal::system::system_folder;
use janitor_safety::junk::{self, Cleaned, Junk, Kind, Places};
use serde::Serialize;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

/// Goes up with every change, so an old watcher notices that it is over.
#[derive(Default)]
pub struct Watch(AtomicU32);

/// Sends the event `memory` every 3 seconds until it is called with `false`.
#[tauri::command]
pub fn watch_memory(handle: AppHandle, watch: State<Watch>, on: bool) {
    let mine = watch.0.fetch_add(1, Ordering::SeqCst) + 1;
    if !on {
        return;
    }
    std::thread::spawn(move || {
        while handle.state::<Watch>().0.load(Ordering::SeqCst) == mine {
            let programs = lock(&handle.state::<App>().storage).programs();
            let _ = handle.emit("memory", used(&programs));
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}

fn open_files() -> Vec<String> {
    processes().into_iter().map(|p| p.name).collect()
}

#[tauri::command(async)]
pub fn junk() -> Result<Vec<Junk>, String> {
    Ok(junk::find(&Places::system().ok_or("folders")?, &open_files()))
}

/// Never while something is installed or removed: its files may lie in the temporary folder.
#[tauri::command(async)]
pub fn clean(runs: State<Runs>, ids: Vec<Kind>) -> Result<Cleaned, String> {
    let places = Places::system().ok_or("folders")?;
    runs.alone(|| junk::clean(&places, &open_files(), &ids)).ok_or_else(|| "busy".into())
}

#[tauri::command(async)]
pub fn history(app: State<App>) -> Vec<Run> {
    lock(&app.storage).runs()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBackup {
    id: i64,
    at: String,
    size_kb: u64,
    programs: Vec<ShownProgram>,
    /// Leftovers that can come back.
    cleared: Vec<Cleared>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownProgram {
    id: ProgramId,
    name: String,
    version: Option<String>,
    has_settings: bool,
    restored: bool,
    installed: bool,
}

#[tauri::command(async)]
pub fn list_backups(app: State<App>) -> Vec<ShownBackup> {
    let installed = lock(&app.storage).programs();
    let show = |p: janitor_safety::backup::SavedProgram| ShownProgram {
        // A new version often has a new id, its name mostly stays.
        installed: installed.iter().any(|i| i.id == p.program.id || i.name.eq_ignore_ascii_case(&p.program.name)),
        id: p.program.id,
        name: p.program.name,
        version: p.program.version,
        has_settings: p.has_settings,
        restored: p.restored,
    };
    let saved = backups().list().into_iter();
    saved
        .map(|b| ShownBackup {
            cleared: cleared(&b),
            id: b.id,
            at: b.at,
            size_kb: b.size_kb,
            programs: b.programs.into_iter().map(show).collect(),
        })
        .collect()
}

#[tauri::command(async)]
pub fn restore_settings(runs: State<Runs>, backup: i64, program: ProgramId) -> Result<(), String> {
    let done = runs.alone(|| backups().restore_settings(backup, &program)).ok_or("busy")?;
    done.map_err(|e| e.code())
}

#[tauri::command(async)]
pub fn delete_backup(handle: AppHandle, runs: State<Runs>, id: i64) -> Result<(), String> {
    let _aside = runs.aside(id).ok_or("busy")?;
    forget(&handle, id)?;
    backups().delete(id).map_err(|e| e.code())
}

/// The window of Windows that goes back to a restore point. It asks for permission itself.
#[tauri::command(async)]
pub fn open_restore() -> Result<(), String> {
    let program = format!(r"{}\rstrui.exe", system_folder());
    std::process::Command::new("explorer.exe").arg(program).spawn().map(drop).map_err(|e| e.to_string())
}

/// Once per start. Without a wish in the settings after 30 days.
pub fn expire(app: &AppHandle) {
    if let Some(days) = app.state::<App>().settings().keep_backups {
        let today = now().1;
        app.state::<Runs>().alone(|| backups().expire(&today[..10], days));
    }
}
