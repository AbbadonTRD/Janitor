//! Everything the interface can ask for.

use crate::{timing, window};
use janitor_core::environment::{display_language, region};
use janitor_core::merge::{scan, Context};
use janitor_core::refresh::{lock, refresh as run, Message, RealSources, Stage};
use janitor_core::start_data::{IconMessage, StartData};
use janitor_core::storage::{Origin, Settings, Storage};
use janitor_core::traits;
use percent_encoding::percent_decode_str;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

pub struct App {
    pub storage: Mutex<Storage>,
    origin: Origin,
    refreshed: AtomicBool,
    reading: Mutex<()>,
    /// Tells the newest reading that an even newer one is waiting.
    outdated: Mutex<Arc<AtomicBool>>,
}

impl App {
    pub fn new((storage, origin): (Storage, Origin)) -> Self {
        Self {
            storage: Mutex::new(storage),
            origin,
            refreshed: AtomicBool::new(false),
            reading: Mutex::new(()),
            outdated: Mutex::default(),
        }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.storage).settings()
    }

    pub fn set(&self, key: &str, value: &Value) -> bool {
        lock(&self.storage).set(key, value).is_ok()
    }
}

/// The saved list. On the very first start it comes straight from the registry.
#[tauri::command(async)]
pub fn start(app: State<App>) -> StartData {
    let mut storage = lock(&app.storage);
    let mut programs = storage.programs();
    if programs.is_empty() {
        programs = scan(&Context::system()).programs;
        let _ = storage.set_programs(&programs);
    }
    StartData {
        programs,
        icons: storage.icon_state().into_iter().map(|(id, _, plate)| IconMessage { id, plate }).collect(),
        settings: storage.settings(),
        display_language: display_language(),
        region: region(),
        origin: app.origin,
    }
}

/// Reads everything again in the background, once per run.
#[tauri::command]
pub fn refresh(app: AppHandle) {
    if app.state::<App>().refreshed.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        read_again(&app);
        crate::extras::expire(&app);
    });
}

/// Finds out what changed since the list was saved. Never two at once, and the newest does not wait for the older ones:
/// on a new PC measuring the folders takes minutes.
pub fn read_again(app: &AppHandle) {
    let state = app.state::<App>();
    let mine = Arc::new(AtomicBool::new(false));
    let before = std::mem::replace(&mut *state.outdated.lock().unwrap_or_else(PoisonError::into_inner), mine.clone());
    before.store(true, Ordering::Relaxed);
    let _one = state.reading.lock().unwrap_or_else(PoisonError::into_inner);
    if mine.load(Ordering::Relaxed) {
        return;
    }
    let old = lock(&state.storage).programs();
    let start = Instant::now();
    let step = |stage: &str, done: usize, total: usize| {
        let milliseconds = start.elapsed().as_millis() as u64;
        app.emit("reading", json!({ "stage": stage, "done": done, "total": total, "milliseconds": milliseconds }))
    };
    run(old, &RealSources(Context::system(), mine), &state.storage, &mut |message| {
        let _ = match message {
            Message::Step { stage, done, total } => step(
                match stage {
                    Stage::Registry => "registry",
                    Stage::Store => "store",
                    Stage::Icons => "icons",
                    Stage::Sizes => "sizes",
                },
                done,
                total,
            ),
            Message::Change(change) => app.emit("change", change),
            Message::Icons(icons) => app.emit("icons", icons),
            Message::Fresh => {
                timing::mark("fresh");
                Ok(())
            }
            Message::Unreadable(roots) => app.emit("unreadable", roots),
            Message::Done => {
                timing::mark("done");
                step("done", 0, 0)
            }
        };
    });
    let programs = lock(&state.storage).programs();
    let _ = app.emit("traits", traits::read(&programs));
}

#[tauri::command(async)]
pub fn set_setting(window: WebviewWindow, app: State<App>, key: String, value: Value) -> Result<(), String> {
    lock(&app.storage).set(&key, &value).map_err(|e| e.to_string())?;
    match key.as_str() {
        "window" if value.is_null() => window::reset(&window),
        "brightness" => window::paint(&window),
        _ => {}
    }
    Ok(())
}

/// `page`: the first picture is ready. `list`: the first rows are visible.
#[tauri::command]
pub fn mark(app: AppHandle, name: String) {
    match name.as_str() {
        "page" => {
            timing::mark("page");
            window::show(&app);
        }
        "list" => timing::mark("list"),
        _ => {}
    }
}

/// `http://icon.localhost/<id>` returns the saved picture.
pub fn icon(app: &AppHandle, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = request.uri().path().trim_start_matches('/');
    let found = percent_decode_str(path)
        .decode_utf8()
        .ok()
        .and_then(|id| id.parse().ok())
        .and_then(|id| lock(&app.state::<App>().storage).icon(&id));
    let (status, body) = match found {
        Some(icon) => (StatusCode::OK, icon.png),
        None => (StatusCode::NOT_FOUND, Vec::new()),
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static("image/png"));
    // The same address shows another picture after an update.
    headers.insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-cache"));
    response
}
