//! The two sides of the work: the window asks, the second process with administrator rights does it.

use crate::payload;
use crate::place::{Failure, Place, REMOVER};
use janitor_core::location::is_inside;
use janitor_helper::order::{read, write};
use janitor_helper::pipe::{connect, Listener, Process};
use janitor_helper::trust::is_administrator;
use janitor_removal::process::{ask_to_close, image, processes, StartError, Tree};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};

/// The first argument of the process that does the work.
pub const WORK: &str = "work";
/// From the click on Yes until the other process is there.
const COMES_WITHIN: Duration = Duration::from_secs(30);
/// For Janitor to close and its helper to end.
const CLOSES_WITHIN: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Install { desktop: bool },
    Remove,
}

impl Task {
    pub fn word(self) -> &'static str {
        match self {
            Task::Install { desktop: false } => "install",
            Task::Install { desktop: true } => "install-desktop",
            Task::Remove => "remove",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        [Task::Install { desktop: false }, Task::Install { desktop: true }, Task::Remove]
            .into_iter()
            .find(|task| task.word() == word)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Message {
    Step(f32),
    Done,
    Failed(Failure),
}

/// What the person hears if it did not work out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Stopped {
    Denied { why: Denied },
    Failed(Failure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Denied {
    Denied,
}

/// Programs that run from the folder, except this setup and its other half.
fn running(folder: &Path) -> Vec<u32> {
    let folder = folder.to_string_lossy();
    let ours = |id: u32| {
        image(id).is_some_and(|path| {
            is_inside(&path, &folder) && !path.to_lowercase().ends_with(&format!(r"\{REMOVER}"))
        })
    };
    processes().iter().map(|p| p.id).filter(|&id| ours(id)).collect()
}

pub fn is_open(folder: &Path) -> bool {
    !running(folder).is_empty()
}

fn wait_until_closed(folder: &Path) -> bool {
    let start = Instant::now();
    while is_open(folder) {
        if start.elapsed() > CLOSES_WITHIN {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// What happens right now, for the page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Windows asks the person.
    Asking,
    /// They agreed. 0 to 1.
    Working(f32),
}

/// From the window.
pub fn run(task: Task, folder: &Path, step: &mut dyn FnMut(Phase)) -> Result<(), Stopped> {
    let failed = |e: &dyn std::fmt::Display| Stopped::Failed(Failure::Windows(e.to_string()));
    // Like a click on the X. If Janitor is busy it asks the person, and then this has to wait.
    ask_to_close(&running(folder));
    if !wait_until_closed(folder) {
        return Err(Stopped::Failed(Failure::Open));
    }
    step(Phase::Asking);
    let me = std::env::current_exe().map_err(|e| failed(&e))?;
    let listener = Listener::new().map_err(|e| failed(&e))?;
    let arguments = format!("{WORK} {} {}", listener.name(), task.word());
    let worker = Tree::start_as_administrator(&me.to_string_lossy(), &arguments).map_err(|e| match e {
        StartError::Denied => Stopped::Denied { why: Denied::Denied },
        StartError::Windows(e) => failed(&e),
    })?;
    let mut pipe =
        listener.accept(worker.id(), &|| worker.exit_code().is_none(), COMES_WITHIN).map_err(|e| failed(&e))?;
    step(Phase::Working(0.0));
    loop {
        match read(&mut pipe).map_err(|e| failed(&e))? {
            Message::Step(done) => step(Phase::Working(done)),
            Message::Done => return Ok(()),
            Message::Failed(why) => return Err(Stopped::Failed(why)),
        }
    }
}

/// In the process with administrator rights. The arguments come from anybody, so they only choose
/// between fixed words.
pub fn work(arguments: &[String]) -> Result<(), i32> {
    // SAFETY: plain call.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|_| 1)?;
    if !is_administrator() {
        return Err(2);
    }
    let [name, word] = arguments else { return Err(4) };
    let task = Task::from_word(word).ok_or(4)?;
    let me = std::env::current_exe().map_err(|_| 3)?;
    // Without the window nobody would hear what happens, so then nothing does.
    let mut line = connect(name, &|id| Process::of(id, &me).is_some()).map_err(|_| 6)?;
    let result = carry_out(task, &mut |done| {
        // A window that is gone does not stop what has begun.
        let _ = write(&mut line, &Message::Step(done));
    });
    let _ = write(&mut line, &result.clone().map_or_else(Message::Failed, |()| Message::Done));
    result.map_err(|_| 7)
}

fn carry_out(task: Task, step: &mut dyn FnMut(f32)) -> Result<(), Failure> {
    let place = Place::system()?;
    if !wait_until_closed(&place.folder) {
        return Err(Failure::Open);
    }
    match task {
        Task::Install { desktop } => {
            let files = payload::files().ok_or_else(|| Failure::Windows("nothing to install".into()))?;
            place.install(&files, desktop, payload::VERSION, step)
        }
        Task::Remove => place.remove(step),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_only_its_own_words() {
        for task in [Task::Install { desktop: false }, Task::Install { desktop: true }, Task::Remove] {
            assert_eq!(Task::from_word(task.word()), Some(task));
        }
        for word in ["", "Install", "install ", r"C:\a.exe", "remove-all"] {
            assert_eq!(Task::from_word(word), None);
        }
    }

    #[test]
    fn does_nothing_without_rights() {
        if !is_administrator() {
            assert_eq!(work(&["janitor-0".into(), "remove".into()]), Err(2));
        }
    }

    #[test]
    fn both_sides_understand_each_other() {
        let failed = Message::Failed(Failure::Place("x".into()));
        for message in [Message::Step(0.5), Message::Done, Message::Failed(Failure::Open), failed] {
            let mut line = Vec::new();
            write(&mut line, &message).unwrap();
            assert_eq!(read::<Message>(&mut &line[..]).unwrap(), message);
        }
    }

    #[test]
    fn the_page_gets_one_reason() {
        let text = |s: &Stopped| serde_json::to_string(s).unwrap();
        assert_eq!(text(&Stopped::Denied { why: Denied::Denied }), r#"{"why":"denied"}"#);
        assert_eq!(text(&Stopped::Failed(Failure::Open)), r#"{"why":"open"}"#);
        assert_eq!(text(&Stopped::Failed(Failure::Windows("x".into()))), r#"{"why":"windows","what":"x"}"#);
    }
}
