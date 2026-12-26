//! What the page of the setup can ask for. All of it runs without administrator rights.

use crate::payload;
use crate::place::{self, ENTRY};
use crate::work::{self, Phase, Stopped, Task};
use janitor_core::environment::{data_dir, display_language, region};
use janitor_core::icon;
use janitor_core::merge::{scan, Context};
use janitor_core::model::{Group, Program};
use janitor_core::receiver::{address, Letter, APP};
use janitor_core::report::{issue_url, windows as windows_version, without_names};
use janitor_core::storage::{Icon, Plate, Settings, Storage};
use janitor_core::store;
use janitor_core::http::post;
use janitor_helper::{trust, APP as PROGRAM};
use janitor_removal::process::question;
use janitor_safety::backup::Backups;
use janitor_safety::search::Places;
use percent_encoding::percent_decode_str;
use serde::Serialize;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, State};
use windows::core::{h, HSTRING, PCWSTR};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// On each side of Janitor. More than fit, the list runs on below its edge.
const NEIGHBOURS: usize = 9;

#[derive(Default)]
pub struct Setup {
    icons: Mutex<Vec<Icon>>,
    /// The other process changes files right now.
    pub busy: AtomicBool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Install,
    Update,
    /// The same version again.
    Repair,
    /// What is installed is newer than this setup.
    Newer,
    Remove,
    /// The remover, but there is nothing.
    Nothing,
}

fn mode(brings: bool, installed: Option<&str>, own: &str) -> Mode {
    match (brings, installed) {
        (false, None) => Mode::Nothing,
        (false, Some(_)) => Mode::Remove,
        (true, None) => Mode::Install,
        (true, Some(version)) => match payload::compare(version, own) {
            Some(std::cmp::Ordering::Equal) => Mode::Repair,
            Some(std::cmp::Ordering::Greater) => Mode::Newer,
            _ => Mode::Update,
        },
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    mode: Mode,
    installed: Option<String>,
    version: &'static str,
    folder: String,
    size_kb: u64,
    free_kb: u64,
    /// Janitor runs and will be closed.
    open: bool,
    backups: usize,
    settings: Settings,
    display_language: String,
    region: String,
    /// This setup can send a report itself.
    sends: bool,
}

fn installed() -> Option<String> {
    let key = windows_registry::LOCAL_MACHINE.open(ENTRY).ok()?;
    Some(key.get_string("DisplayVersion").unwrap_or_default())
}

fn entry_kb() -> Option<u64> {
    Some(windows_registry::LOCAL_MACHINE.open(ENTRY).ok()?.get_u32("EstimatedSize").ok()?.into())
}

fn free_kb(folder: &std::path::Path) -> u64 {
    let drive = folder.ancestors().last().unwrap_or(folder);
    let mut free = 0;
    // SAFETY: Windows fills the number.
    let _ = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(drive), Some(&mut free), None, None) };
    free / 1024
}

#[tauri::command(async)]
pub fn start() -> Result<Start, String> {
    let folder = place::folder().map_err(|e| e.to_string())?;
    let installed = installed();
    let data = data_dir();
    let brings = payload::is_there();
    Ok(Start {
        mode: mode(brings, installed.as_deref(), payload::VERSION),
        version: payload::VERSION,
        size_kb: if brings { payload::size_kb() } else { entry_kb().unwrap_or(0) },
        free_kb: free_kb(&folder),
        open: work::is_open(&folder),
        folder: folder.to_string_lossy().into_owned(),
        backups: if installed.is_some() {
            Backups::new(data.join("Backups"), Places::system(), janitor_core::registry::Roots::system()).list().len()
        } else {
            0
        },
        // Looks like the Janitor somebody has already. Nothing is created here before the person agrees.
        settings: if Storage::exists(&data) { Storage::open(&data).0.settings() } else { Settings::default() },
        installed,
        display_language: display_language(),
        region: region(),
        sends: address().is_some(),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    name: String,
    size_kb: Option<u64>,
    /// Number of its picture, see `picture`.
    icon: usize,
    plate: Plate,
}

#[derive(Debug, Default, Serialize)]
pub struct Programs {
    count: usize,
    above: Vec<Row>,
    below: Vec<Row>,
}

/// Splits what the page may show into before and after Janitor.
fn around(mut programs: Vec<Program>) -> (Vec<Program>, Vec<Program>) {
    programs.retain(|p| matches!(p.group, Group::Apps | Group::Games));
    programs.sort_by_cached_key(|p| p.name.to_lowercase());
    let (mut before, after): (Vec<_>, Vec<_>) = programs.into_iter().partition(|p| p.name.to_lowercase().as_str() < "janitor");
    before.reverse();
    (before, after)
}

/// The real programs of this PC, read only.
#[tauri::command(async)]
pub fn programs(setup: State<Setup>) -> Programs {
    let context = Context::system();
    let mut all = scan(&context).programs;
    all.extend(store::read(&context.rules, &all).unwrap_or_default());
    // Janitor itself has its own row.
    all.retain(|p| p.name != "Janitor");
    let count = all.len();
    let (before, after) = around(all);
    let rows = |programs: Vec<Program>| -> Vec<Row> {
        let shown = programs.into_iter().filter_map(|p| {
            let icon = icon::load(&icon::source(&p)?, &*context.files)?;
            let mut icons = setup.icons.lock().unwrap_or_else(PoisonError::into_inner);
            let plate = icon.plate;
            icons.push(icon);
            Some(Row { name: p.name, size_kb: p.size_kb, icon: icons.len() - 1, plate })
        });
        shown.take(NEIGHBOURS).collect()
    };
    let mut above = rows(before);
    above.reverse();
    Programs { count, above, below: rows(after) }
}

/// `http://icon.localhost/<number>`
pub fn picture(app: &AppHandle, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = percent_decode_str(request.uri().path().trim_start_matches('/')).decode_utf8_lossy();
    let setup = app.state::<Setup>();
    let icons = setup.icons.lock().unwrap_or_else(PoisonError::into_inner);
    let found = path.parse::<usize>().ok().and_then(|i| icons.get(i));
    let mut response = Response::new(found.map(|i| i.png.clone()).unwrap_or_default());
    *response.status_mut() = if found.is_some() { StatusCode::OK } else { StatusCode::NOT_FOUND };
    response.headers_mut().insert(header::CONTENT_TYPE, header::HeaderValue::from_static("image/png"));
    response
}

fn go(app: &AppHandle, task: Task) -> Result<(), Stopped> {
    let setup = app.state::<Setup>();
    let folder =
        place::folder().map_err(|e| Stopped::Failed(crate::place::Failure::Windows(e.to_string())))?;
    let result = work::run(task, &folder, &mut |phase| {
        setup.busy.store(matches!(phase, Phase::Working(_)), Relaxed);
        let _ = app.emit("phase", phase);
    });
    setup.busy.store(false, Relaxed);
    result
}

#[tauri::command(async)]
pub fn install(app: AppHandle, desktop: bool) -> Result<(), Stopped> {
    go(&app, Task::Install { desktop })
}

/// The settings and backups belong to this account, so they go here, and only after Janitor is gone.
#[tauri::command(async)]
pub fn remove(app: AppHandle, all: bool) -> Result<bool, Stopped> {
    go(&app, Task::Remove { all })?;
    if !all {
        return Ok(true);
    }
    // The keys of an own AI lie in Windows and not with the settings.
    let keys = [janitor_ai::Service::Claude, janitor_ai::Service::ChatGpt].map(|s| janitor_ai::delete_key(s).is_ok());
    let data = data_dir();
    if !data.exists() {
        return Ok(keys == [true; 2]);
    }
    // The profile of the browser inside Janitor may need a moment until nobody holds it.
    for _ in 0..20 {
        if std::fs::remove_dir_all(&data).is_ok() || !data.exists() {
            return Ok(keys == [true; 2]);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    Ok(false)
}

/// Brings the question of Windows to the front, if it hides behind something.
#[tauri::command(async)]
pub fn show_question() -> bool {
    question().is_some_and(|q| q.show())
}

/// The desktop has no administrator rights, so what it opens has none either.
fn by_the_desktop(what: &str) -> std::process::Command {
    let mut explorer = std::process::Command::new(PathBuf::from(janitor_removal::system::system_folder()).with_file_name("explorer.exe"));
    explorer.raw_arg(format!("\"{what}\""));
    explorer
}

/// Without administrator rights, even if somebody started this setup with them.
#[tauri::command(async)]
pub fn open_janitor() -> bool {
    let Ok(folder) = place::folder() else { return false };
    let program = folder.join(PROGRAM);
    let mut command = if trust::is_administrator() {
        by_the_desktop(&program.to_string_lossy())
    } else {
        std::process::Command::new(&program)
    };
    command.current_dir(&folder).spawn().is_ok()
}

const NOT_WORKED: &str = "The setup did not work";

/// What stopped the setup. All of a report that the person does not write.
#[tauri::command(async)]
pub fn report_details(work: String, what: String) -> String {
    details(&work, &what)
}

fn details(work: &str, what: &str) -> String {
    let what = hide(what);
    format!("Janitor Setup {}\n{}\n{work}: {what}", env!("CARGO_PKG_VERSION"), windows_version())
}

fn hide(text: &str) -> String {
    without_names(text, std::env::var("USERPROFILE").ok().as_deref())
}

fn rest(work: &str, what: &str) -> String {
    format!("\n\n### Technical details\n```\n{}\n```\n", details(work, what))
}

/// As an issue the person still has to send.
fn report_url(work: &str, what: &str) -> String {
    issue_url(NOT_WORKED, "### What happened\n", &rest(work, what))
}

fn letter(work: &str, what: &str, contact: &str) -> Letter {
    let text = format!("### What happened\n{NOT_WORKED}.");
    Letter { app: APP, title: NOT_WORKED.into(), text, rest: rest(work, what), contact: hide(contact), public: true, picture: None }
}

/// Straight to whoever builds this setup. Gives the number of the report, or a code of `Letter::send`.
#[tauri::command(async)]
pub fn send_report(work: String, what: String, contact: String) -> Result<String, &'static str> {
    letter(&work, &what, &contact).send(address().ok_or("server")?, post)
}

#[tauri::command(async)]
pub fn report(work: String, what: String) -> bool {
    let url = report_url(&work, &what);
    if trust::is_administrator() {
        return by_the_desktop(&url).spawn().is_ok();
    }
    let url = HSTRING::from(url);
    // SAFETY: plain call with valid texts.
    let result = unsafe { ShellExecuteW(None, h!("open"), &url, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    result.0 as usize > 32
}

#[tauri::command]
pub fn show(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_to_offer() {
        assert_eq!(mode(true, None, "0.2.0"), Mode::Install);
        assert_eq!(mode(true, Some("0.1.0"), "0.2.0"), Mode::Update);
        assert_eq!(mode(true, Some("0.2.0"), "0.2.0"), Mode::Repair);
        assert_eq!(mode(true, Some("0.10.0"), "0.2.0"), Mode::Newer);
        // Something is there, but nobody knows which one.
        assert_eq!(mode(true, Some(""), "0.2.0"), Mode::Update);
        assert_eq!(mode(false, Some("0.2.0"), "0.2.0"), Mode::Remove);
        assert_eq!(mode(false, None, "0.2.0"), Mode::Nothing);
    }

    #[test]
    fn a_setup_with_rights_leaves_the_browser_to_the_desktop() {
        let command = by_the_desktop("https://github.com/x?title=a&body=b+c");
        assert!(PathBuf::from(command.get_program()).ends_with("explorer.exe"));
        assert!(PathBuf::from(command.get_program()).is_absolute());
        // One argument, so that nothing in the address is taken for a switch.
        assert_eq!(command.get_args().collect::<Vec<_>>(), [r#""https://github.com/x?title=a&body=b+c""#]);
    }

    #[test]
    fn a_report_says_what_failed_but_not_whose_pc_it_is() {
        let url = report_url("update", r"C:\Users\somebody\x: Access is denied. (os error 5)");
        let text = percent_decode_str(&url.replace('+', " ")).decode_utf8().unwrap().into_owned();
        assert!(url.starts_with("https://github.com/AbbadonTRD/Janitor/issues/new?title=The+setup+did+not+work&body="));
        assert!(text.contains(&format!("Janitor Setup {}\nWindows 1", env!("CARGO_PKG_VERSION"))), "{text}");
        assert!(text.contains(r"update: C:\Users\…\x: Access is denied. (os error 5)"), "{text}");
        assert!(!text.contains("somebody"));
    }

    #[test]
    fn what_is_sent_is_what_the_page_shows() {
        let what = r"C:\Users\somebody\x: Access is denied. (os error 5)";
        let shown = report_details("update".into(), what.into());
        assert!(shown.ends_with(r"update: C:\Users\…\x: Access is denied. (os error 5)"), "{shown}");
        let sent = letter("update", what, "me@example.org");
        assert_eq!(sent.rest, format!("\n\n### Technical details\n```\n{shown}\n```\n"));
        assert_eq!((sent.title.as_str(), sent.contact.as_str()), ("The setup did not work", "me@example.org"));
        // On GitHub the person writes the first part, here nobody does.
        assert_eq!(sent.text, "### What happened\nThe setup did not work.");
        assert!(!report_url("update", what).contains("example.org"));
    }
}
