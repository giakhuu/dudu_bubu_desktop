use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::connection;
use crate::state::{self, AppState, AppView, Message};

const PROFILE_ENV: &str = "BUBU_PROFILE";
const SETTINGS_FILE: &str = "settings.json";
const RECEIVED_FILE: &str = "received.json";
const DEFAULT_SERVER_URL: &str = "ws://localhost:8787";
const CHARACTERS: [&str; 2] = ["bubu", "dudu"];

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub server_url: String,
    pub room: String,
    pub name: String,
    pub character: String,
    pub user_id: String,
    pub is_muted: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            server_url: DEFAULT_SERVER_URL.into(),
            room: String::new(),
            name: String::new(),
            character: CHARACTERS[0].into(),
            user_id: uuid::Uuid::new_v4().to_string(),
            is_muted: false,
        }
    }
}

impl Settings {
    pub fn is_configured(&self) -> bool {
        !self.server_url.is_empty() && !self.room.is_empty() && !self.name.is_empty()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInput {
    server_url: String,
    room: String,
    name: String,
    character: String,
    is_muted: bool,
    launch_at_login: bool,
}

fn profile_dir(app: &AppHandle) -> PathBuf {
    let base = app.path().app_config_dir().expect("config dir");
    match std::env::var(PROFILE_ENV) {
        Ok(profile) if !profile.is_empty() => base.join("profiles").join(profile),
        _ => base,
    }
}

fn write_json(path: PathBuf, value: &impl Serialize) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(value) {
        let _ = fs::write(path, text);
    }
}

pub fn load_received(app: &AppHandle) -> Vec<Message> {
    fs::read_to_string(profile_dir(app).join(RECEIVED_FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_received(app: &AppHandle, received: &[Message]) {
    write_json(profile_dir(app).join(RECEIVED_FILE), &received);
}

pub fn user_pets_dir(app: &AppHandle) -> PathBuf {
    app.path().app_data_dir().expect("data dir").join("pets")
}

pub fn load(app: &AppHandle) -> Settings {
    let settings = fs::read_to_string(profile_dir(app).join(SETTINGS_FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    save(app, &settings);
    settings
}

fn save(app: &AppHandle, settings: &Settings) {
    write_json(profile_dir(app).join(SETTINGS_FILE), settings);
}

#[tauri::command]
pub fn save_settings(app: AppHandle, input: SettingsInput) -> AppView {
    let settings = {
        let state = app.state::<AppState>();
        let mut shared = state.shared.lock().unwrap();
        shared.settings.server_url = input.server_url.trim().into();
        shared.settings.room = input.room.trim().into();
        shared.settings.name = input.name.trim().into();
        shared.settings.is_muted = input.is_muted;
        shared.settings.character = if CHARACTERS.contains(&input.character.as_str()) {
            input.character
        } else {
            CHARACTERS[0].into()
        };
        shared.settings.clone()
    };
    save(&app, &settings);
    let autostart = app.autolaunch();
    let _ = if input.launch_at_login { autostart.enable() } else { autostart.disable() };
    connection::connect(app.clone());
    state::view(&app)
}
