//! Creates the window, remembers its place and shows it once the page is drawn.

use crate::commands::App;
use crate::removal::Runs;
use janitor_core::environment::data_dir;
use janitor_core::run::Answer;
use janitor_core::storage::{Brightness, WindowState};
use janitor_core::window_state::{place, Screen};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tauri::window::Color;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

const DARK: Color = Color(0x22, 0x24, 0x26, 0xff);
const LIGHT: Color = Color(0xe3, 0xe6, 0xe8, 0xff);
const SAVE_AFTER: Duration = Duration::from_millis(400);
const SHOW_AT_THE_LATEST: Duration = Duration::from_secs(3);
/// Someone who does not answer Windows must not keep Janitor alive for ever.
const ASIDE_AT_MOST: Duration = Duration::from_secs(120);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let state = place(app.state::<App>().settings().window, &screens(app));
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Janitor")
        .inner_size(state.width.into(), state.height.into())
        .min_inner_size(720.0, 600.0)
        .decorations(false)
        .visible(false)
        .data_directory(data_dir().join("WebView"))
        .build()?;
    window.set_position(PhysicalPosition::new(state.x, state.y))?;
    window.set_size(LogicalSize::new(state.width, state.height))?;
    paint(&window);

    let (changed, changes) = mpsc::channel();
    let own = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            let _ = changed.send(());
        }
        WindowEvent::ThemeChanged(_) => paint(&own),
        WindowEvent::CloseRequested { api, .. } => {
            save(&own);
            let runs = own.state::<Runs>();
            // An installer would go on alone and stand in the way of everything after it.
            // A second click on the X always works, even if the page does not answer any more.
            if runs.going_on() && !runs.closing.swap(true, Ordering::Relaxed) {
                api.prevent_close();
                let _ = own.emit("closing", ());
            } else if runs.is_aside() {
                // Short, and better finished than cut off.
                api.prevent_close();
                let _ = own.hide();
                let own = own.clone();
                std::thread::spawn(move || {
                    let start = Instant::now();
                    while own.state::<Runs>().is_aside() && start.elapsed() < ASIDE_AT_MOST {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    let _ = own.destroy();
                });
            }
        }
        _ => {}
    });
    let own = window.clone();
    std::thread::spawn(move || {
        while changes.recv().is_ok() {
            while changes.recv_timeout(SAVE_AFTER).is_ok() {}
            save(&own);
        }
    });
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SHOW_AT_THE_LATEST);
        show(&app);
    });
    Ok(())
}

/// Shows the window for the first time. Later calls do nothing.
pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else { return };
    if window.is_visible().unwrap_or(true) {
        return;
    }
    if app.state::<App>().settings().window.is_some_and(|w| w.maximized) {
        let _ = window.maximize();
    }
    let _ = window.show();
    let _ = window.set_focus();
}

/// Brings the open window to the front when the app is started again.
pub fn bring_back(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else { return };
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// Closes Janitor in the middle of a run, after ending what can be ended.
#[tauri::command(async)]
pub fn leave(window: WebviewWindow) {
    let runs = window.state::<Runs>();
    runs.tell(Answer::Cancel);
    let start = Instant::now();
    while runs.going_on() && start.elapsed() < Duration::from_secs(6) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = window.destroy();
}

/// The person rather waits.
#[tauri::command]
pub fn stay(window: WebviewWindow) {
    window.state::<Runs>().closing.store(false, Ordering::Relaxed);
}

/// Size and place as on the very first start.
pub fn reset(window: &WebviewWindow) {
    let start = place(None, &screens(window.app_handle()));
    let _ = window.unmaximize();
    let _ = window.set_position(PhysicalPosition::new(start.x, start.y));
    let _ = window.set_size(LogicalSize::new(start.width, start.height));
}

/// The color behind the page, visible while the window grows.
pub fn paint(window: &WebviewWindow) {
    let dark = match window.state::<App>().settings().brightness {
        Brightness::Auto => window.theme().is_ok_and(|t| t == Theme::Dark),
        brightness => brightness == Brightness::Dark,
    };
    let _ = window.set_background_color(Some(if dark { DARK } else { LIGHT }));
}

fn screens(app: &AppHandle) -> Vec<Screen> {
    let main = app.primary_monitor().ok().flatten().map(|m| *m.position());
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let area = m.work_area();
            Screen {
                x: area.position.x,
                y: area.position.y,
                width: area.size.width,
                height: area.size.height,
                scale: m.scale_factor(),
                main: Some(*m.position()) == main,
            }
        })
        .collect()
}

fn save(window: &WebviewWindow) {
    if let Ok(Some(state)) = read(window) {
        window.state::<App>().set("window", &serde_json::json!(state));
    }
}

/// `None` while there is no place worth remembering.
fn read(window: &WebviewWindow) -> tauri::Result<Option<WindowState>> {
    if window.is_minimized()? || !window.is_visible()? {
        return Ok(None);
    }
    if window.is_maximized()? {
        // Keeps the normal size for later.
        let before = window.state::<App>().settings().window;
        let normal = before.unwrap_or_else(|| place(None, &screens(window.app_handle())));
        return Ok(Some(WindowState { maximized: true, ..normal }));
    }
    let position = window.outer_position()?;
    let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
    Ok(Some(WindowState {
        x: position.x,
        y: position.y,
        width: size.width.round() as u32,
        height: size.height.round() as u32,
        maximized: false,
    }))
}
