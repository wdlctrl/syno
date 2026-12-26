use tauri::{AppHandle, Emitter};
use syno_core::{Activity, CoreEvent, SynoCore, Transfer, TransferState};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_notification::NotificationExt;
use tokio::sync::broadcast::error::RecvError;
use syno_protocol::{DeviceInfo, Capability, Message, Conversation, ClipboardItem};
use uuid::Uuid;
use std::sync::Arc;
use std::time::Duration;
use crate::{clipboard, shelf, media::{self, Players}, notifications::{self, Notifications}, StatusSnapshot, Statuses};

pub fn emit_device_paired(app: &AppHandle, device: &DeviceInfo) {
    let _ = app.emit("device-paired", device);
}

pub fn emit_device_removed(app: &AppHandle, device_id: Uuid) {
    let _ = app.emit("device-removed", device_id);
}

pub fn emit_message_received(app: &AppHandle, device_id: Uuid, conversation: &Conversation) {
    let _ = app.emit("message-received", serde_json::json!({
        "deviceId": device_id,
        "conversation": conversation
    }));
}

pub fn emit_clipboard_received(app: &AppHandle, device_id: Uuid, item: &ClipboardItem) {
    let _ = app.emit("clipboard-received", serde_json::json!({
        "deviceId": device_id,
        "item": item
    }));
}

pub fn emit_file_transfer(app: &AppHandle, transfer: &Transfer) {
    let (state, folder, error) = match &transfer.state {
        TransferState::Active => ("active", None, None),
        TransferState::Waiting => ("waiting", None, None),
        TransferState::Done { path } => ("done", path.as_ref().and_then(|p| p.parent()), None),
        TransferState::Failed(e) => ("failed", None, Some(e.to_string())),
    };
    let _ = app.emit("file-transfer", serde_json::json!({
        "id": transfer.id,
        "deviceId": transfer.device_id,
        "name": transfer.name,
        "size": transfer.size,
        "transferred": transfer.transferred,
        "incoming": transfer.incoming,
        "requested": transfer.requested,
        "state": state,
        "folder": folder,
        "error": error,
    }));
}

pub fn emit_call_incoming(app: &AppHandle, device_id: Uuid, call_id: Uuid, number: &str, name: Option<&str>) {
    let _ = app.emit("call-incoming", serde_json::json!({
        "deviceId": device_id,
        "callId": call_id,
        "number": number,
        "name": name
    }));
}

pub fn emit_call_state_changed(app: &AppHandle, device_id: Uuid, call_id: Uuid, state: &str) {
    let _ = app.emit("call-state-changed", serde_json::json!({
        "deviceId": device_id,
        "callId": call_id,
        "state": state
    }));
}

pub fn emit_screen_frame(app: &AppHandle, device_id: Uuid, data: Vec<u8>, width: u32, height: u32) {
    let _ = app.emit("screen-frame", serde_json::json!({
        "deviceId": device_id,
        "data": data,
        "width": width,
        "height": height
    }));
}

pub fn emit_capability_changed(app: &AppHandle, device_id: Uuid, capability: Capability, enabled: bool) {
    let _ = app.emit("capability-changed", serde_json::json!({
        "deviceId": device_id,
        "capability": format!("{:?}", capability),
        "enabled": enabled
    }));
}

pub fn emit_device_status(app: &AppHandle, device_id: Uuid, snapshot: &StatusSnapshot) {
    let _ = app.emit("device-status", serde_json::json!({
        "deviceId": device_id,
        "snapshot": snapshot
    }));
}

const SYNC_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// O telefone não avisa quando uma pasta muda: o PC confere ao conectar e de tempos em tempos.
fn sync_regularly(core: Arc<SynoCore>) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(SYNC_INTERVAL).await;
            for device_id in core.connected_devices().await {
                sync(&core, device_id).await;
            }
        }
    });
}

async fn sync(core: &SynoCore, device_id: Uuid) {
    if let Err(e) = core.sync_folders(device_id).await {
        tracing::warn!("pastas não sincronizadas: {e}");
    }
}

/// Repassa os eventos do núcleo para a interface.
pub fn start_event_listener(app: AppHandle, core: Arc<SynoCore>, statuses: Statuses, notifications: Notifications, players: Players) {
    let mut events = core.subscribe();
    sync_regularly(core.clone());
    tauri::async_runtime::spawn(async move {
        loop {
            match events.recv().await {
                Ok(event) => {
                    if let CoreEvent::Connected { device_id } = event {
                        let core = core.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(e) = core.send_message(device_id, Message::DeviceStatusRequest).await {
                                tracing::debug!("estado não pedido a {device_id}: {e}");
                            }
                            if let Err(e) = notifications::request(&core, device_id).await {
                                tracing::debug!("notificações não pedidas a {device_id}: {e}");
                            }
                            if let Err(e) = media::request(&core, device_id).await {
                                tracing::debug!("mídia não pedida a {device_id}: {e}");
                            }
                            sync(&core, device_id).await;
                        });
                    }
                    if let Some((device_id, activity)) = forward(&app, &core, &statuses, &notifications, &players, event) {
                        record(&app, &core, device_id, activity).await;
                    }
                }
                Err(RecvError::Lagged(n)) => tracing::warn!("{n} eventos perdidos"),
                Err(RecvError::Closed) => break,
            }
        }
    });
}

/// Guarda na linha do tempo e atualiza a interface.
pub async fn record(app: &AppHandle, core: &SynoCore, device_id: Uuid, activity: Activity) {
    if let Err(e) = core.record(device_id, activity).await {
        tracing::warn!("linha do tempo não gravada: {e}");
    }
    emit_timeline(app, core).await;
}

pub async fn emit_timeline(app: &AppHandle, core: &SynoCore) {
    let _ = app.emit("timeline", core.timeline().await);
}

/// Devolve o que deve entrar na linha do tempo.
fn forward(app: &AppHandle, core: &Arc<SynoCore>, statuses: &Statuses, notifications: &Notifications, players: &Players, event: CoreEvent) -> Option<(Uuid, Activity)> {
    match event {
        CoreEvent::Paired { device } => emit_device_paired(app, &device),
        CoreEvent::PairingLocked => {
            let _ = app.emit("pairing-locked", ());
        }
        CoreEvent::Connected { device_id } => {
            let _ = app.emit("device-connected", device_id);
            return Some((device_id, Activity::Connected));
        }
        CoreEvent::Disconnected { device_id } => {
            players.forget(device_id);
            let _ = app.emit("device-disconnected", device_id);
            return Some((device_id, Activity::Disconnected));
        }
        CoreEvent::Refused { device_id, capability } => {
            if capability == Capability::Notifications {
                notifications.forget(device_id);
            }
            if capability == Capability::MediaControls {
                players.forget(device_id);
            }
            emit_capability_changed(app, device_id, capability, false);
        }
        CoreEvent::ShelfChanged => {
            let (app, core) = (app.clone(), core.clone());
            tauri::async_runtime::spawn(async move {
                let _ = app.emit("shelf", shelf::items(&core).await);
            });
        }
        CoreEvent::FoldersChanged => {
            let (app, core) = (app.clone(), core.clone());
            tauri::async_runtime::spawn(async move {
                match core.synced_folders().await {
                    Ok(folders) => { let _ = app.emit("synced-folders", folders); }
                    Err(e) => tracing::warn!("pastas sincronizadas não lidas: {e}"),
                }
            });
        }
        CoreEvent::Transfer(transfer) => {
            if transfer.incoming && !transfer.requested && matches!(transfer.state, TransferState::Done { .. }) {
                // A janela pode estar fechada na bandeja.
                if let Err(e) = app.notification().builder().title("Arquivo recebido").body(&transfer.name).show() {
                    tracing::debug!("notificação não mostrada: {e}");
                }
            }
            emit_file_transfer(app, &transfer);
            return finished(&transfer).map(|activity| (transfer.device_id, activity));
        }
        CoreEvent::Message { device_id, message } => match *message {
            Message::ClipboardText { content, .. } => match app.clipboard().write_text(content) {
                Ok(()) => {
                    let _ = app.emit("clipboard-received", "text");
                    return Some((device_id, Activity::TextReceived));
                }
                Err(e) => tracing::warn!("não foi possível gravar o clipboard: {e}"),
            },
            Message::ClipboardImage { data, .. } => image_received(app, core, device_id, data),
            Message::DeviceStatus(status) => {
                let snapshot = StatusSnapshot { status, received_at: chrono::Utc::now() };
                statuses.lock().unwrap().insert(device_id, snapshot.clone());
                emit_device_status(app, device_id, &snapshot);
            }
            Message::FindDeviceState { ringing } => {
                let _ = app.emit("phone-ringing", serde_json::json!({ "deviceId": device_id, "ringing": ringing }));
            }
            Message::PhoneControlsState { silent, torch } => {
                let _ = app.emit("phone-controls", serde_json::json!({
                    "deviceId": device_id,
                    "controls": { "silent": silent, "torch": torch },
                }));
            }
            Message::MediaState { granted, media } => players.update(app, device_id, granted, media),
            Message::NotificationList { granted, items } => notifications.replace(app, device_id, granted, items),
            Message::NotificationPosted(n) => notifications.post(app, device_id, n),
            Message::NotificationRemoved { id } => notifications.remove(app, device_id, &id),
            _ => {}
        },
    }
    None
}

/// Abrir uma foto grande demora: fica fora da fila de eventos.
fn image_received(app: &AppHandle, core: &Arc<SynoCore>, device_id: Uuid, data: Vec<u8>) {
    let (app, core) = (app.clone(), core.clone());
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        let written = tauri::async_runtime::spawn_blocking(move || {
            anyhow::Ok(handle.clipboard().write_image(&clipboard::decode(&data)?)?)
        }).await;
        match written {
            Ok(Ok(())) => {
                let _ = app.emit("clipboard-received", "image");
                record(&app, &core, device_id, Activity::ImageReceived).await;
            }
            Ok(Err(e)) => tracing::warn!("imagem copiada não gravada: {e}"),
            Err(e) => tracing::warn!("imagem copiada não gravada: {e}"),
        }
    });
}

fn finished(transfer: &Transfer) -> Option<Activity> {
    let name = transfer.name.clone();
    match &transfer.state {
        TransferState::Active | TransferState::Waiting => None,
        TransferState::Done { path } if transfer.incoming => Some(Activity::FileReceived {
            name,
            folder: path.as_ref().and_then(|p| p.parent()).map(|p| p.display().to_string()),
        }),
        TransferState::Done { .. } => Some(Activity::FileSent { name }),
        TransferState::Failed(e) => Some(Activity::FileFailed { name, incoming: transfer.incoming, error: e.to_string() }),
    }
}
