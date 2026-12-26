//! Runs that change something. There is never more than one.

use crate::commands::App;
use crate::helper::{self, Rights};
use janitor_core::classify::{look_inside, RealFiles};
use janitor_core::environment::data_dir;
use janitor_core::merge::Context;
use janitor_core::model::{Program, ProgramId};
use janitor_core::refresh::lock;
use janitor_core::registry::Roots;
use janitor_core::run::{Answer, Run};
use janitor_helper::work::takes;
use janitor_removal::flow::{new_run, recover, Flow, Timing};
use janitor_removal::plan::{needs_helper, Windows};
use janitor_removal::preview::{self, Preview};
use janitor_removal::system::{state, Administrator, System, Vault};
use janitor_safety::backup::Backups;
use janitor_safety::search::Places;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Default)]
pub struct Runs {
    current: Mutex<Option<Run>>,
    answers: Mutex<Option<Sender<Answer>>>,
    /// Something short that is no run, by the backup it belongs to.
    aside: Mutex<Option<i64>>,
    /// The person wants to close Janitor and is being asked what becomes of the run.
    pub closing: AtomicBool,
}

/// As long as it lives, no run begins and nothing else happens aside.
pub struct Aside<'a>(&'a Runs);

impl Drop for Aside<'_> {
    fn drop(&mut self) {
        *open(&self.0.aside) = None;
    }
}

impl Runs {
    /// Only one run at a time. The answers of the person come through the channel.
    pub fn begin(&self, run: Run) -> Result<Receiver<Answer>, String> {
        let mut current = open(&self.current);
        if current.as_ref().is_some_and(|run| !run.finished()) || self.is_aside() {
            return Err("busy".into());
        }
        let (send, answers) = channel();
        *current = Some(run);
        *open(&self.answers) = Some(send);
        self.closing.store(false, Ordering::Relaxed);
        Ok(answers)
    }

    /// Does something short while no run is going on, and lets none begin meanwhile.
    pub fn alone<T>(&self, work: impl FnOnce() -> T) -> Option<T> {
        let current = open(&self.current);
        (!current.as_ref().is_some_and(|run| !run.finished()) && !self.is_aside()).then(work)
    }

    /// The same for something that may wait for Windows. The page can go on asking meanwhile.
    pub fn aside(&self, id: i64) -> Option<Aside<'_>> {
        self.alone(|| *open(&self.aside) = Some(id)).map(|()| Aside(self))
    }

    pub fn is_aside(&self) -> bool {
        open(&self.aside).is_some()
    }

    /// Whether the page still shows a run, over or not.
    pub fn is_shown(&self) -> bool {
        open(&self.current).is_some()
    }

    pub fn going_on(&self) -> bool {
        open(&self.current).as_ref().is_some_and(|run| !run.finished())
    }

    pub fn tell(&self, answer: Answer) {
        if let Some(answers) = &*open(&self.answers) {
            let _ = answers.send(answer);
        }
    }

    /// Whether this very run goes on, or something aside. The next one can begin right after it.
    pub fn is_on(&self, id: i64) -> bool {
        let run = open(&self.current).as_ref().is_some_and(|run| run.id == id && !run.finished());
        run || *open(&self.aside) == Some(id)
    }

    pub fn end(&self, id: i64) {
        // The next run may have begun already, its answers stay.
        if open(&self.current).as_ref().is_none_or(|run| run.id == id) {
            *open(&self.answers) = None;
        }
    }
}

fn open<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn backups() -> Backups {
    Backups::new(data_dir().join("Backups"), Places::system(), Roots::system())
}

struct Kept(Backups);

impl Vault for Kept {
    fn save(
        &self,
        id: i64,
        at: &str,
        programs: &[Program],
        step: &mut dyn FnMut(&ProgramId, u64, u64),
    ) -> Result<Vec<(ProgramId, String)>, String> {
        self.0.create(id, at, programs, step).map(|report| report.failed).map_err(|e| e.to_string())
    }

    fn clear_entry(&self, id: i64, program: &ProgramId) -> Result<(), String> {
        self.0.clear_entry(id, program).map_err(|e| e.code())
    }

    fn free(&self, program: &Program, all: &[Program]) -> bool {
        crate::packages::make_room(program, all)
    }
}

/// In the order the person chose them. Ids that are gone are left out.
fn chosen(app: &App, ids: &[ProgramId]) -> (Vec<Program>, Vec<Program>) {
    let all = lock(&app.storage).programs();
    let chosen = ids.iter().filter_map(|id| all.iter().find(|p| p.id == *id).cloned()).collect();
    (chosen, all)
}

#[tauri::command(async)]
pub fn preview_remove(app: State<App>, rights: State<Rights>, ids: Vec<ProgramId>) -> Preview {
    let (mut chosen, all) = chosen(&app, &ids);
    // The list may not have got that far yet, and here it counts whether a window opens.
    chosen.iter_mut().for_each(|p| look_inside(p, &RealFiles));
    let backups = backups();
    let rights = rights.usable().then(|| preview::Rights { takes: &takes, asks: rights.asks() });
    preview::preview(
        &chosen,
        &all,
        &Windows::built_in(),
        rights.as_ref(),
        &|p| backups.settings_kb(p),
        backups.free_kb(),
    )
}

#[tauri::command(async)]
pub fn start_remove(handle: AppHandle, app: State<App>, runs: State<Runs>, ids: Vec<ProgramId>) -> Result<(), String> {
    let (programs, _) = chosen(&app, &ids);
    if programs.is_empty() {
        return Err("nothing".into());
    }
    let (id, at) = now();
    let run = new_run(id, at, &programs);
    let answers = runs.begin(run.clone())?;
    crate::outside::watch(&handle, id);
    std::thread::spawn(move || {
        let Ok(helper) = helper::ask(&handle, &run, programs.iter().any(|p| needs_helper(p) || takes(p))) else { return };
        let world = System {
            context: Context::system(),
            vault: Kept(backups()),
            helper: helper.clone().map(|h| Box::new(h) as Box<dyn Administrator>),
        };
        let flow = Flow {
            world: &world,
            windows: &Windows::built_in(),
            timing: Timing::default(),
            answers: &answers,
            report: &mut |run| report(&handle, run),
        };
        flow.remove(run, &programs);
        if let Some(helper) = helper {
            crate::leftovers::sweep(&handle, &helper);
            helper.end();
        }
        handle.state::<Runs>().end(id);
        crate::commands::read_again(&handle);
    });
    Ok(())
}

/// Written down before it happens, so a crash can be looked at later.
pub fn report(app: &AppHandle, run: &Run) {
    let _ = lock(&app.state::<App>().storage).save_run(run);
    *open(&app.state::<Runs>().current) = Some(run.clone());
    let _ = app.emit("run", run);
}

#[tauri::command]
pub fn answer(runs: State<Runs>, answer: Answer) {
    runs.tell(answer);
}

#[tauri::command]
pub fn current_run(runs: State<Runs>) -> Option<Run> {
    open(&runs.current).clone()
}

/// The person has read the result.
#[tauri::command]
pub fn finish_run(app: AppHandle, runs: State<Runs>, rights: State<Rights>) {
    let mut current = open(&runs.current);
    if current.as_ref().is_some_and(Run::finished) {
        *current = None;
        rights.give_back();
        let _ = app.emit("run", None::<Run>);
    }
}

/// A run that was cut off shows up again with what really happened.
pub fn look_back(app: &AppHandle) {
    let state_of_app = app.state::<App>();
    let Some(run) = lock(&state_of_app.storage).runs().into_iter().next().filter(|run| !run.finished()) else { return };
    let context = Context::system();
    report(app, &recover(run, &|id| state(&context, id)));
}

#[tauri::command(async)]
pub fn close_program(app: State<App>, id: ProgramId) -> bool {
    let (chosen, all) = chosen(&app, &[id]);
    chosen.first().is_some_and(|p| preview::close(p, &all))
}

/// Only folders from our own list, never a path from the page.
#[tauri::command(async)]
pub fn open_folder(app: State<App>, id: ProgramId) -> Result<(), String> {
    let (programs, _) = chosen(&app, &[id]);
    let folder = programs.first().and_then(|p| p.location.as_deref()).ok_or("missing")?;
    if !Path::new(folder).is_dir() {
        return Err("missing".into());
    }
    std::process::Command::new("explorer.exe").arg(folder).spawn().map(drop).map_err(|e| e.to_string())
}

/// Milliseconds since 1970 as the number of a run, and the local time as text.
pub fn now() -> (i64, String) {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
    // SAFETY: plain call.
    let t = unsafe { GetLocalTime() };
    let at = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    (id, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn something_aside_and_a_run_keep_out_of_each_others_way() {
        let runs = Runs::default();
        let aside = runs.aside(5).unwrap();
        assert!(runs.is_on(5) && !runs.is_on(6) && !runs.going_on() && !runs.is_shown());
        assert!(runs.aside(6).is_none() && runs.alone(|| ()).is_none());
        assert_eq!(runs.begin(new_run(6, String::new(), &[])).err(), Some("busy".into()));
        drop(aside);
        assert!(!runs.is_aside() && runs.alone(|| ()).is_some());
        runs.begin(new_run(6, String::new(), &[])).unwrap();
        assert!(runs.aside(5).is_none() && runs.going_on() && runs.is_shown());
    }
}
