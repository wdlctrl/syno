use base64::{engine::general_purpose::STANDARD, Engine};
use tauri::{State, AppHandle, Manager};
use syno_core::{Activity, FileError, SyncedFolder, SynoCore, SynoError, TimelineEntry};
use syno_protocol::{DeviceInfo, ShelfContent, Capability, MediaCommand, PhoneControl, Message, ClipboardItem, FileListing, Conversation, MessageAttachment};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;
use std::sync::Arc;
use std::time::Duration;
use crate::{clipboard, shelf::{self, ShelfItem}, notifications::PhoneNotifications, AppState, StatusSnapshot};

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
pub async fn remove_device(app: AppHandle, state: State<'_, AppState>, device_id: Uuid) -> Result<(), String> {
    state.notifications.forget(device_id);
    state.players.forget(device_id);
    state.core.remove_device(device_id).await.map_err(|e| e.to_string())?;
    crate::events::emit_timeline(&app, &state.core).await;
    Ok(())
}

/// O que aconteceu, do mais novo para o mais antigo. As mudanças saem em `timeline`.
#[tauri::command]
pub async fn get_timeline(state: State<'_, AppState>) -> Result<Vec<TimelineEntry>, String> {
    Ok(state.core.timeline().await)
}

#[tauri::command]
pub async fn clear_timeline(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.core.clear_timeline().await.map_err(|e| e.to_string())?;
    crate::events::emit_timeline(&app, &state.core).await;
    Ok(())
}

#[tauri::command]
pub async fn toggle_feature(state: State<'_, AppState>, device_id: Uuid, capability: Capability, enabled: bool) -> Result<(), String> {
    state.core.toggle_feature(device_id, capability, enabled).await.map_err(|e| e.to_string())?;
    if capability == Capability::Notifications && !enabled {
        state.notifications.forget(device_id);
    }
    if capability == Capability::MediaControls && !enabled {
        state.players.forget(device_id);
    }
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Copied {
    Text,
    Image,
}

enum Contents {
    Text(String),
    Image(Vec<u8>, &'static str),
}

async fn read_copied(app: &AppHandle) -> Result<Contents, String> {
    let app = app.clone();
    // Fora da thread principal: o próprio syno pode ser o dono do clipboard.
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(text) = app.clipboard().read_text().ok().filter(|text| !text.is_empty()) {
            return Ok(Contents::Text(text));
        }
        let image = app.clipboard().read_image().map_err(|_| "não há texto nem imagem copiados".to_string())?;
        let (data, mime) = clipboard::encode(&image).map_err(|e| e.to_string())?;
        Ok(Contents::Image(data, mime))
    }).await.map_err(|e| e.to_string())?
}

/// Envia o que está copiado no PC e diz o que era. Só retorna quando o telefone recebeu.
#[tauri::command]
pub async fn send_clipboard(app: AppHandle, state: State<'_, AppState>, device_id: Uuid) -> Result<Copied, String> {
    let timestamp = chrono::Utc::now();
    let (message, capability, copied, activity) = match read_copied(&app).await? {
        Contents::Text(content) => (Message::ClipboardText { content, timestamp }, Capability::ClipboardText, Copied::Text, Activity::TextSent),
        Contents::Image(data, mime) => (Message::ClipboardImage { data, mime: mime.into(), timestamp }, Capability::ClipboardImage, Copied::Image, Activity::ImageSent),
    };
    if !state.core.feature_manager().is_enabled(device_id, capability).await {
        let name = if matches!(copied, Copied::Text) { "Texto copiado" } else { "Imagens copiadas" };
        return Err(format!("ligue \"{name}\" em recursos, aqui e no telefone"));
    }
    state.core.deliver(device_id, message, Duration::from_secs(60)).await.map_err(explain)?;
    crate::events::record(&app, &state.core, device_id, activity).await;
    Ok(copied)
}

#[tauri::command]
pub async fn get_clipboard_history(state: State<'_, AppState>, device_id: Uuid, limit: usize) -> Result<Vec<ClipboardItem>, String> {
    let message = Message::ClipboardHistoryRequest { limit };
    state.core.send_message(device_id, message).await.map_err(|e| e.to_string())?;
    Ok(vec![])
}

#[tauri::command]
pub async fn list_files(state: State<'_, AppState>, device_id: Uuid, path: String) -> Result<FileListing, String> {
    state.core.list_files(device_id, &path).await.map_err(explain)
}

#[tauri::command]
pub async fn create_folder(state: State<'_, AppState>, device_id: Uuid, path: String, name: String) -> Result<(), String> {
    state.core.create_folder(device_id, &path, &name).await.map_err(explain)
}

/// `data:` pronto para a interface; vazio se o arquivo não tiver miniatura.
#[tauri::command]
pub async fn file_thumbnail(state: State<'_, AppState>, device_id: Uuid, path: String) -> Result<Option<String>, String> {
    let jpeg = state.core.thumbnail(device_id, &path).await.map_err(explain)?;
    Ok(jpeg.map(|jpeg| format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg))))
}

#[derive(serde::Serialize)]
pub struct PhoneApp {
    package: String,
    name: String,
    version: String,
    /// `data:` pronto para a interface.
    icon: Option<String>,
    updated: chrono::DateTime<chrono::Utc>,
    installed: Option<chrono::DateTime<chrono::Utc>>,
}

#[tauri::command]
pub async fn list_apps(state: State<'_, AppState>, device_id: Uuid) -> Result<Vec<PhoneApp>, String> {
    let apps = state.core.list_apps(device_id).await.map_err(explain)?;
    Ok(apps.into_iter().map(|a| PhoneApp {
        package: a.package_name,
        name: a.name,
        version: a.version,
        icon: a.icon.map(|png| format!("data:image/png;base64,{}", STANDARD.encode(png))),
        updated: a.updated,
        installed: a.installed,
    }).collect())
}

fn explain(e: SynoError) -> String {
    match e {
        SynoError::PermissionDenied(reason) => reason,
        SynoError::NotConnected | SynoError::Transport(_) | SynoError::Session(_) => "não foi possível falar com o telefone".into(),
        e => e.to_string(),
    }
}

/// Baixa um por vez para a pasta dos recebidos. O andamento sai em `file-transfer`.
#[tauri::command]
pub async fn download_files(state: State<'_, AppState>, device_id: Uuid, paths: Vec<String>) -> Result<(), String> {
    for path in paths {
        let name = path.rsplit('/').next().unwrap_or_default();
        state.core.download_file(device_id, &path).await.map_err(|e| format!("{name}: {}", explain(e)))?;
    }
    Ok(())
}

/// Abre o seletor do sistema e envia o que for escolhido, um arquivo por vez.
/// Com `folder`, vão para essa pasta do telefone.
/// Devolve quantos foram; 0 se nada foi escolhido. O andamento sai em `file-transfer`.
fn open_chosen(file: tauri_plugin_dialog::FilePath) -> Result<(String, std::fs::File), String> {
    let path = file.into_path().map_err(|e| e.to_string())?;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let file = std::fs::File::open(&path).map_err(|e| format!("{name}: {e}"))?;
    Ok((name, file))
}

#[tauri::command]
pub async fn send_files(app: AppHandle, state: State<'_, AppState>, device_id: Uuid, folder: Option<String>) -> Result<usize, String> {
    let (chosen, choice) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title("Enviar arquivos").pick_files(move |files| {
        let _ = chosen.send(files);
    });
    let files = choice.await.ok().flatten().unwrap_or_default();
    let count = files.len();
    for file in files {
        let (name, file) = open_chosen(file)?;
        match &folder {
            Some(folder) => state.core.send_file_to(device_id, folder, &name, file).await,
            None => state.core.send_file(device_id, &name, file).await,
        }.map_err(|e| format!("{name}: {}", explain(e)))?;
    }
    Ok(count)
}

#[derive(serde::Serialize)]
pub struct FolderResult {
    name: String,
    sent: usize,
    skipped: usize,
    failed: Vec<String>,
}

/// Abre o seletor do sistema e envia a pasta escolhida, com tudo dentro. Nulo se nada foi escolhido.
#[tauri::command]
pub async fn send_folder(app: AppHandle, state: State<'_, AppState>, device_id: Uuid, folder: String) -> Result<Option<FolderResult>, String> {
    let (chosen, choice) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title("Enviar uma pasta").pick_folder(move |folder| {
        let _ = chosen.send(folder);
    });
    let Some(source) = choice.await.ok().flatten() else { return Ok(None) };
    let source = source.into_path().map_err(|e| e.to_string())?;
    let done = state.core.send_folder(device_id, &folder, source).await.map_err(|e| match e {
        SynoError::File(FileError::Cancelled) => "envio cancelado; envie de novo para continuar de onde parou".into(),
        e => format!("{}; envie de novo para continuar de onde parou", explain(e)),
    })?;
    for failure in &done.failed {
        tracing::warn!("não foi para o telefone: {failure}");
    }
    Ok(Some(FolderResult { name: done.name, sent: done.sent, skipped: done.skipped, failed: done.failed }))
}

#[tauri::command]
pub async fn cancel_transfer(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state.core.cancel_transfer(id);
    Ok(())
}

const DELIVERY_TIMEOUT: Duration = Duration::from_secs(5);

/// Última lista recebida do telefone nesta execução, se houver.
#[tauri::command]
pub async fn get_notifications(state: State<'_, AppState>, device_id: Uuid) -> Result<Option<PhoneNotifications>, String> {
    Ok(state.notifications.get(device_id))
}

/// Pede uma lista nova; a resposta chega no evento `notifications`.
#[tauri::command]
pub async fn request_notifications(state: State<'_, AppState>, device_id: Uuid) -> Result<(), String> {
    crate::notifications::request(&state.core, device_id).await.map_err(|e| e.to_string())
}

/// A notificação só sai da lista quando o telefone confirmar que ela sumiu lá.
#[tauri::command]
pub async fn dismiss_notification(state: State<'_, AppState>, device_id: Uuid, id: String) -> Result<(), String> {
    state.core.deliver(device_id, Message::NotificationRemoved { id }, DELIVERY_TIMEOUT).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn act_on_notification(state: State<'_, AppState>, device_id: Uuid, id: String, action_id: String, reply: Option<String>) -> Result<(), String> {
    let message = Message::NotificationAction { id, action_id, reply };
    state.core.deliver(device_id, message, DELIVERY_TIMEOUT).await.map_err(|e| e.to_string())
}

/// O que está tocando, se o telefone já disse.
#[tauri::command]
pub async fn get_media(state: State<'_, AppState>, device_id: Uuid) -> Result<Option<serde_json::Value>, String> {
    Ok(state.players.get(device_id))
}

/// A resposta chega no evento `media`.
#[tauri::command]
pub async fn request_media(state: State<'_, AppState>, device_id: Uuid) -> Result<(), String> {
    crate::media::request(&state.core, device_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn control_media(state: State<'_, AppState>, device_id: Uuid, command: MediaCommand) -> Result<(), String> {
    state.core.deliver(device_id, Message::MediaCommand(command), DELIVERY_TIMEOUT).await.map_err(|e| e.to_string())
}

/// O telefone confirma no evento `phone-ringing`.
#[tauri::command]
pub async fn ring_phone(state: State<'_, AppState>, device_id: Uuid, ring: bool) -> Result<(), String> {
    let message = if ring { Message::FindDeviceRing } else { Message::FindDeviceStop };
    state.core.deliver(device_id, message, DELIVERY_TIMEOUT).await.map_err(|e| e.to_string())
}

/// A resposta chega no evento `phone-controls`.
#[tauri::command]
pub async fn request_phone_controls(state: State<'_, AppState>, device_id: Uuid) -> Result<(), String> {
    state.core.send_message(device_id, Message::PhoneControlsRequest).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_phone_control(state: State<'_, AppState>, device_id: Uuid, control: PhoneControl) -> Result<(), String> {
    state.core.deliver(device_id, Message::PhoneControlSet(control), DELIVERY_TIMEOUT).await.map_err(|e| e.to_string())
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

/// `None` na versão de desenvolvimento: ela depende do Vite e não abre sozinha.
#[tauri::command]
pub async fn get_autostart(app: AppHandle) -> Result<Option<bool>, String> {
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    app.autolaunch().is_enabled().map(Some).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("Só funciona no syno instalado".into());
    }
    let autostart = app.autolaunch();
    if enabled { autostart.enable() } else { autostart.disable() }.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_shelf(state: State<'_, AppState>) -> Result<Vec<ShelfItem>, String> {
    Ok(shelf::items(&state.core).await)
}

#[tauri::command]
pub async fn shelve_copied(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    match read_copied(&app).await? {
        Contents::Text(text) => state.core.shelve_text(text).await,
        Contents::Image(data, mime) => {
            let time = chrono::Local::now().format("%d-%m-%Y %Hh%M");
            let name = format!("imagem {time}.{}", if mime == "image/png" { "png" } else { "jpg" });
            let mut file = tempfile::tempfile().map_err(|e| e.to_string())?;
            std::io::Write::write_all(&mut file, &data).map_err(|e| e.to_string())?;
            std::io::Seek::rewind(&mut file).map_err(|e| e.to_string())?;
            state.core.shelve_file(&name, file).await
        }
    }.map_err(explain)
}

/// Devolve quantos foram escolhidos.
#[tauri::command]
pub async fn shelve_files(app: AppHandle, state: State<'_, AppState>) -> Result<usize, String> {
    let (chosen, choice) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title("Deixar na prateleira").pick_files(move |files| {
        let _ = chosen.send(files);
    });
    let files = choice.await.ok().flatten().unwrap_or_default();
    let count = files.len();
    for file in files {
        let (name, file) = open_chosen(file)?;
        state.core.shelve_file(&name, file).await.map_err(|e| format!("{name}: {}", explain(e)))?;
    }
    Ok(count)
}

#[tauri::command]
pub async fn copy_from_shelf(app: AppHandle, state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    let entry = state.core.shelf().await.into_iter().find(|e| e.item.id == id).ok_or("este item já saiu da prateleira")?;
    tauri::async_runtime::spawn_blocking(move || match (entry.item.content, entry.path) {
        (ShelfContent::Text { text }, _) => app.clipboard().write_text(text).map_err(|e| e.to_string()),
        (ShelfContent::File { .. }, Some(path)) => {
            let data = std::fs::read(path).map_err(|e| e.to_string())?;
            let image = clipboard::decode(&data).map_err(|_| "não foi possível abrir a imagem".to_string())?;
            app.clipboard().write_image(&image).map_err(|e| e.to_string())
        }
        (ShelfContent::File { .. }, None) => Err("o arquivo ainda não chegou neste dispositivo".into()),
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_from_shelf(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state.core.save_from_shelf(id).await.map(|_| ()).map_err(explain)
}

#[tauri::command]
pub async fn unshelve(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state.core.unshelve(id).await.map_err(explain)
}

/// As mudanças saem em `synced-folders`.
#[tauri::command]
pub async fn get_synced_folders(state: State<'_, AppState>) -> Result<Vec<SyncedFolder>, String> {
    state.core.synced_folders().await.map_err(explain)
}

/// Pergunta em que pasta do PC guardar e já começa. Devolve `false` se nada foi escolhido.
#[tauri::command]
pub async fn add_synced_folder(app: AppHandle, state: State<'_, AppState>, device_id: Uuid, path: String) -> Result<bool, String> {
    let (chosen, choice) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title(format!("Onde guardar {path}")).pick_folder(move |folder| {
        let _ = chosen.send(folder);
    });
    let Some(local) = choice.await.ok().flatten() else { return Ok(false) };
    let local = local.into_path().map_err(|e| e.to_string())?;
    let folder = state.core.add_synced_folder(device_id, &path, &local).await.map_err(explain)?;
    let core = state.core.clone();
    // O resultado aparece na própria pasta.
    tauri::async_runtime::spawn(async move { core.sync_folder(folder.id).await });
    Ok(true)
}

#[tauri::command]
pub async fn remove_synced_folder(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state.core.remove_synced_folder(id).await.map_err(explain)
}

#[tauri::command]
pub async fn sync_folder(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state.core.sync_folder(id).await.map_err(explain)
}
