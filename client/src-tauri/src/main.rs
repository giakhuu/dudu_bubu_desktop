#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod connection;
mod pet;
mod settings;
mod state;
mod tray;
mod updater;

use tauri::{Manager, RunEvent};

fn main() {
    let mut builder = tauri::Builder::default();
    if std::env::var("BUBU_PROFILE").is_err() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| tray::show_main_window(app)));
    }
    builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            state::get_state,
            settings::save_settings,
            connection::send_message,
            pet::set_hit_rects,
            pet::dismiss,
            pet::pet_hidden,
            pet::list_actions,
            pet::focus_pet,
            updater::install_update,
            updater::dismiss_update
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let handle = app.handle().clone();
            let settings = settings::load(&handle);
            let is_configured = settings.is_configured();
            let received = settings::load_received(&handle);
            app.manage(state::AppState::new(settings, received));
            tray::create(&handle)?;
            pet::start_hit_testing(handle.clone());
            connection::connect(handle.clone());
            updater::start(handle.clone());
            if !is_configured {
                tray::show_main_window(&handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build BubuDudu")
        .run(|_, event| {
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}
