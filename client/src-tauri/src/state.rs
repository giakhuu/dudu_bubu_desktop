use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc::UnboundedSender;

use crate::settings::{self, Settings};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub action: Option<String>,
    pub from: String,
    pub character: String,
    pub sent_at: i64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Partner {
    pub name: String,
    pub character: String,
    pub online: bool,
}

#[derive(Clone, Serialize)]
pub struct SentItem {
    pub id: String,
    pub text: String,
    pub state: String,
}

#[derive(Clone, Serialize)]
pub struct UpdateView {
    pub version: String,
    pub state: String,
}

#[derive(Clone, Copy, Deserialize)]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl HitRect {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }
}

pub struct Shared {
    pub settings: Settings,
    pub status: String,
    pub partner: Option<Partner>,
    pub sent: Vec<SentItem>,
    pub inbox: Vec<Message>,
    pub update: Option<UpdateView>,
    pub is_pet_visible: bool,
    pub hit_rects: Vec<HitRect>,
}

pub struct AppState {
    pub shared: Mutex<Shared>,
    pub outgoing: Mutex<Option<UnboundedSender<String>>>,
    pub connection_task: Mutex<Option<JoinHandle<()>>>,
    pub pending_update: Mutex<Option<tauri_plugin_updater::Update>>,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        Self {
            shared: Mutex::new(Shared {
                settings,
                status: "offline".into(),
                partner: None,
                sent: Vec::new(),
                inbox: Vec::new(),
                update: None,
                is_pet_visible: false,
                hit_rects: Vec::new(),
            }),
            outgoing: Mutex::new(None),
            connection_task: Mutex::new(None),
            pending_update: Mutex::new(None),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppView {
    settings: Settings,
    status: String,
    partner: Option<Partner>,
    sent: Vec<SentItem>,
    update: Option<UpdateView>,
    version: String,
    configured: bool,
    pets_folder: String,
}

pub fn view(app: &AppHandle) -> AppView {
    let state = app.state::<AppState>();
    let shared = state.shared.lock().unwrap();
    AppView {
        settings: shared.settings.clone(),
        status: shared.status.clone(),
        partner: shared.partner.clone(),
        sent: shared.sent.clone(),
        update: shared.update.clone(),
        version: app.package_info().version.to_string(),
        configured: shared.settings.is_configured(),
        pets_folder: settings::user_pets_dir(app).to_string_lossy().into_owned(),
    }
}

pub fn push(app: &AppHandle) {
    let _ = app.emit("app:state", view(app));
}

pub fn update_shared(app: &AppHandle, change: impl FnOnce(&mut Shared)) {
    change(&mut app.state::<AppState>().shared.lock().unwrap());
    push(app);
}

#[tauri::command]
pub fn get_state(app: AppHandle) -> AppView {
    view(&app)
}
