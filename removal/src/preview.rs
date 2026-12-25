//! What a person should know before the click. Only reads.

use crate::plan::{full_path, groups, needs_administrator, needs_helper, step, Step, Windows};
use crate::process::{ask_to_close, image, processes, windows_of};
use crate::system::system_folder;
use janitor_core::location::is_inside;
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
    /// Games that Steam would take with it.
    pub games: Vec<String>,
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
    let open = running();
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
                running: running_of(p, &open).map(|(_, name)| name).collect::<Names>().0,
                asks_again: blocked.is_none() && if needs_administrator(p) { !taken(p) } else { asks_again(p) },
                games: games(p, chosen, all),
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

fn games(p: &Program, chosen: &[Program], all: &[Program]) -> Vec<String> {
    if p.id.name != "Steam" {
        return Vec::new();
    }
    all.iter()
        .filter(|g| g.kind == Kind::Steam && !chosen.iter().any(|c| c.id == g.id))
        .map(|g| g.name.clone())
        .collect()
}

/// Process number and full path of everything this account may look at.
pub(crate) fn running() -> Vec<(u32, String)> {
    processes().iter().filter_map(|p| Some((p.id, image(p.id)?))).collect()
}

fn running_of<'a>(p: &Program, open: &'a [(u32, String)]) -> impl Iterator<Item = (u32, String)> + 'a {
    let folder = p.location.clone();
    open.iter().filter(move |(_, path)| folder.as_ref().is_some_and(|f| is_inside(path, f))).map(|(id, path)| (*id, file_name(path)))
}

/// Without its folder and `.exe`.
pub(crate) fn file_name(path: &str) -> String {
    let file = path.rsplit('\\').next().unwrap_or(path);
    file.strip_suffix(".exe").unwrap_or(file).to_string()
}

/// Names of its programs that are open right now.
pub fn open_programs(p: &Program) -> Vec<String> {
    running_of(p, &running()).map(|(_, name)| name).collect::<Names>().0
}

/// Asks its programs to close and waits a moment. False if one is still open.
pub fn close(p: &Program) -> bool {
    let start = Instant::now();
    let mut asked = false;
    loop {
        let ids: Vec<u32> = running_of(p, &running()).map(|(id, _)| id).collect();
        if ids.is_empty() {
            return true;
        }
        if !asked {
            asked = true;
            if windows_of(&ids).is_empty() {
                return false; // Only in the tray or a service, there is no window to ask.
            }
            ask_to_close(&ids);
        }
        if start.elapsed() > Duration::from_secs(5) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// True if the uninstaller itself always wants administrator rights.
fn asks_again(p: &Program) -> bool {
    let Ok(Step::Vendor { command, .. }) = step(p) else { return false };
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
