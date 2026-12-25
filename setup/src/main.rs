#![windows_subsystem = "windows"]

use janitor_setup::window::{self, Setup};
use janitor_setup::work::{work, WORK};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// The profile of the page. Nothing in it is worth keeping.
const PROFILE: &str = "janitor-setup-";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // First of all, so that nothing of the window ever runs with administrator rights.
    if let Some((_, rest)) = arguments.split_first().filter(|(first, _)| *first == WORK) {
        std::process::exit(work(rest).err().unwrap_or(0));
    }
    // A folder somebody stands in cannot be removed.
    let _ = std::env::set_current_dir(janitor_removal::system::system_folder());
    sweep();
    let profile = std::env::temp_dir().join(format!("{PROFILE}{}", std::process::id()));
    let own = profile.clone();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| window::show(app.clone())))
        .register_asynchronous_uri_scheme_protocol("icon", |context, request, responder| {
            responder.respond(window::picture(context.app_handle(), &request));
        })
        .invoke_handler(tauri::generate_handler![
            window::start,
            window::programs,
            window::install,
            window::remove,
            window::show_question,
            window::open_janitor,
            window::report,
            window::report_details,
            window::send_report,
            window::show
        ])
        .setup(move |app| {
            app.manage(Setup::default());
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("setup.html".into()))
                .title("Janitor Setup")
                .inner_size(880.0, 560.0)
                .resizable(false)
                .maximizable(false)
                .decorations(false)
                .visible(false)
                .center()
                .data_directory(own)
                .build()?;
            let handle = app.handle().clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    // Takes a second, and then the person should see how it went.
                    if handle.state::<Setup>().busy.load(Relaxed) {
                        api.prevent_close();
                    }
                }
            });
            // If the page does not come, the window still does.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                window::show(handle);
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the setup could not start")
        .run(move |_, event| {
            if let RunEvent::Exit = event {
                clear(&profile);
            }
        });
}

/// The page may hold its files for a moment longer than its window.
fn clear(profile: &PathBuf) {
    for _ in 0..12 {
        if std::fs::remove_dir_all(profile).is_ok() || !profile.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// What earlier ones could not clear.
fn sweep() {
    for entry in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(PROFILE) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}
