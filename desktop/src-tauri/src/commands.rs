use tauri::{State, AppHandle, Manager};
use syno_core::SynoCore;
use syno_protocol::{DeviceInfo, Capability, Message, ClipboardItem, FileEntry, Notification, Conversation, MessageAttachment};
use uuid::Uuid;
use std::sync::Arc;
use crate::{AppState, StatusSnapshot};

#[tauri::command]
pub async fn pair_by_qr(state: State<'_, AppState>, qr_data: Vec<u8>) -> Result<DeviceInfo, String> {
    state.core.pair_by_qr(qr_data).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pair_by_code(state: State<'_, AppState>, code: String) -> Result<DeviceInfo, String> {
    state.core.pair_by_code(code).await.map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
pub struct PairingScreen {
    code: String,
    qr_svg: String,
    expires_in_secs: u64,
}

#[tauri::command]
pub async fn start_pairing(state: State<'_, AppState>) -> Result<PairingScreen, String> {
    let offer = state.core.start_pairing().await.map_err(|e| e.to_string())?;
    let qr = qrcode::QrCode::new(&offer.ticket).map_err(|e| e.to_string())?;
    let qr_svg = qr.render::<qrcode::render::svg::Color>().min_dimensions(192, 192).build();
    Ok(PairingScreen { code: offer.code, qr_svg, expires_in_secs: offer.expires_in_secs })
}

#[tauri::command]
pub async fn cancel_pairing(state: State<'_, AppState>) -> Result<(), String> {
    state.core.cancel_pairing().await;
    Ok(())
}

#[tauri::command]
pub async fn get_connected_devices(state: State<'_, AppState>) -> Result<Vec<Uuid>, String> {
    Ok(state.core.connected_devices().await)
}

#[tauri::command]
pub async fn get_paired_devices(state: State<'_, AppState>) -> Result<Vec<DeviceInfo>, String> {
    state.core.get_paired_devices().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_device(state: State<'_, AppState>, device_id: Uuid) -> Result<(), String> {
    state.core.remove_device(device_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn toggle_feature(state: State<'_, AppState>, device_id: Uuid, capability: Capability, enabled: bool) -> Result<(), String> {
    state.core.toggle_feature(device_id, capability, enabled).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_clipboard_text(state: State<'_, AppState>, device_id: Uuid, content: String) -> Result<(), String> {
    let message = Message::ClipboardText {
        content,
        timestamp: chrono::Utc::now(),
    };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_clipboard_image(state: State<'_, AppState>, device_id: Uuid, data: Vec<u8>, mime: String) -> Result<(), String> {
    let message = Message::ClipboardImage {
        data,
        mime,
        timestamp: chrono::Utc::now(),
    };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_clipboard_history(state: State<'_, AppState>, device_id: Uuid, limit: usize) -> Result<Vec<ClipboardItem>, String> {
    let message = Message::ClipboardHistoryRequest { limit };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())?;
    Ok(vec![])
}

#[tauri::command]
pub async fn list_files(state: State<'_, AppState>, device_id: Uuid, path: String, recursive: bool) -> Result<Vec<FileEntry>, String> {
    let message = Message::FileListRequest { path, recursive };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())?;
    Ok(vec![])
}

#[tauri::command]
pub async fn download_file(state: State<'_, AppState>, device_id: Uuid, path: String) -> Result<(), String> {
    let message = Message::FileDownloadRequest { path };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn upload_file(state: State<'_, AppState>, device_id: Uuid, path: String, data: Vec<u8>) -> Result<(), String> {
    let transfer_id = Uuid::new_v4();
    let mime = mime_guess::from_path(&path).first_or_octet_stream().to_string();
    
    let start = Message::FileTransferStart {
        transfer_id,
        name: std::path::Path::new(&path).file_name().unwrap().to_string_lossy().to_string(),
        size: data.len() as u64,
        mime,
    };
    state.core.send_message(device_id, start).await.map_err(|e| e.to_string())?;

    let chunk_size = 64 * 1024;
    for (offset, chunk) in data.chunks(chunk_size).enumerate() {
        let chunk_msg = Message::FileTransferChunk {
            transfer_id,
            offset: (offset * chunk_size) as u64,
            data: chunk.to_vec(),
        };
        state.core.send_message(device_id, chunk_msg).await.map_err(|e| e.to_string())?;
    }

    use sha2::{Sha256, Digest};
    let mut hasher = Sha256::new();
    hasher.update(&data);
    let sha256 = hasher.finalize().to_vec();

    let end = Message::FileTransferEnd { transfer_id, sha256 };
    state.core.send_message(device_id, end).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_notifications(state: State<'_, AppState>, device_id: Uuid) -> Result<Vec<Notification>, String> {
    Ok(vec![])
}

#[tauri::command]
pub async fn dismiss_notification(state: State<'_, AppState>, device_id: Uuid, id: String) -> Result<(), String> {
    let message = Message::NotificationRemoved { id };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reply_notification(state: State<'_, AppState>, device_id: Uuid, id: String, action_id: String, reply: Option<String>) -> Result<(), String> {
    let message = Message::NotificationAction { id, action_id, reply };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_messages(state: State<'_, AppState>, device_id: Uuid, limit: usize, offset: usize) -> Result<Vec<Conversation>, String> {
    let message = Message::MessageListRequest { limit, offset };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())?;
    Ok(vec![])
}

#[tauri::command]
pub async fn send_message(state: State<'_, AppState>, device_id: Uuid, conversation_id: String, content: String, attachments: Vec<MessageAttachment>) -> Result<(), String> {
    let message = Message::MessageSend { conversation_id, content, attachments };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_screen_mirror(state: State<'_, AppState>, device_id: Uuid, quality: u8) -> Result<(), String> {
    let quality = match quality {
        0 => syno_protocol::MirrorQuality::Low,
        1 => syno_protocol::MirrorQuality::Medium,
        2 => syno_protocol::MirrorQuality::High,
        _ => syno_protocol::MirrorQuality::Ultra,
    };
    let message = Message::ScreenMirrorStart { quality };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn stop_screen_mirror(state: State<'_, AppState>, device_id: Uuid) -> Result<(), String> {
    let message = Message::ScreenMirrorStop;
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_device_info(state: State<'_, AppState>, device_id: Uuid) -> Result<DeviceInfo, String> {
    let devices = state.core.get_paired_devices().await.map_err(|e| e.to_string())?;
    devices.into_iter().find(|d| d.id == device_id).ok_or("Device not found".to_string())
}

/// Último estado recebido do telefone nesta execução, se houver.
#[tauri::command]
pub async fn get_device_status(state: State<'_, AppState>, device_id: Uuid) -> Result<Option<StatusSnapshot>, String> {
    Ok(state.statuses.lock().unwrap().get(&device_id).cloned())
}

/// Pede um estado novo; a resposta chega no evento `device-status`.
#[tauri::command]
pub async fn request_device_status(state: State<'_, AppState>, device_id: Uuid) -> Result<(), String> {
    state.core.send_message(device_id, Message::DeviceStatusRequest).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_capability_status(state: State<'_, AppState>, device_id: Uuid) -> Result<serde_json::Value, String> {
    let core = &state.core;
    let matrix = core.capability_matrix();
    let features = core.feature_manager();
    let trust = core.trust_store();

    let status = matrix.get_capability_status(device_id).await;
    let mut result = serde_json::Map::new();

    for cap in Capability::all() {
        let feature_status = features.get_feature_status(device_id, cap).await;
        let is_enabled = status.enabled.contains(&cap);
        let is_available = status.available.contains(&cap);

        result.insert(
            format!("{:?}", cap),
            serde_json::json!({
                "enabled": is_enabled,
                "available": is_available,
                "implemented": Capability::implemented().contains(&cap),
                "allowed": feature_status.allowed,
                "mutual": feature_status.mutual,
                "requiresElevated": feature_status.requires_elevated,
                "requiresAdb": feature_status.requires_adb,
            })
        );
    }

    Ok(serde_json::Value::Object(result))
}

#[tauri::command]
pub async fn open_command_palette(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("command-palette") {
        window.show().unwrap();
        window.set_focus().unwrap();
    } else {
        tauri::WebviewWindowBuilder::new(&app, "command-palette", tauri::WebviewUrl::App("/command-palette".into()))
            .title("Command Palette")
            .inner_size(600.0, 400.0)
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .build()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}