use std::time::Duration;

use tauri::{AppHandle, Manager};
use tauri_plugin_updater::UpdaterExt;

use crate::state::{self, AppState, UpdateView};
use crate::tray;

const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);

fn set_update_state(app: &AppHandle, update_state: &str) {
    state::update_shared(app, |shared| {
        if let Some(update) = shared.update.as_mut() {
            update.state = update_state.into();
        }
    });
    tray::refresh_menu(app);
}

async fn check(app: &AppHandle) {
    if app.state::<AppState>().pending_update.lock().unwrap().is_some() {
        return;
    }
    let Ok(updater) = app.updater() else { return };
    let Ok(Some(update)) = updater.check().await else { return };
    let version = update.version.clone();
    *app.state::<AppState>().pending_update.lock().unwrap() = Some(update);
    state::update_shared(app, |shared| {
        shared.update = Some(UpdateView { version, state: "available".into(), is_dismissed: false });
    });
    tray::refresh_menu(app);
}

pub fn check_now(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { check(&app).await });
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            check(&app).await;
            tokio::time::sleep(CHECK_INTERVAL).await;
        }
    });
}

pub fn install(app: AppHandle) {
    let Some(update) = app.state::<AppState>().pending_update.lock().unwrap().clone() else { return };
    if cfg!(debug_assertions) {
        return set_update_state(&app, "dev_build");
    }
    state::update_shared(&app, |shared| {
        if let Some(view) = shared.update.as_mut() {
            view.is_dismissed = false;
        }
    });
    set_update_state(&app, "downloading");
    tauri::async_runtime::spawn(async move {
        match update.download_and_install(|_, _| {}, || {}).await {
            Ok(()) => app.restart(),
            Err(_) => set_update_state(&app, "error"),
        }
    });
}

#[tauri::command]
pub fn install_update(app: AppHandle) {
    install(app);
}

#[tauri::command]
pub fn dismiss_update(app: AppHandle) {
    state::update_shared(&app, |shared| {
        if let Some(view) = shared.update.as_mut() {
            view.is_dismissed = true;
        }
    });
}
