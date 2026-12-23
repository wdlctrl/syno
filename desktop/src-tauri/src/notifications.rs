//! As notificações do telefone, só em memória.

use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use syno_core::SynoCore;
use syno_protocol::{Message, Notification, NotificationAction};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use uuid::Uuid;

#[derive(Clone, Default, serde::Serialize)]
pub struct PhoneNotifications {
    /// `false` quando falta a permissão no Android.
    granted: bool,
    items: Vec<Item>,
}

#[derive(Clone, serde::Serialize)]
struct Item {
    id: String,
    app: String,
    title: String,
    text: String,
    /// `data:` pronto para a interface.
    icon: Option<String>,
    actions: Vec<NotificationAction>,
    timestamp: chrono::DateTime<chrono::Utc>,
    dismissible: bool,
}

impl From<Notification> for Item {
    fn from(n: Notification) -> Self {
        Self {
            id: n.id,
            app: n.app,
            title: n.title,
            text: n.text,
            icon: n.icon.map(|png| format!("data:image/png;base64,{}", STANDARD.encode(png))),
            actions: n.actions,
            timestamp: n.timestamp,
            dismissible: n.dismissible,
        }
    }
}

#[derive(Clone, Default)]
pub struct Notifications(Arc<Mutex<HashMap<Uuid, PhoneNotifications>>>);

impl Notifications {
    pub fn get(&self, device_id: Uuid) -> Option<PhoneNotifications> {
        self.0.lock().unwrap().get(&device_id).cloned()
    }

    pub fn forget(&self, device_id: Uuid) {
        self.0.lock().unwrap().remove(&device_id);
    }

    fn update(&self, app: &AppHandle, device_id: Uuid, change: impl FnOnce(&mut PhoneNotifications)) {
        let mut all = self.0.lock().unwrap();
        let ours = all.entry(device_id).or_default();
        change(ours);
        let _ = app.emit("notifications", serde_json::json!({ "deviceId": device_id, "list": ours }));
    }

    pub fn replace(&self, app: &AppHandle, device_id: Uuid, granted: bool, items: Vec<Notification>) {
        self.update(app, device_id, |ours| {
            *ours = PhoneNotifications { granted, items: items.into_iter().map(Into::into).collect() };
        });
    }

    pub fn post(&self, app: &AppHandle, device_id: Uuid, notification: Notification) {
        if notification.alert {
            alert(app, &notification);
        }
        self.update(app, device_id, |ours| {
            ours.granted = true;
            ours.items.retain(|n| n.id != notification.id);
            ours.items.insert(0, notification.into());
        });
    }

    pub fn remove(&self, app: &AppHandle, device_id: Uuid, id: &str) {
        self.update(app, device_id, |ours| ours.items.retain(|n| n.id != id));
    }
}

/// Pede a lista ao telefone. Sem o recurso ligado aqui, não há o que pedir.
pub async fn request(core: &SynoCore, device_id: Uuid) -> syno_core::Result<()> {
    core.send_message(device_id, Message::NotificationsRequest).await
}

fn alert(app: &AppHandle, n: &Notification) {
    // Com o syno na frente, a lista já mostra.
    if app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false)) {
        return;
    }
    let title = if n.title.is_empty() { n.app.clone() } else { format!("{} · {}", n.title, n.app) };
    // Uma conversa vem com as últimas mensagens; o aviso mostra a mais nova.
    let body = n.text.lines().last().unwrap_or_default();
    if let Err(e) = app.notification().builder().title(title).body(escape_markup(body)).show() {
        tracing::debug!("notificação não mostrada: {e}");
    }
}

/// O texto vem de outros apps, e o sistema interpreta marcação no corpo do aviso.
fn escape_markup(text: &str) -> String {
    if cfg!(target_os = "linux") {
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(target_os = "linux")]
    fn markup_from_other_apps_is_shown_as_text() {
        assert_eq!(super::escape_markup("a < b & <img src=x>"), "a &lt; b &amp; &lt;img src=x&gt;");
    }
}
