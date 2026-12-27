#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod commands;
mod devices;
mod extras;
mod helper;
mod leftovers;
mod list;
mod managers;
mod outside;
mod packages;
mod removal;
mod report;
mod timing;
mod window;

use janitor_core::environment::data_dir;
use janitor_core::storage::Storage;
use tauri::Manager;

fn main() {
    timing::mark("main");
    let crash = report::Crash::take(&data_dir());
    report::note_crashes();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| window::bring_back(app)))
        // Not on the thread of the window, it would wait while the list is being saved.
        .register_asynchronous_uri_scheme_protocol("icon", |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || responder.respond(commands::icon(&app, &request)));
        })
        .invoke_handler(tauri::generate_handler![
            commands::start,
            commands::refresh,
            commands::set_setting,
            commands::mark,
            removal::preview_remove,
            removal::start_remove,
            removal::answer,
            removal::current_run,
            removal::finish_run,
            outside::show_question,
            window::leave,
            window::stay,
            removal::close_program,
            removal::open_folder,
            packages::updates,
            packages::catalog,
            packages::catalog_at_once,
            packages::catalog_size,
            packages::search_catalog,
            packages::browse_catalog,
            packages::catalog_details,
            packages::about,
            packages::open_homepage,
            packages::start_update,
            packages::start_install,
            list::save_list,
            list::open_list,
            managers::managers,
            managers::manager_packages,
            managers::manager_updates,
            managers::manager_search,
            managers::manager_program,
            managers::package_command,
            managers::package_has_program,
            managers::start_uninstall,
            extras::watch_memory,
            extras::junk,
            extras::clean,
            extras::history,
            extras::list_backups,
            extras::restore_settings,
            extras::delete_backup,
            extras::open_restore,
            leftovers::leftovers,
            leftovers::explain_leftovers,
            leftovers::clear_leftovers,
            leftovers::restore_leftovers,
            devices::devices,
            devices::check_devices,
            devices::open_device,
            report::report_info,
            report::crashed,
            report::open_report,
            report::send_report,
            report::capture,
            report::show_picture,
            ai::ai_models,
            ai::ai_has_key,
            ai::ai_save_key,
            ai::ai_delete_key
        ])
        .setup(|app| {
            app.manage(crash);
            app.manage(commands::App::new(Storage::open(&data_dir())));
            app.manage(removal::Runs::default());
            app.manage(helper::Rights::default());
            app.manage(packages::Known::default());
            app.manage(managers::Others::default());
            app.manage(extras::Watch::default());
            removal::look_back(app.handle());
            Ok(window::create(app.handle())?)
        })
        .run(tauri::generate_context!())
        .expect("Janitor could not start");
}
