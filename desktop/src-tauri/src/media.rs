//! O que está tocando no telefone, só em memória.

use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use syno_core::SynoCore;
use syno_protocol::{Media, Message};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

struct Playing {
    media: Media,
    /// `data:` pronto para a interface.
    artwork: Option<String>,
    received: Instant,
}

struct Player {
    /// `false` quando falta a permissão no Android.
    granted: bool,
    playing: Option<Playing>,
}

#[derive(Clone, Default)]
pub struct Players(Arc<Mutex<HashMap<Uuid, Player>>>);

impl Players {
    pub fn get(&self, device_id: Uuid) -> Option<serde_json::Value> {
        self.0.lock().unwrap().get(&device_id).map(Player::view)
    }

    pub fn forget(&self, device_id: Uuid) {
        self.0.lock().unwrap().remove(&device_id);
    }

    pub fn update(&self, app: &AppHandle, device_id: Uuid, granted: bool, media: Option<Media>) {
        let mut all = self.0.lock().unwrap();
        let before = all.remove(&device_id).and_then(|p| p.playing);
        let player = Player { granted, playing: media.map(|m| Playing::new(m, before)) };
        let _ = app.emit("media", serde_json::json!({ "deviceId": device_id, "player": player.view() }));
        all.insert(device_id, player);
    }
}

impl Playing {
    /// A capa só vem quando muda; enquanto for a mesma, vale a que já está aqui.
    fn new(mut media: Media, before: Option<Playing>) -> Self {
        let artwork = match media.artwork.take() {
            Some(jpeg) => Some(format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg))),
            None => before.filter(|b| media.artwork_id.is_some() && b.media.artwork_id == media.artwork_id).and_then(|b| b.artwork),
        };
        Self { media, artwork, received: Instant::now() }
    }

    /// A música andou desde que o telefone avisou.
    fn position(&self) -> u64 {
        let m = &self.media;
        let ahead = if m.playing { (self.received.elapsed().as_millis() as f32 * m.speed) as u64 } else { 0 };
        (m.position + ahead).min(m.duration.unwrap_or(u64::MAX))
    }
}

impl Player {
    fn view(&self) -> serde_json::Value {
        let media = self.playing.as_ref().map(|p| {
            let mut view = serde_json::to_value(&p.media).unwrap_or_default();
            view["artwork"] = p.artwork.clone().into();
            view["position"] = p.position().into();
            view
        });
        serde_json::json!({ "granted": self.granted, "media": media })
    }
}

/// Pede tudo ao telefone. Sem o recurso ligado aqui, não há o que pedir.
pub async fn request(core: &SynoCore, device_id: Uuid) -> syno_core::Result<()> {
    core.send_message(device_id, Message::MediaRequest).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media(artwork_id: Option<i64>, artwork: Option<Vec<u8>>) -> Media {
        Media {
            app: "Akoue".into(),
            title: "Faixa".into(),
            artist: String::new(),
            album: String::new(),
            artwork_id,
            artwork,
            playing: false,
            position: 5_000,
            duration: Some(4_000),
            speed: 1.0,
            volume: None,
            can_next: true,
            can_previous: true,
            can_seek: true,
        }
    }

    #[test]
    fn artwork_is_kept_only_while_it_is_the_same() {
        let first = Playing::new(media(Some(1), Some(vec![1, 2, 3])), None);
        assert_eq!(first.artwork.as_deref(), Some("data:image/jpeg;base64,AQID"));
        let same = Playing::new(media(Some(1), None), Some(first));
        assert!(same.artwork.is_some());
        let other = Playing::new(media(Some(2), None), Some(same));
        assert!(other.artwork.is_none());
        assert!(Playing::new(media(None, None), Some(other)).artwork.is_none());
    }

    #[test]
    fn position_never_passes_the_end() {
        assert_eq!(Playing::new(media(None, None), None).position(), 4_000);
    }
}
