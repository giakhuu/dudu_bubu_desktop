use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::connection;
use crate::settings;
use crate::state::{AppState, HitRect, Message};

const PET_WINDOW: &str = "pet";
const COUPLE_FOLDER: &str = "couple";
const SPRITE_EXTENSIONS: [&str; 5] = ["gif", "webp", "png", "apng", "svg"];
const HIT_TEST_INTERVAL: Duration = Duration::from_millis(30);

#[derive(Clone, Serialize)]
struct Sprites {
    idle: Option<String>,
    walk: Option<String>,
}

#[derive(Clone, Serialize)]
struct ShowPayload {
    messages: Vec<Message>,
    sprites: Sprites,
}

fn pet_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(PET_WINDOW)
}

fn list_sprites(app: &AppHandle, group: &str, pose: &str) -> Vec<PathBuf> {
    let mut folders = vec![settings::user_pets_dir(app).join(group).join(pose)];
    if let Ok(resources) = app.path().resource_dir() {
        folders.push(resources.join("pets").join(group).join(pose));
    }
    folders
        .iter()
        .filter_map(|folder| fs::read_dir(folder).ok())
        .flat_map(|entries| entries.filter_map(|entry| entry.ok().map(|entry| entry.path())))
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| SPRITE_EXTENSIONS.contains(&extension.to_lowercase().as_str()))
        })
        .collect()
}

fn pick_sprite(app: &AppHandle, character: &str, pose: &str) -> Option<String> {
    let mut pool = list_sprites(app, character, pose);
    if pose == "idle" {
        pool.extend(list_sprites(app, COUPLE_FOLDER, pose));
    }
    if pool.is_empty() {
        return None;
    }
    let index = rand::random_range(0..pool.len());
    Some(pool[index].to_string_lossy().into_owned())
}

fn cover_work_area(window: &WebviewWindow) {
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let area = monitor.work_area();
        let _ = window.set_position(area.position);
        let _ = window.set_size(area.size);
    }
}

pub fn receive(app: &AppHandle, message: Message) {
    let Some(window) = pet_window(app) else { return };
    let character = message.character.clone();
    let (should_show, messages) = {
        let state = app.state::<AppState>();
        let mut shared = state.shared.lock().unwrap();
        if shared.inbox.iter().any(|item| item.id == message.id) {
            return;
        }
        shared.inbox.push(message);
        let should_show = !shared.is_pet_visible;
        shared.is_pet_visible = true;
        (should_show, shared.inbox.clone())
    };

    if !should_show {
        let _ = window.emit_to(PET_WINDOW, "pet:inbox", messages);
        return;
    }
    let sprites = Sprites {
        idle: pick_sprite(app, &character, "idle"),
        walk: pick_sprite(app, &character, "walk"),
    };
    cover_work_area(&window);
    let _ = window.set_ignore_cursor_events(true);
    let _ = window.show();
    let _ = window.emit_to(PET_WINDOW, "pet:show", ShowPayload { messages, sprites });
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

#[tauri::command]
pub fn pet_hidden(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut shared = state.shared.lock().unwrap();
    if !shared.inbox.is_empty() {
        return;
    }
    shared.is_pet_visible = false;
    if let Some(window) = pet_window(&app) {
        let _ = window.hide();
    }
}
