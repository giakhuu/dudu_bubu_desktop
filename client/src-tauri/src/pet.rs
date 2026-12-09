use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::connection;
use crate::state::{self, AppState, HitRect, Message};
use crate::{settings, tray};

const PET_WINDOW: &str = "pet";
const COUPLE_FOLDER: &str = "couple";
const SPRITE_EXTENSIONS: [&str; 5] = ["gif", "webp", "png", "apng", "svg"];
const SOUND_EXTENSIONS: [&str; 4] = ["mp3", "m4a", "wav", "ogg"];
const DEFAULT_ACTIONS: [(&str, &str); 2] = [("bubu", "bubu/idle/bubu-2-26.webp"), ("dudu", "dudu/idle/dudu-1-31.webp")];
const HIT_TEST_INTERVAL: Duration = Duration::from_millis(30);
const QUIET_DURATION: Duration = Duration::from_secs(60 * 60);
const MAX_RECEIVED_HISTORY: usize = 20;

#[derive(Clone, Serialize)]
struct Sprites {
    idle: Option<String>,
    walk: Option<String>,
    action: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PetPayload {
    messages: Vec<Message>,
    sprites: Sprites,
    sound: Option<String>,
    is_muted: bool,
}

#[derive(Serialize)]
pub struct ActionOption {
    id: String,
    path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionList {
    default_id: String,
    actions: Vec<ActionOption>,
}

fn pet_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(PET_WINDOW)
}

fn asset_dirs(app: &AppHandle, kind: &str) -> Vec<PathBuf> {
    let mut dirs = vec![settings::user_pets_dir(app).with_file_name(kind)];
    if let Ok(resources) = app.path().resource_dir() {
        dirs.push(resources.join(kind));
    }
    dirs
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extensions.contains(&extension.to_lowercase().as_str()))
}

fn list_files(folder: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .map(|entries| entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect())
        .unwrap_or_default();
    files.retain(|path| path.is_file() && has_extension(path, extensions));
    files.sort();
    files
}

fn list_sprites(app: &AppHandle, group: &str, pose: &str) -> Vec<(String, PathBuf)> {
    asset_dirs(app, "pets")
        .iter()
        .flat_map(|dir| list_files(&dir.join(group).join(pose), &SPRITE_EXTENSIONS))
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_string();
            Some((format!("{group}/{pose}/{name}"), path))
        })
        .collect()
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn pick_random<T: Clone>(items: &[T]) -> Option<T> {
    (!items.is_empty()).then(|| items[rand::random_range(0..items.len())].clone())
}

fn pick_sprite(app: &AppHandle, character: &str, pose: &str) -> Option<String> {
    let mut pool = list_sprites(app, character, pose);
    if pose == "idle" {
        pool.extend(list_sprites(app, COUPLE_FOLDER, pose));
    }
    pick_random(&pool).map(|(_, path)| path_string(&path))
}

fn pick_sound(app: &AppHandle) -> Option<String> {
    let sounds: Vec<PathBuf> = asset_dirs(app, "sounds").iter().flat_map(|dir| list_files(dir, &SOUND_EXTENSIONS)).collect();
    pick_random(&sounds).map(|path| path_string(&path))
}

fn default_action(character: &str) -> String {
    DEFAULT_ACTIONS
        .iter()
        .find(|(name, _)| *name == character)
        .map_or(DEFAULT_ACTIONS[0].1, |(_, id)| id)
        .to_string()
}

fn find_action(app: &AppHandle, id: &str) -> Option<String> {
    let parts: Vec<&str> = id.split('/').collect();
    if parts.len() != 3 || parts.iter().any(|part| part.is_empty() || part.starts_with('.')) {
        return None;
    }
    asset_dirs(app, "pets")
        .iter()
        .map(|dir| dir.join(parts[0]).join(parts[1]).join(parts[2]))
        .find(|path| path.is_file() && has_extension(path, &SPRITE_EXTENSIONS))
        .map(|path| path_string(&path))
}

fn resolve_action(app: &AppHandle, message: &Message) -> Option<String> {
    message
        .action
        .as_deref()
        .and_then(|id| find_action(app, id))
        .or_else(|| find_action(app, &default_action(&message.character)))
}

fn cover_work_area(window: &WebviewWindow) {
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let area = monitor.work_area();
        let _ = window.set_position(area.position);
        let _ = window.set_size(area.size);
    }
}

pub fn receive(app: &AppHandle, message: Message) {
    let received = {
        let state = app.state::<AppState>();
        let mut shared = state.shared.lock().unwrap();
        if shared.inbox.iter().any(|item| item.id == message.id) {
            return;
        }
        shared.inbox.push(message.clone());
        shared.received.retain(|item| item.id != message.id);
        shared.received.insert(0, message);
        shared.received.truncate(MAX_RECEIVED_HISTORY);
        shared.received.clone()
    };
    settings::save_received(app, &received);
    state::push(app);
    present(app);
}

fn present(app: &AppHandle) {
    let Some(window) = pet_window(app) else { return };
    let (latest, messages, is_muted, was_visible) = {
        let state = app.state::<AppState>();
        let mut shared = state.shared.lock().unwrap();
        let Some(latest) = shared.inbox.last().cloned() else { return };
        if shared.is_quiet() {
            return;
        }
        let was_visible = shared.is_pet_visible;
        shared.is_pet_visible = true;
        (latest, shared.inbox.clone(), shared.settings.is_muted, was_visible)
    };
    let sprites = Sprites {
        idle: pick_sprite(app, &latest.character, "idle"),
        walk: pick_sprite(app, &latest.character, "walk"),
        action: resolve_action(app, &latest),
    };
    let payload = PetPayload { messages, sprites, sound: pick_sound(app), is_muted };
    if was_visible {
        let _ = window.emit_to(PET_WINDOW, "pet:inbox", payload);
        return;
    }
    cover_work_area(&window);
    let _ = window.set_ignore_cursor_events(true);
    let _ = window.show();
    let _ = window.emit_to(PET_WINDOW, "pet:show", payload);
}

pub fn set_quiet(app: &AppHandle, is_quiet: bool) {
    let until = is_quiet.then(|| Instant::now() + QUIET_DURATION);
    state::update_shared(app, |shared| shared.quiet_until = until);
    tray::refresh_menu(app);
    if !is_quiet {
        present(app);
        return;
    }
    if let Some(window) = pet_window(app) {
        let _ = window.emit_to(PET_WINDOW, "pet:quiet", ());
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(QUIET_DURATION).await;
        let has_ended = {
            let state = app.state::<AppState>();
            let shared = state.shared.lock().unwrap();
            shared.quiet_until == until
        };
        if has_ended {
            set_quiet(&app, false);
        }
    });
}

#[tauri::command]
pub fn list_actions(app: AppHandle, character: String) -> ActionList {
    let mut sprites = list_sprites(&app, &character, "idle");
    sprites.extend(list_sprites(&app, COUPLE_FOLDER, "idle"));
    ActionList {
        default_id: default_action(&character),
        actions: sprites.into_iter().map(|(id, path)| ActionOption { id, path: path_string(&path) }).collect(),
    }
}

pub fn start_hit_testing(app: AppHandle) {
    thread::spawn(move || {
        let mut is_interactive = false;
        loop {
            thread::sleep(HIT_TEST_INTERVAL);
            let (is_visible, rects) = {
                let state = app.state::<AppState>();
                let shared = state.shared.lock().unwrap();
                (shared.is_pet_visible, shared.hit_rects.clone())
            };
            if !is_visible {
                is_interactive = false;
                continue;
            }
            let (Some(window), Ok(cursor)) = (pet_window(&app), app.cursor_position()) else { continue };
            let (Ok(origin), Ok(scale)) = (window.outer_position(), window.scale_factor()) else { continue };
            let x = (cursor.x - origin.x as f64) / scale;
            let y = (cursor.y - origin.y as f64) / scale;
            let is_inside = rects.iter().any(|rect| rect.contains(x, y));
            if is_inside != is_interactive {
                is_interactive = is_inside;
                let _ = window.set_ignore_cursor_events(!is_inside);
            }
        }
    });
}

#[tauri::command]
pub fn set_hit_rects(app: AppHandle, rects: Vec<HitRect>) {
    app.state::<AppState>().shared.lock().unwrap().hit_rects = rects;
}

#[tauri::command]
pub fn dismiss(app: AppHandle) {
    let ids = {
        let state = app.state::<AppState>();
        let mut shared = state.shared.lock().unwrap();
        shared.hit_rects.clear();
        shared.inbox.drain(..).map(|message| message.id).collect()
    };
    if let Some(window) = pet_window(&app) {
        let _ = window.set_ignore_cursor_events(true);
    }
    connection::send_seen(&app, ids);
}

pub fn random_action(app: &AppHandle, character: &str) -> Option<String> {
    pick_random(&list_sprites(app, character, "idle")).map(|(id, _)| id)
}

#[tauri::command]
pub fn focus_pet(app: AppHandle) {
    if let Some(window) = pet_window(&app) {
        let _ = window.set_focus();
    }
}

#[tauri::command]
pub fn pet_hidden(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut shared = state.shared.lock().unwrap();
    if !shared.inbox.is_empty() && !shared.is_quiet() {
        return;
    }
    shared.is_pet_visible = false;
    if let Some(window) = pet_window(&app) {
        let _ = window.hide();
    }
}
