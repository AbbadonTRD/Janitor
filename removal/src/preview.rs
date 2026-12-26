//! What a person should know before the click. Only reads.

use crate::plan::{full_path, groups, needs_administrator, needs_helper, step, Step, Windows};
use crate::process::{ask_to_close, ask_to_end, end, image, processes, windows_of};
use crate::system::system_folder;
use janitor_core::command::split;
use janitor_core::location::{clean, folder_of, is_inside, is_program_folder, Protected};
use janitor_core::model::{Kind, Program, Removal};
use serde::Serialize;
use std::time::{Duration, Instant};
use windows::core::{Free, HSTRING, PCWSTR};
use windows::Win32::System::LibraryLoader::{
    FindResourceW, LoadLibraryExW, LoadResource, LockResource, SizeofResource, LOAD_LIBRARY_AS_DATAFILE,
    LOAD_LIBRARY_AS_IMAGE_RESOURCE,
};
use windows::Win32::UI::WindowsAndMessaging::RT_MANIFEST;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub items: Vec<Item>,
    /// How many windows of others will open.
    pub windows: usize,
    pub needed_kb: u64,
    pub free_kb: u64,
    /// Windows will ask for permission before anything happens.
    pub asks_windows: bool,
    /// Windows is asked for a restore point after the backup. Only the helper can do that.
    pub restore_point: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub removal: Removal,
    pub settings_kb: Option<u64>,
    /// Names of its programs that are open right now.
    pub running: Vec<String>,
    /// Windows asks for this one alone, on top of the question at the start.
    pub asks_again: bool,
    /// Programs that go along or that nobody can remove afterwards, because their uninstaller lies in its folder.
    pub others: Vec<String>,
    /// `needsSetup`, `driveMissing` or `noCommand`.
    pub blocked: Option<&'static str>,
}

/// What the helper changes, if there is one.
pub struct Rights<'a> {
    /// Whether it starts this program, so that Windows does not ask for it alone.
    pub takes: &'a dyn Fn(&Program) -> bool,
    /// Windows asks before it comes. Not if it is there already.
    pub asks: bool,
}

/// Sizes and the free space come from the backup.
pub fn preview(
    chosen: &[Program],
    all: &[Program],
    windows: &Windows,
    helper: Option<&Rights>,
    settings_kb: &dyn Fn(&Program) -> Option<u64>,
    free_kb: u64,
) -> Preview {
    let (open, shared) = (running(), Protected::system().with_shared());
    let taken = |p: &Program| needs_administrator(p) && helper.is_some_and(|h| needs_helper(p) || (h.takes)(p));
    let mut free_to_go = Vec::new();
    let items: Vec<Item> = chosen
        .iter()
        .map(|p| {
            let blocked = match step(p) {
                Err(refusal) => Some(refusal.code()),
                Ok(_) if needs_helper(p) && helper.is_none() => Some("needsSetup"),
                Ok(_) => None,
            };
            if blocked.is_none() {
                free_to_go.push(p.clone());
            }
            Item {
                id: p.id.to_string(),
                removal: p.removal,
                settings_kb: settings_kb(p),
                running: names(&running_of(p, all, windows, &shared, &open)),
                asks_again: blocked.is_none() && if needs_administrator(p) { !taken(p) } else { step(p).is_ok_and(|s| wants_rights(&s)) },
                others: others(p, chosen, all, windows, &shared),
                blocked,
            }
        })
        .collect();
    let steps = groups(&free_to_go, windows);
    Preview {
        needed_kb: items.iter().filter(|i| i.blocked.is_none()).filter_map(|i| i.settings_kb).sum(),
        windows: steps.iter().filter(|g| g.step.has_window()).count(),
        asks_windows: helper.is_some_and(|h| h.asks) && free_to_go.iter().any(taken),
        restore_point: free_to_go.iter().any(taken),
        free_kb,
        items,
    }
}

#[derive(Default)]
struct Names(Vec<String>);

impl FromIterator<String> for Names {
    fn from_iter<T: IntoIterator<Item = String>>(names: T) -> Self {
        let mut list: Vec<String> = Vec::new();
        for name in names {
            if !list.contains(&name) {
                list.push(name);
            }
        }
        Self(list)
    }
}

/// Names of the programs that hang on this one: what would remove them lies in its folder, or Steam holds them.
fn others(p: &Program, chosen: &[Program], all: &[Program], windows: &Windows, shared: &Protected) -> Vec<String> {
    // Without its uninstaller only the entry goes, and that takes nothing along.
    let Some(step) = step(p).ok().filter(|s| *s != Step::Entry) else { return Vec::new() };
    let folder = own_folder(p, &step, all, windows).filter(|f| is_program_folder(f, shared));
    let hangs = |o: &Program| {
        (p.id.name == "Steam" && o.kind == Kind::Steam) || folder.as_ref().is_some_and(|f| lies_in(o, f))
    };
    all.iter()
        .filter(|o| o.id != p.id && !o.removal.is_bare() && !chosen.iter().any(|c| c.id == o.id) && hangs(o))
        .map(|o| o.name.clone())
        .collect()
}

/// The folder its entry names, or else that of its uninstaller. One uninstaller can serve several programs though, so
/// that one does not count if it belongs to another, or if another says just as little about itself.
fn own_folder(p: &Program, step: &Step, all: &[Program], windows: &Windows) -> Option<String> {
    let folder = folder_of(p.location.as_deref(), p.command.as_deref())?;
    let taken = |o: &Program| match &o.location {
        Some(other) => is_inside(&folder, other),
        None => !o.removal.is_bare() && lies_in(o, &folder),
    };
    let own = p.location.is_some()
        || (windows.shared(p, step).is_none() && !all.iter().any(|o| o.id != p.id && taken(o)));
    own.then_some(folder)
}

/// Whether the uninstaller of this program lies there.
fn lies_in(p: &Program, folder: &str) -> bool {
    let file = p.command.as_deref().and_then(split).and_then(|c| clean(&c.file));
    file.is_some_and(|f| is_inside(&f, folder))
}

/// Process number and full path of everything this account may look at.
pub(crate) fn running() -> Vec<(u32, String)> {
    processes().iter().filter_map(|p| Some((p.id, image(p.id)?))).collect()
}

/// What runs out of its own folder. A folder of several programs says nothing, and what lies in one further inside
/// belongs to another, like a game in the folder of its launcher.
fn running_of<'a>(p: &Program, all: &[Program], windows: &Windows, shared: &Protected, open: &'a [(u32, String)]) -> Vec<&'a (u32, String)> {
    let folder = match step(p) {
        Ok(step) => own_folder(p, &step, all, windows),
        Err(_) => p.location.as_deref().and_then(clean),
    };
    let own: Vec<String> = folder.into_iter().flat_map(places).filter(|f| is_program_folder(f, shared)).collect();
    if own.is_empty() {
        return Vec::new();
    }
    let others = all.iter().filter(|o| o.id != p.id).filter_map(|o| o.location.as_deref());
    let deeper: Vec<&str> = others.filter(|o| own.iter().any(|f| is_inside(o, f) && !is_inside(f, o))).collect();
    let mine = |path: &str| own.iter().any(|f| is_inside(path, f)) && !deeper.iter().any(|o| is_inside(path, o));
    open.iter().filter(|(_, path)| mine(path)).collect()
}

/// The folder and, if a link leads elsewhere, the place behind it. Windows names a running program by that one, and
/// some makers only link to the folder of their newest version.
fn places(folder: String) -> Vec<String> {
    let real = (!folder.starts_with(r"\\")).then(|| std::fs::canonicalize(&folder).ok()).flatten();
    let real = real.and_then(|r| clean(r.to_str()?.strip_prefix(r"\\?\")?));
    let other = real.filter(|r| !r.eq_ignore_ascii_case(&folder));
    std::iter::once(folder).chain(other).collect()
}

fn names(running: &[&(u32, String)]) -> Vec<String> {
    running.iter().map(|(_, path)| file_name(path)).collect::<Names>().0
}

/// Without its folder and `.exe`.
pub(crate) fn file_name(path: &str) -> String {
    let file = path.rsplit('\\').next().unwrap_or(path);
    file.strip_suffix(".exe").unwrap_or(file).to_string()
}

/// Names of its programs that are open right now.
pub fn open_programs(p: &Program, all: &[Program]) -> Vec<String> {
    names(&running_of(p, all, &Windows::built_in(), &Protected::system().with_shared(), &running()))
}

/// Closes its programs. One with a window can still ask about unsaved work, and as long as it does it stays open.
/// What only sits next to the clock can save and is ended then. False if something is still open.
pub fn close(p: &Program, all: &[Program]) -> bool {
    let (windows, shared) = (Windows::built_in(), Protected::system().with_shared());
    let ids = || {
        let open = running();
        running_of(p, all, &windows, &shared, &open).iter().map(|(id, _)| *id).filter(|id| *id != std::process::id()).collect::<Vec<_>>()
    };
    // Those that are still there after so many seconds.
    let left = |seconds| {
        let start = Instant::now();
        loop {
            let now = ids();
            if now.is_empty() || start.elapsed() >= Duration::from_secs(seconds) {
                return now;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    };
    let first = ids();
    let seen = !windows_of(&first).is_empty();
    ask_to_close(&first);
    // Some only go next to the clock when their window closes.
    let hidden = left(if seen { 5 } else { 0 });
    if !windows_of(&hidden).is_empty() || !ask_to_end(&hidden) {
        return false;
    }
    let stubborn = left(3);
    if !windows_of(&stubborn).is_empty() {
        return false;
    }
    end(&stubborn);
    left(3).is_empty()
}

/// True if the uninstaller itself always wants administrator rights.
pub(crate) fn wants_rights(step: &Step) -> bool {
    let Step::Vendor { command, .. } = step else { return false };
    full_path(&command.file, &system_folder())
        .and_then(|file| manifest(&file))
        .is_some_and(|text| wants_administrator(&text))
}

fn wants_administrator(manifest: &str) -> bool {
    manifest.contains("requireAdministrator") || manifest.contains("highestAvailable")
}

fn manifest(file: &str) -> Option<String> {
    // SAFETY: the file is only mapped as data, nothing in it runs. The text is copied before it is freed.
    unsafe {
        let mut module = LoadLibraryExW(
            &HSTRING::from(file),
            None,
            LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
        )
        .ok()?;
        let found = FindResourceW(Some(module), PCWSTR(1 as _), RT_MANIFEST);
        let text = (!found.is_invalid())
            .then(|| {
                let length = SizeofResource(Some(module), found) as usize;
                let data = LockResource(LoadResource(Some(module), found).ok()?) as *const u8;
                (!data.is_null())
                    .then(|| String::from_utf8_lossy(std::slice::from_raw_parts(data, length)).into_owned())
            })
            .flatten();
        module.free();
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_manifest_of_windows_programs() {
        let system = system_folder();
        // Known since Windows 10: the registry editor asks for the highest rights, the calculator does not.
        assert!(wants_administrator(&manifest(&format!(r"{system}\..\regedit.exe")).unwrap()));
        assert!(!wants_administrator(&manifest(&format!(r"{system}\cmd.exe")).unwrap_or_default()));
        assert_eq!(manifest(r"C:\janitor-does-not-exist.exe"), None);
    }

    #[test]
    fn names_are_shown_once() {
        let names: Names = ["a", "b", "a"].map(String::from).into_iter().collect();
        assert_eq!(names.0, ["a", "b"]);
    }
}
