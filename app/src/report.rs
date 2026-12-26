//! Reporting a problem: what this PC adds to it, a picture of the window, and the two ways out: straight to
//! whoever builds this Janitor, or in the browser to GitHub. The person sees everything first, and nothing
//! leaves this PC before a click.

use janitor_core::environment::{data_dir, winget};
use janitor_core::receiver::{address, Letter, APP};
use janitor_core::report::{issue_url, log_lines, windows, without_names};
use janitor_core::http::post;
use serde::Serialize;
use std::fs::File;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::panic::PanicHookInfo;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, UNIX_EPOCH};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{State, WebviewWindow};
use webview2_com::CapturePreviewCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
use windows::core::{h, HSTRING, PCWSTR};
use windows::Win32::System::Com::{IStream, STREAM_SEEK_SET};
use windows::Win32::UI::Shell::{SHCreateMemStream, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CRASH: &str = "crash.txt";
const NO_WINDOW: u32 = 0x0800_0000;

/// What the last Janitor could still write down before it broke. Told once.
pub struct Crash(Option<String>);

impl Crash {
    /// Takes the note of the last start out of `folder`.
    pub fn take(folder: &Path) -> Self {
        let file = folder.join(CRASH);
        let text = std::fs::read_to_string(&file).ok();
        let _ = std::fs::remove_file(file);
        Self(text.filter(|t| !t.trim().is_empty()))
    }
}

/// From now on a crash leaves a note for the next start.
pub fn note_crashes() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        note(&data_dir(), &describe(info));
        before(info);
    }));
}

/// The first one says why. What breaks after it only says that something did.
fn note(folder: &Path, text: &str) {
    if let Ok(mut file) = File::create_new(folder.join(CRASH)) {
        let _ = file.write_all(text.as_bytes());
    }
}

fn describe(info: &PanicHookInfo) -> String {
    let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
    let why = info.payload_as_str().unwrap_or("no reason given");
    let text = format!("{} {place}: {why}", env!("CARGO_PKG_VERSION")).replace(['\r', '\n'], " ");
    hide(&text.chars().take(400).collect::<String>())
}

fn hide(text: &str) -> String {
    without_names(text, std::env::var("USERPROFILE").ok().as_deref())
}

#[derive(Serialize)]
pub struct Info {
    version: &'static str,
    windows: String,
    webview: String,
    winget: Option<String>,
    /// By the setup, not just a file somebody started.
    installed: bool,
    log: Vec<String>,
    crash: Option<String>,
    /// This Janitor can send a report itself.
    sends: bool,
}

#[tauri::command(async)]
pub fn report_info(crash: State<Crash>) -> Info {
    Info {
        version: env!("CARGO_PKG_VERSION"),
        windows: windows(),
        webview: tauri::webview_version().unwrap_or_else(|_| "unknown".into()),
        winget: winget_version(),
        installed: std::env::current_exe().is_ok_and(|own| own.with_file_name("uninstall.exe").exists()),
        log: log_lines(&std::fs::read_to_string(data_dir().join("helper.log")).unwrap_or_default(), 6),
        crash: crash.0.clone(),
        sends: address().is_some(),
    }
}

/// Whether the last Janitor broke.
#[tauri::command]
pub fn crashed(crash: State<Crash>) -> bool {
    crash.0.is_some()
}

/// The page waits for this, so it gives up soon.
fn winget_version() -> Option<String> {
    let file = winget()?;
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || tell.send(Command::new(file).arg("--version").creation_flags(NO_WINDOW).output()));
    let output = told.recv_timeout(Duration::from_secs(3)).ok()?.ok()?;
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (version.starts_with('v') && version.len() < 30).then_some(version)
}

#[tauri::command(async)]
pub fn open_report(title: String, text: String, rest: String) -> Result<(), String> {
    let url = HSTRING::from(issue_url(&hide(&title), &hide(&text), &hide(&rest)));
    // SAFETY: plain call with valid texts.
    let result = unsafe { ShellExecuteW(None, h!("open"), &url, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    (result.0 as usize > 32).then_some(()).ok_or_else(|| format!("start:{}", result.0 as usize))
}

/// `picture` is the Base64 of a PNG. Gives the number of the report, or a code of `Letter::send`.
#[tauri::command(async)]
pub fn send_report(
    title: String,
    text: String,
    rest: String,
    contact: String,
    picture: Option<String>,
) -> Result<String, &'static str> {
    letter([title, text, rest, contact], picture).send(address().ok_or("server")?, post)
}

fn letter(texts: [String; 4], picture: Option<String>) -> Letter {
    let [title, text, rest, contact] = texts.map(|t| hide(&t));
    Letter { app: APP, title, text, rest, contact, public: true, picture }
}

/// The page as it is drawn right now, as a PNG. Nothing else on the screen is in it.
#[tauri::command(async)]
pub fn capture(window: WebviewWindow) -> Result<Response, String> {
    let (tell, told) = mpsc::channel();
    window.with_webview(move |view| {
        let done = tell.clone();
        // SAFETY: runs on the thread of the window, and the stream lives as long as somebody holds it.
        let begun = unsafe {
            (|| {
                let stream = SHCreateMemStream(None).ok_or("memory")?;
                let page = view.controller().CoreWebView2().map_err(|e| e.to_string())?;
                let drawn = stream.clone();
                let finished = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                    let _ = done.send(result.and_then(|()| read(&drawn)).map_err(|e| e.to_string()));
                    Ok(())
                }));
                page.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &finished)
                    .map_err(|e| e.to_string())
            })()
        };
        if let Err(why) = begun {
            let _ = tell.send(Err(why));
        }
    })
    .map_err(|e| e.to_string())?;
    told.recv_timeout(Duration::from_secs(10)).map_err(|_| "time")?.map(Response::new)
}

/// Everything that is in the stream.
///
/// # Safety
/// Only on the thread the stream belongs to.
unsafe fn read(stream: &IStream) -> windows::core::Result<Vec<u8>> {
    stream.Seek(0, STREAM_SEEK_SET, None)?;
    let mut all = Vec::new();
    let mut part = vec![0u8; 64 << 10];
    loop {
        let mut count = 0;
        stream.Read(part.as_mut_ptr().cast(), part.len() as u32, Some(&mut count)).ok()?;
        if count == 0 {
            return Ok(all);
        }
        all.extend_from_slice(&part[..count as usize]);
    }
}

/// Saves the picture in the temporary folder and shows it there, so that it can be dragged into the report.
#[tauri::command]
pub fn show_picture(request: Request) -> Result<(), String> {
    let InvokeBody::Raw(picture) = request.body() else { return Err("picture".into()) };
    if !picture.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("picture".into());
    }
    let seconds = UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
    let file = std::env::temp_dir().join(format!("Janitor-report-{seconds}.png"));
    std::fs::write(&file, picture).map_err(|e| e.to_string())?;
    let shown = Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
    shown.map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_told_once() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(Crash::take(folder.path()).0, None);
        std::fs::write(folder.path().join(CRASH), "0.3.0 app/src/x.rs:7: index out of bounds").unwrap();
        assert_eq!(Crash::take(folder.path()).0.as_deref(), Some("0.3.0 app/src/x.rs:7: index out of bounds"));
        assert_eq!(Crash::take(folder.path()).0, None);
        std::fs::write(folder.path().join(CRASH), " \n").unwrap();
        assert_eq!(Crash::take(folder.path()).0, None);
    }

    #[test]
    fn the_first_crash_is_the_one_that_counts() {
        let folder = tempfile::tempdir().unwrap();
        note(folder.path(), "index out of bounds");
        note(folder.path(), "panic in a function that cannot unwind");
        assert_eq!(Crash::take(folder.path()).0.as_deref(), Some("index out of bounds"));
    }

    #[test]
    fn a_crash_says_where_and_why_in_one_line() {
        let (tell, told) = mpsc::channel();
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| drop(tell.send(describe(info)))));
        let _ = std::thread::spawn(|| panic!("no {}\nin C:\\Users\\somebody\\x {}", "list", "a".repeat(900))).join();
        std::panic::set_hook(before);
        let told = told.recv().unwrap();
        assert!(told.starts_with(&format!("{} app\\src\\report.rs:", env!("CARGO_PKG_VERSION"))), "{told}");
        assert!(told.contains(r": no list in C:\Users\…\x aaa"), "{told}");
        assert!(told.chars().count() <= 410 && !told.contains('\n'));
    }

    #[test]
    fn a_letter_names_nobody_by_a_folder() {
        let text = |n: u32| format!(r"{n} C:\Users\somebody\x");
        let Letter { title, text, rest, contact, .. } = letter([text(1), text(2), text(3), text(4)], None);
        assert_eq!([title, text, rest, contact], [1, 2, 3, 4].map(|n| format!(r"{n} C:\Users\…\x")));
    }

    #[test]
    fn winget_tells_its_version_or_nothing() {
        if let Some(version) = winget_version() {
            assert!(version.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit()), "{version}");
        }
    }
}
