use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc::unbounded_channel;
use tokio_tungstenite::tungstenite::{self, Message as WsMessage};
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

use crate::pet;
use crate::settings::Settings;
use crate::state::{self, AppState, Message, Partner, SentItem};

const RECONNECT_DELAY: Duration = Duration::from_secs(3);
const MAX_SENT_HISTORY: usize = 5;

type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

pub fn connect(app: AppHandle) {
    let state = app.state::<AppState>();
    if let Some(task) = state.connection_task.lock().unwrap().take() {
        task.abort();
    }
    *state.outgoing.lock().unwrap() = None;
    let task = tauri::async_runtime::spawn(run(app.clone()));
    *state.connection_task.lock().unwrap() = Some(task);
}

fn set_status(app: &AppHandle, status: &str) {
    state::update_shared(app, |shared| shared.status = status.into());
}

async fn run(app: AppHandle) {
    loop {
        let settings = app.state::<AppState>().shared.lock().unwrap().settings.clone();
        if !settings.is_configured() {
            return set_status(&app, "unconfigured");
        }
        state::update_shared(&app, |shared| {
            shared.status = "connecting".into();
            shared.partner = None;
        });
        match connect_async(settings.server_url.as_str()).await {
            Ok((socket, _)) => session(&app, socket, &settings).await,
            Err(tungstenite::Error::Url(_)) => return set_status(&app, "bad_url"),
            Err(_) => {}
        }
        *app.state::<AppState>().outgoing.lock().unwrap() = None;
        state::update_shared(&app, |shared| {
            if shared.status != "room_full" {
                shared.status = "offline".into();
            }
        });
        tokio::time::sleep(RECONNECT_DELAY).await;
    }
}

async fn session(app: &AppHandle, socket: Socket, settings: &Settings) {
    let (mut writer, mut reader) = socket.split();
    let (sender, mut receiver) = unbounded_channel::<String>();
    *app.state::<AppState>().outgoing.lock().unwrap() = Some(sender);

    let join = json!({
        "type": "join",
        "room": settings.room,
        "userId": settings.user_id,
        "name": settings.name,
        "character": settings.character
    });
    if writer.send(WsMessage::Text(join.to_string().into())).await.is_err() {
        return;
    }

    loop {
        tokio::select! {
            incoming = reader.next() => match incoming {
                Some(Ok(WsMessage::Text(text))) => {
                    if !handle_server_message(app, text.as_str()) {
                        let _ = writer.close().await;
                        return;
                    }
                }
                Some(Ok(WsMessage::Close(_))) | Some(Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
            outgoing = receiver.recv() => match outgoing {
                Some(text) => {
                    if writer.send(WsMessage::Text(text.into())).await.is_err() {
                        return;
                    }
                }
                None => return,
            },
        }
    }
}

fn update_sent(app: &AppHandle, ids: &[String], sent_state: &str) {
    state::update_shared(app, |shared| {
        for item in shared.sent.iter_mut().filter(|item| ids.contains(&item.id)) {
            item.state = sent_state.into();
        }
    });
}

fn string_field(data: &Value, key: &str) -> String {
    data[key].as_str().unwrap_or_default().to_string()
}

fn handle_server_message(app: &AppHandle, text: &str) -> bool {
    let Ok(data) = serde_json::from_str::<Value>(text) else {
        return true;
    };
    match (data["type"].as_str().unwrap_or_default(), data["code"].as_str()) {
        ("joined", _) | ("partner", _) => {
            let partner = serde_json::from_value::<Partner>(data["partner"].clone()).ok();
            state::update_shared(app, |shared| {
                shared.partner = partner;
                shared.status = "online".into();
            });
        }
        ("message", _) => {
            if let Ok(message) = serde_json::from_value::<Message>(data["message"].clone()) {
                pet::receive(app, message);
            }
        }
        ("delivered", _) => {
            let sent_state = if data["queued"].as_bool().unwrap_or(false) { "queued" } else { "delivered" };
            update_sent(app, &[string_field(&data, "id")], sent_state);
        }
        ("seen", _) => {
            let ids: Vec<String> = serde_json::from_value(data["ids"].clone()).unwrap_or_default();
            update_sent(app, &ids, "seen");
        }
        ("error", Some("no_partner")) => update_sent(app, &[string_field(&data, "id")], "no_partner"),
        ("error", Some("room_full")) => {
            set_status(app, "room_full");
            return false;
        }
        _ => {}
    }
    true
}

fn send_to_server(app: &AppHandle, payload: Value) -> bool {
    app.state::<AppState>()
        .outgoing
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|sender| sender.send(payload.to_string()).is_ok())
}

pub fn send_seen(app: &AppHandle, ids: Vec<String>) {
    if !ids.is_empty() {
        send_to_server(app, json!({ "type": "seen", "ids": ids }));
    }
}

#[tauri::command]
pub fn send_message(app: AppHandle, text: String, action: Option<String>) -> bool {
    let text = text.trim().to_string();
    if text.is_empty() {
        return false;
    }
    let id = uuid::Uuid::new_v4().to_string();
    if !send_to_server(&app, json!({ "type": "send", "id": id, "text": text, "action": action })) {
        return false;
    }
    state::update_shared(&app, |shared| {
        shared.sent.insert(0, SentItem { id, text, state: "sending".into() });
        shared.sent.truncate(MAX_SENT_HISTORY);
    });
    true
}
