use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Wry};

use crate::state::AppState;
use crate::{connection, pet, updater};

const TRAY_ID: &str = "main";
const MAIN_WINDOW: &str = "main";
const MAIN_WINDOW_WIDTH: f64 = 380.0;
const MAIN_WINDOW_HEIGHT: f64 = 760.0;
const POKE_TEXT: &str = "Nhớ quá 💕";

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    let (update_version, is_quiet) = {
        let state = app.state::<AppState>();
        let shared = state.shared.lock().unwrap();
        let version = shared.update.as_ref().filter(|update| update.state == "available").map(|update| update.version.clone());
        (version, shared.is_quiet())
    };
    if let Some(version) = update_version {
        menu.append(&MenuItem::with_id(app, "update", format!("Cập nhật lên v{version}"), true, None::<&str>)?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    menu.append(&MenuItem::with_id(app, "poke", "Gửi tim cho người ấy 💕", true, None::<&str>)?)?;
    let (quiet_id, quiet_label) = if is_quiet { ("resume", "Hiện lại pet") } else { ("quiet", "Tạm ẩn pet 1 tiếng") };
    menu.append(&MenuItem::with_id(app, quiet_id, quiet_label, true, None::<&str>)?)?;
    menu.append(&MenuItem::with_id(app, "open", "Mở BubuDudu", true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let quit_label = format!("Thoát (v{})", app.package_info().version);
    menu.append(&MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?)?;
    Ok(menu)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::from_bytes(include_bytes!("../../assets/tray.png"))?)
        .tooltip("BubuDudu")
        .menu(&build_menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "poke" => poke(app),
            "quiet" => pet::set_quiet(app, true),
            "resume" => pet::set_quiet(app, false),
            "open" => show_main_window(app),
            "update" => updater::install(app.clone()),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn poke(app: &AppHandle) {
    let character = app.state::<AppState>().shared.lock().unwrap().settings.character.clone();
    let action = pet::random_action(app, &character);
    connection::send_message(app.clone(), POKE_TEXT.into(), action);
}

pub fn refresh_menu(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn show_main_window(app: &AppHandle) {
    updater::check_now(app);
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::App("app.html".into()))
        .title("BubuDudu")
        .inner_size(MAIN_WINDOW_WIDTH, MAIN_WINDOW_HEIGHT)
        .resizable(false)
        .focused(true)
        .build();
}
