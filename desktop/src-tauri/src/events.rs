use tauri::{AppHandle, Emitter};
use syno_core::{CoreEvent, SynoCore};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tokio::sync::broadcast::error::RecvError;
use syno_protocol::{DeviceInfo, Capability, Message, Notification, Conversation, ClipboardItem, FileEntry};
use uuid::Uuid;
use std::sync::Arc;
use crate::{StatusSnapshot, Statuses};

pub fn emit_device_paired(app: &AppHandle, device: &DeviceInfo) {
    let _ = app.emit("device-paired", device);
}

pub fn emit_device_removed(app: &AppHandle, device_id: Uuid) {
    let _ = app.emit("device-removed", device_id);
}

pub fn emit_notification_received(app: &AppHandle, device_id: Uuid, notification: &Notification) {
    let _ = app.emit("notification-received", serde_json::json!({
        "deviceId": device_id,
        "notification": notification
    }));
}

pub fn emit_notification_removed(app: &AppHandle, device_id: Uuid, id: &str) {
    let _ = app.emit("notification-removed", serde_json::json!({
        "deviceId": device_id,
        "id": id
    }));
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

pub fn emit_file_transfer_progress(app: &AppHandle, device_id: Uuid, transfer_id: Uuid, progress: f32) {
    let _ = app.emit("file-transfer-progress", serde_json::json!({
        "deviceId": device_id,
        "transferId": transfer_id,
        "progress": progress
    }));
}

pub fn emit_file_transfer_complete(app: &AppHandle, device_id: Uuid, transfer_id: Uuid, path: &str) {
    let _ = app.emit("file-transfer-complete", serde_json::json!({
        "deviceId": device_id,
        "transferId": transfer_id,
        "path": path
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

/// Repassa os eventos do núcleo para a interface.
pub fn start_event_listener(app: AppHandle, core: Arc<SynoCore>, statuses: Statuses) {
    let mut events = core.subscribe();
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
                        });
                    }
                    forward(&app, &statuses, event);
                }
                Err(RecvError::Lagged(n)) => tracing::warn!("{n} eventos perdidos"),
                Err(RecvError::Closed) => break,
            }
        }
    });
}

fn forward(app: &AppHandle, statuses: &Statuses, event: CoreEvent) {
    match event {
        CoreEvent::Paired { device } => emit_device_paired(app, &device),
        CoreEvent::PairingLocked => {
            let _ = app.emit("pairing-locked", ());
        }
        CoreEvent::Connected { device_id } => {
            let _ = app.emit("device-connected", device_id);
        }
        CoreEvent::Disconnected { device_id } => {
            let _ = app.emit("device-disconnected", device_id);
        }
        CoreEvent::Refused { device_id, capability } => emit_capability_changed(app, device_id, capability, false),
        CoreEvent::Message { device_id, message } => match *message {
            Message::ClipboardText { content, .. } => match app.clipboard().write_text(content) {
                Ok(()) => {
                    let _ = app.emit("clipboard-received", device_id);
                }
                Err(e) => tracing::warn!("não foi possível gravar o clipboard: {e}"),
            },
            Message::DeviceStatus(status) => {
                let snapshot = StatusSnapshot { status, received_at: chrono::Utc::now() };
                statuses.lock().unwrap().insert(device_id, snapshot.clone());
                emit_device_status(app, device_id, &snapshot);
            }
            _ => {}
        },
    }
}
