#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use syno_core::{SynoCore, SynoConfig};
use syno_protocol::{Capability, DeviceStatus, Platform};
use tauri::{Manager, State, WindowEvent};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

mod clipboard;
mod commands;
mod shelf;
mod events;
mod media;
mod notifications;
mod tray;
mod window;

use commands::*;
use events::*;
use media::Players;
use notifications::Notifications;
use tray::*;
use window::*;

/// Estado do telefone e quando ele chegou.
#[derive(Clone, serde::Serialize)]
pub struct StatusSnapshot {
    #[serde(flatten)]
    status: DeviceStatus,
    received_at: chrono::DateTime<chrono::Utc>,
}

type Statuses = Arc<Mutex<HashMap<Uuid, StatusSnapshot>>>;

struct AppState {
    core: Arc<SynoCore>,
    statuses: Statuses,
    notifications: Notifications,
    players: Players,
}

/// Passado pela abertura automática: o app começa só na bandeja.
const HIDDEN_ARG: &str = "--hidden";

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let config = SynoConfig {
        device_name: hostname::get()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        platform: current_platform(),
        data_dir: default_data_dir(),
        allowed_capabilities: Capability::implemented(),
        enable_mdns: true,
        auto_connect: true,
        ..Default::default()
    };

    tauri::Builder::default()
        // Precisa ser o primeiro: abrir o syno de novo só mostra a janela que já existe.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.iter().any(|a| a == HIDDEN_ARG) {
                return;
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::Builder::new().arg(HIDDEN_ARG).build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_store::Builder::new().build())
        .setup(move |app| {
            // Só aqui, depois de saber que é a única instância: o banco aceita um processo por vez.
            let core = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(async {
                    let core = SynoCore::new(config).await?;
                    core.start().await?;
                    Ok::<_, syno_core::SynoError>(core)
                })
            })?;
            let statuses = Statuses::default();
            let notifications = Notifications::default();
            let players = Players::default();
            app.manage(AppState {
                core: core.clone(),
                statuses: statuses.clone(),
                notifications: notifications.clone(),
                players: players.clone(),
            });
            setup_window(app.handle())?;
            setup_tray(app.handle())?;
            // Sem suporte a atalhos globais (ex.: Wayland), o app continua abrindo.
            if let Err(e) = setup_global_shortcuts(app.handle()) {
                tracing::warn!("atalho global indisponível: {e}");
            }
            start_event_listener(app.handle().clone(), core, statuses, notifications, players);
            if !std::env::args().any(|a| a == HIDDEN_ARG) {
                if let Some(window) = app.get_webview_window("main") {
                    window.show()?;
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            pair_by_qr,
            pair_by_code,
            start_pairing,
            cancel_pairing,
            get_connected_devices,
            get_paired_devices,
            remove_device,
            get_timeline,
            clear_timeline,
            toggle_feature,
            send_clipboard,
            get_shelf,
            shelve_copied,
            shelve_files,
            copy_from_shelf,
            save_from_shelf,
            unshelve,
            get_synced_folders,
            add_synced_folder,
            remove_synced_folder,
            sync_folder,
            get_clipboard_history,
            list_files,
            create_folder,
            list_apps,
            file_thumbnail,
            download_files,
            send_files,
            send_folder,
            cancel_transfer,
            get_notifications,
            request_notifications,
            dismiss_notification,
            act_on_notification,
            get_media,
            request_media,
            control_media,
            ring_phone,
            request_phone_controls,
            set_phone_control,
            get_messages,
            send_message,
            start_screen_mirror,
            stop_screen_mirror,
            get_device_info,
            get_capability_status,
            get_device_status,
            request_device_status,
            open_command_palette,
            get_autostart,
            set_autostart,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                window.hide().unwrap();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn current_platform() -> Platform {
    #[cfg(target_os = "windows")]
    return Platform::Windows;
    #[cfg(target_os = "linux")]
    return Platform::Linux;
    #[cfg(target_os = "macos")]
    return Platform::MacOS;
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    return Platform::Linux;
}

fn default_data_dir() -> String {
    dirs::data_dir()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("syno")
        .to_string_lossy()
        .to_string()
}