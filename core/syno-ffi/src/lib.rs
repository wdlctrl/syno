//! Ponte entre o núcleo e o app Android, gerada com UniFFI.

use std::future::Future;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use syno_core::{CoreEvent, FileError, SynoConfig, SynoCore, SynoError, TransferState};
use syno_protocol::{AppInfo, Capability, DeviceInfo, DeviceStatus, Media, MediaCommand, Message, Notification, NotificationAction, PhoneControl, Platform, ShelfContent};
use tokio::runtime::Runtime;
use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

uniffi::setup_scaffolding!();

#[cfg(target_os = "android")]
mod android;

const DELIVERY_TIMEOUT: Duration = Duration::from_secs(10);
const IMAGE_TIMEOUT: Duration = Duration::from_secs(60);
/// Metade do limite: em CBOR, cada byte de um ícone pode ocupar dois.
const MAX_ICON_BYTES: usize = syno_protocol::MAX_MESSAGE_SIZE / 2 - 1024 * 1024;

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("runtime do tokio")
    })
}

/// A mensagem já vem pronta para mostrar ao usuário.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum SynoException {
    #[error("{0}")]
    Failed(String),
}

impl From<SynoError> for SynoException {
    fn from(e: SynoError) -> Self {
        tracing::debug!("{e}");
        Self::Failed(match e {
            SynoError::Pairing(e) => e.to_string(),
            SynoError::NotPaired => "o outro dispositivo desfez o pareamento".into(),
            SynoError::NotConnected | SynoError::Transport(_) | SynoError::Session(_) => {
                "não foi possível falar com o outro dispositivo".into()
            }
            SynoError::PermissionDenied(reason) => reason,
            SynoError::Feature(_) => "recurso não disponível nos dois dispositivos".into(),
            e => e.to_string(),
        })
    }
}

type Result<T> = std::result::Result<T, SynoException>;

#[derive(uniffi::Record)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub os_version: String,
    pub app_version: String,
    pub connected: bool,
}

#[derive(uniffi::Record)]
pub struct Feature {
    pub key: String,
    pub enabled: bool,
    pub available: bool,
}

#[derive(uniffi::Record)]
pub struct PairingOffer {
    pub code: String,
    pub expires_in_secs: u64,
}

/// Tamanhos em bytes.
#[derive(uniffi::Record)]
pub struct Transfer {
    pub id: String,
    pub device_id: String,
    pub name: String,
    pub size: u64,
    pub transferred: u64,
    pub incoming: bool,
    pub outcome: Outcome,
}

#[derive(uniffi::Enum)]
pub enum Outcome {
    Active,
    /// A conexão caiu; continua sozinha se ela voltar a tempo.
    Waiting,
    /// `path` só vem em arquivos recebidos.
    Done { path: Option<String> },
    Cancelled,
    Failed { reason: String },
}

/// Tamanhos em bytes.
#[derive(uniffi::Record)]
pub struct Status {
    pub battery_level: u8,
    pub charging: bool,
    pub power_saver: bool,
    pub temperature_celsius: Option<f32>,
    pub storage_total: u64,
    pub storage_free: u64,
    pub memory_total: u64,
    pub memory_free: u64,
    pub wifi_dbm: Option<i32>,
    pub peripherals: Peripherals,
}

/// Os campos são explicados em `syno_protocol::Peripherals`.
#[derive(uniffi::Record)]
pub struct Peripherals {
    pub bluetooth_granted: bool,
    pub items: Vec<Peripheral>,
}

#[derive(uniffi::Record)]
pub struct Peripheral {
    pub name: String,
    pub kind: String,
    pub connection: String,
    pub battery: Option<u8>,
}

/// Os campos são explicados em `syno_protocol::Notification`.
#[derive(uniffi::Record)]
pub struct PhoneNotification {
    pub id: String,
    pub package: String,
    pub app: String,
    pub title: String,
    pub text: String,
    pub icon: Option<Vec<u8>>,
    pub actions: Vec<PhoneAction>,
    pub timestamp_ms: i64,
    pub dismissible: bool,
    pub alert: bool,
}

#[derive(uniffi::Record)]
pub struct PhoneAction {
    pub id: String,
    pub title: String,
    pub reply: bool,
}

/// Os campos são explicados em `syno_protocol::Media`.
#[derive(uniffi::Record)]
pub struct PhoneMedia {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_id: Option<i64>,
    pub artwork: Option<Vec<u8>>,
    pub playing: bool,
    pub position: u64,
    pub duration: Option<u64>,
    pub speed: f32,
    pub volume: Option<u8>,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_seek: bool,
}

#[derive(uniffi::Record)]
pub struct PhoneApp {
    pub package_name: String,
    pub name: String,
    pub version: String,
    /// PNG pequeno.
    pub icon: Vec<u8>,
    pub updated_ms: i64,
    pub installed_ms: i64,
}

#[derive(uniffi::Enum)]
pub enum PlayerCommand {
    Play,
    Pause,
    Next,
    Previous,
    Seek { position: u64 },
    Volume { percent: u8 },
}

#[derive(uniffi::Enum)]
pub enum Event {
    Paired { name: String },
    PairingLocked,
    ConnectionChanged,
    TextReceived { text: String },
    /// PNG ou JPEG.
    ImageReceived { data: Vec<u8> },
    /// Um PC quer ver um arquivo em miniatura; responda com `send_thumbnail`.
    ThumbnailRequested { device_id: String, id: String, path: String },
    /// Um PC quer o estado do aparelho agora; responda com `publish_status`.
    StatusRequested,
    TransferChanged { transfer: Transfer },
    /// Um PC quer a lista agora; responda com `publish_notifications`.
    NotificationsRequested,
    NotificationDismissed { id: String },
    NotificationActed { id: String, action_id: String, reply: Option<String> },
    /// Um PC quer saber o que está tocando; responda com `publish_media`, com a capa.
    MediaRequested,
    MediaCommanded { command: PlayerCommand },
    RingRequested,
    RingStopped,
    /// Um PC quer saber como estão; responda com `publish_controls`.
    ControlsRequested,
    /// Um PC quer a lista de apps; responda com `publish_apps`.
    AppsRequested,
    SilentChanged { on: bool },
    TorchChanged { on: bool },
    /// Leia de novo com `shelf`.
    ShelfChanged,
}

#[derive(uniffi::Record)]
pub struct ShelfItem {
    pub id: String,
    pub added_ms: i64,
    pub from: String,
    pub text: Option<String>,
    /// Só em arquivos.
    pub name: Option<String>,
    pub size: u64,
    /// Nulo enquanto o arquivo não chegar.
    pub path: Option<String>,
}

/// Chamado em uma thread do Rust.
#[uniffi::export(callback_interface)]
pub trait EventListener: Send + Sync {
    fn on_event(&self, event: Event);
}

#[derive(uniffi::Object)]
pub struct SynoNode {
    core: Arc<SynoCore>,
}

#[uniffi::export]
impl SynoNode {
    #[uniffi::constructor]
    pub fn open(data_dir: String, incoming_dir: String, device_name: String, os_version: String, listener: Box<dyn EventListener>) -> Result<Arc<Self>> {
        let config = SynoConfig {
            device_name,
            platform: Platform::Android,
            os_version,
            data_dir,
            downloads_dir: incoming_dir,
            resume_window: syno_core::DEFAULT_RESUME_WINDOW,
            allowed_capabilities: Capability::implemented(),
            enable_mdns: true,
            auto_connect: true,
        };
        let core = runtime().block_on(SynoCore::new(config))?;
        let mut events = core.subscribe();
        runtime().spawn(async move {
            loop {
                let event = match events.recv().await {
                    Ok(event) => event,
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                };
                if let Some(event) = translate(event) {
                    listener.on_event(event);
                }
            }
        });
        Ok(Arc::new(Self { core }))
    }

    pub async fn start(&self) -> Result<()> {
        self.run(|core| async move { core.start().await }).await
    }

    pub async fn stop(&self) -> Result<()> {
        self.run(|core| async move { core.stop().await }).await
    }

    pub async fn network_changed(&self) -> Result<()> {
        self.run(|core| async move { core.network_changed().await; Ok(()) }).await
    }

    pub async fn devices(&self) -> Result<Vec<Device>> {
        self.run(|core| async move {
            let connected = core.connected_devices().await;
            let mut devices: Vec<_> = core.get_paired_devices().await?.into_iter()
                .map(|d| Device::new(connected.contains(&d.id), d))
                .collect();
            devices.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.cmp(&b.name)));
            Ok(devices)
        }).await
    }

    pub async fn features(&self, device_id: String) -> Result<Vec<Feature>> {
        let id = parse_id(&device_id)?;
        self.run(move |core| async move {
            let mut features = Vec::new();
            for capability in Capability::all().into_iter().filter(|c| *c != Capability::Pairing) {
                let status = core.feature_manager().get_feature_status(id, capability).await;
                features.push(Feature {
                    key: format!("{capability:?}"),
                    enabled: status.enabled,
                    available: status.is_available(),
                });
            }
            features.sort_by_key(|f| !f.available);
            Ok(features)
        }).await
    }

    pub async fn set_feature(&self, device_id: String, key: String, enabled: bool) -> Result<()> {
        let id = parse_id(&device_id)?;
        let capability: Capability = serde_json::from_value(key.into())
            .map_err(|_| SynoException::Failed("recurso desconhecido".into()))?;
        self.run(move |core| async move { core.toggle_feature(id, capability, enabled).await }).await
    }

    pub async fn remove_device(&self, device_id: String) -> Result<()> {
        let id = parse_id(&device_id)?;
        self.run(move |core| async move { core.remove_device(id).await }).await
    }

    pub async fn start_pairing(&self) -> Result<PairingOffer> {
        self.run(|core| async move {
            let offer = core.start_pairing().await?;
            Ok(PairingOffer { code: offer.code, expires_in_secs: offer.expires_in_secs })
        }).await
    }

    pub async fn cancel_pairing(&self) -> Result<()> {
        self.run(|core| async move { core.cancel_pairing().await; Ok(()) }).await
    }

    /// Aceita o código de 6 dígitos ou o conteúdo do QR. Devolve o nome do outro dispositivo.
    pub async fn pair(&self, secret: String) -> Result<String> {
        self.run(move |core| async move {
            let device = if secret.trim().starts_with("syno1:") {
                core.pair_by_qr(secret.into_bytes()).await?
            } else {
                core.pair_by_code(secret).await?
            };
            Ok(device.name)
        }).await
    }

    /// Envia o estado do aparelho a quem estiver conectado e com o recurso ligado.
    pub async fn publish_status(&self, status: Status) -> Result<()> {
        let message = Message::DeviceStatus(DeviceStatus {
            battery_level: status.battery_level,
            charging: status.charging,
            power_saver: status.power_saver,
            temperature_celsius: status.temperature_celsius,
            storage_total: status.storage_total,
            storage_free: status.storage_free,
            memory_total: status.memory_total,
            memory_free: status.memory_free,
            wifi_dbm: status.wifi_dbm,
            peripherals: Some(syno_protocol::Peripherals {
                bluetooth_granted: status.peripherals.bluetooth_granted,
                items: status.peripherals.items.into_iter()
                    .map(|p| syno_protocol::Peripheral { name: p.name, kind: p.kind, connection: p.connection, battery: p.battery })
                    .collect(),
            }),
        });
        self.broadcast(message).await
    }

    /// Envia tudo o que está no aparelho a quem estiver com o recurso ligado.
    pub async fn publish_notifications(&self, granted: bool, items: Vec<PhoneNotification>) -> Result<()> {
        let items = items.into_iter().map(Into::into).collect();
        self.broadcast(Message::NotificationList { granted, items }).await
    }

    pub async fn publish_ringing(&self, ringing: bool) -> Result<()> {
        self.broadcast(Message::FindDeviceState { ringing }).await
    }

    /// `silent` nulo: falta o acesso. `torch` nulo: não há lanterna livre.
    pub async fn publish_controls(&self, silent: Option<bool>, torch: Option<bool>) -> Result<()> {
        self.broadcast(Message::PhoneControlsState { silent, torch }).await
    }

    pub async fn publish_apps(&self, apps: Vec<PhoneApp>) -> Result<()> {
        // Uma mensagem grande demais derrubaria a sessão: passou da conta, vai sem ícone.
        let mut room = MAX_ICON_BYTES;
        let apps = apps.into_iter().map(|a| {
            let fits = a.icon.len() <= room;
            room -= if fits { a.icon.len() } else { 0 };
            AppInfo {
                package_name: a.package_name,
                name: a.name,
                icon: fits.then_some(a.icon),
                version: a.version,
                updated: timestamp(a.updated_ms),
                installed: Some(timestamp(a.installed_ms)),
            }
        }).collect();
        self.broadcast(Message::AppListResponse { apps }).await
    }

    pub async fn publish_media(&self, granted: bool, media: Option<PhoneMedia>) -> Result<()> {
        self.broadcast(Message::MediaState { granted, media: media.map(Into::into) }).await
    }

    pub async fn post_notification(&self, item: PhoneNotification) -> Result<()> {
        self.broadcast(Message::NotificationPosted(item.into())).await
    }

    pub async fn remove_notification(&self, id: String) -> Result<()> {
        self.broadcast(Message::NotificationRemoved { id }).await
    }

    /// Assume o descritor, que é fechado aqui dê certo ou não. Só retorna quando
    /// o outro lado gravou o arquivo.
    pub async fn send_file(&self, device_id: String, name: String, descriptor: i32) -> Result<()> {
        let file = open_descriptor(descriptor)?;
        let id = parse_id(&device_id)?;
        self.run(move |core| async move { core.send_file(id, &name, file).await }).await
    }

    /// Pasta que os PCs com o recurso ligado podem ver; nula enquanto faltar a permissão.
    pub fn set_shared_root(&self, path: Option<String>) {
        self.core.set_shared_root(path.map(Into::into));
    }

    pub fn cancel_transfer(&self, id: String) -> Result<()> {
        self.core.cancel_transfer(parse_id(&id)?);
        Ok(())
    }

    /// Só retorna quando o outro lado recebeu.
    pub async fn send_text(&self, device_id: String, text: String) -> Result<()> {
        let id = parse_id(&device_id)?;
        self.run(move |core| async move {
            let message = Message::ClipboardText { content: text, timestamp: chrono::Utc::now() };
            core.deliver(id, message, DELIVERY_TIMEOUT).await
        }).await
    }

    /// PNG ou JPEG, até `max_image_size`. Só retorna quando o outro lado recebeu.
    pub async fn send_image(&self, device_id: String, data: Vec<u8>, mime: String) -> Result<()> {
        let id = parse_id(&device_id)?;
        self.run(move |core| async move {
            let message = Message::ClipboardImage { data, mime, timestamp: chrono::Utc::now() };
            core.deliver(id, message, IMAGE_TIMEOUT).await
        }).await
    }

    pub async fn shelf(&self) -> Result<Vec<ShelfItem>> {
        self.run(|core| async move {
            Ok(core.shelf().await.into_iter().map(|e| {
                let (text, name, size) = match e.item.content {
                    ShelfContent::Text { text } => (Some(text), None, 0),
                    ShelfContent::File { name, size } => (None, Some(name), size),
                };
                ShelfItem {
                    id: e.item.id.to_string(),
                    added_ms: e.item.added.timestamp_millis(),
                    from: e.item.from,
                    text,
                    name,
                    size,
                    path: e.path.map(|p| p.to_string_lossy().into_owned()),
                }
            }).collect())
        }).await
    }

    pub async fn shelve_text(&self, text: String) -> Result<()> {
        self.run(move |core| async move { core.shelve_text(text).await }).await
    }

    pub async fn shelve_file(&self, name: String, descriptor: i32) -> Result<()> {
        let file = open_descriptor(descriptor)?;
        self.run(move |core| async move { core.shelve_file(&name, file).await }).await
    }

    /// Copia para a pasta dos recebidos e devolve onde ficou.
    pub async fn save_from_shelf(&self, id: String) -> Result<String> {
        let id = parse_id(&id)?;
        self.run(move |core| async move { Ok(core.save_from_shelf(id).await?.to_string_lossy().into_owned()) }).await
    }

    pub async fn unshelve(&self, id: String) -> Result<()> {
        let id = parse_id(&id)?;
        self.run(move |core| async move { core.unshelve(id).await }).await
    }

    /// Caminho real de um arquivo pedido por um PC; nulo se ele não puder ver.
    pub fn shared_file(&self, path: String) -> Option<String> {
        self.core.shared_file(&path)?.into_os_string().into_string().ok()
    }

    pub async fn send_thumbnail(&self, device_id: String, id: String, data: Option<Vec<u8>>) -> Result<()> {
        let (device_id, id) = (parse_id(&device_id)?, parse_id(&id)?);
        self.run(move |core| async move {
            core.send_message(device_id, Message::FileThumbnailResponse { id, data }).await
        }).await
    }
}

#[uniffi::export]
pub fn max_image_size() -> u64 {
    syno_protocol::MAX_IMAGE_SIZE as u64
}

impl SynoNode {
    async fn broadcast(&self, message: Message) -> Result<()> {
        self.run(move |core| async move { core.broadcast(message).await; Ok(()) }).await
    }

    /// Roda no nosso runtime: quem chama é uma corrotina, fora do tokio.
    async fn run<T, F>(&self, task: impl FnOnce(Arc<SynoCore>) -> F) -> Result<T>
    where
        T: Send + 'static,
        F: Future<Output = syno_core::Result<T>> + Send + 'static,
    {
        runtime().spawn(task(self.core.clone())).await
            .map_err(|e| SynoException::Failed(format!("erro interno: {e}")))?
            .map_err(Into::into)
    }
}

impl From<PhoneMedia> for Media {
    fn from(m: PhoneMedia) -> Self {
        Self {
            app: m.app,
            title: m.title,
            artist: m.artist,
            album: m.album,
            artwork_id: m.artwork_id,
            artwork: m.artwork,
            playing: m.playing,
            position: m.position,
            duration: m.duration,
            speed: m.speed,
            volume: m.volume,
            can_next: m.can_next,
            can_previous: m.can_previous,
            can_seek: m.can_seek,
        }
    }
}

impl From<MediaCommand> for PlayerCommand {
    fn from(c: MediaCommand) -> Self {
        match c {
            MediaCommand::Play => Self::Play,
            MediaCommand::Pause => Self::Pause,
            MediaCommand::Next => Self::Next,
            MediaCommand::Previous => Self::Previous,
            MediaCommand::Seek(position) => Self::Seek { position },
            MediaCommand::Volume(percent) => Self::Volume { percent },
        }
    }
}

impl From<PhoneNotification> for Notification {
    fn from(n: PhoneNotification) -> Self {
        Self {
            id: n.id,
            package: n.package,
            app: n.app,
            title: n.title,
            text: n.text,
            icon: n.icon,
            actions: n.actions.into_iter()
                .map(|a| NotificationAction { id: a.id, title: a.title, reply: a.reply })
                .collect(),
            timestamp: timestamp(n.timestamp_ms),
            dismissible: n.dismissible,
            alert: n.alert,
        }
    }
}

impl Device {
    fn new(connected: bool, d: DeviceInfo) -> Self {
        Self {
            id: d.id.to_string(),
            name: d.name,
            platform: format!("{:?}", d.platform),
            os_version: d.os_version,
            app_version: d.app_version,
            connected,
        }
    }
}

fn timestamp(ms: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp_millis(ms).unwrap_or_else(chrono::Utc::now)
}

#[cfg(unix)]
fn open_descriptor(descriptor: i32) -> Result<std::fs::File> {
    use std::os::fd::FromRawFd;
    // SAFETY: o app entrega um descritor destacado com `detachFd`, que ninguém mais fecha.
    Ok(unsafe { std::fs::File::from_raw_fd(descriptor) })
}

#[cfg(not(unix))]
fn open_descriptor(_: i32) -> Result<std::fs::File> {
    Err(SynoException::Failed("não suportado neste sistema".into()))
}

fn parse_id(id: &str) -> Result<Uuid> {
    id.parse().map_err(|_| SynoException::Failed("dispositivo inválido".into()))
}

fn translate(event: CoreEvent) -> Option<Event> {
    match event {
        CoreEvent::Paired { device } => Some(Event::Paired { name: device.name }),
        CoreEvent::PairingLocked => Some(Event::PairingLocked),
        CoreEvent::Connected { .. } | CoreEvent::Disconnected { .. } => Some(Event::ConnectionChanged),
        CoreEvent::Message { device_id, message } => match *message {
            Message::ClipboardText { content, .. } => Some(Event::TextReceived { text: content }),
            Message::ClipboardImage { data, .. } => Some(Event::ImageReceived { data }),
            Message::FileThumbnailRequest { id, path } => Some(Event::ThumbnailRequested {
                device_id: device_id.to_string(),
                id: id.to_string(),
                path,
            }),
            Message::DeviceStatusRequest => Some(Event::StatusRequested),
            Message::FindDeviceRing => Some(Event::RingRequested),
            Message::FindDeviceStop => Some(Event::RingStopped),
            Message::AppListRequest => Some(Event::AppsRequested),
            Message::PhoneControlsRequest => Some(Event::ControlsRequested),
            Message::PhoneControlSet(PhoneControl::Silent(on)) => Some(Event::SilentChanged { on }),
            Message::PhoneControlSet(PhoneControl::Torch(on)) => Some(Event::TorchChanged { on }),
            Message::MediaRequest => Some(Event::MediaRequested),
            Message::MediaCommand(command) => Some(Event::MediaCommanded { command: command.into() }),
            Message::NotificationsRequest => Some(Event::NotificationsRequested),
            Message::NotificationRemoved { id } => Some(Event::NotificationDismissed { id }),
            Message::NotificationAction { id, action_id, reply } => Some(Event::NotificationActed { id, action_id, reply }),
            _ => None,
        },
        CoreEvent::ShelfChanged => Some(Event::ShelfChanged),
        // Por enquanto, só o PC guarda pastas sincronizadas.
        CoreEvent::FoldersChanged => None,
        CoreEvent::Transfer(t) => Some(Event::TransferChanged {
            transfer: Transfer {
                id: t.id.to_string(),
                device_id: t.device_id.to_string(),
                name: t.name,
                size: t.size,
                transferred: t.transferred,
                incoming: t.incoming,
                outcome: match t.state {
                    TransferState::Active => Outcome::Active,
                    TransferState::Waiting => Outcome::Waiting,
                    TransferState::Done { path } => Outcome::Done { path: path.map(|p| p.to_string_lossy().into_owned()) },
                    TransferState::Failed(FileError::Cancelled) => Outcome::Cancelled,
                    TransferState::Failed(e) => Outcome::Failed { reason: e.to_string() },
                },
            },
        }),
        // `send_text` já devolve esse caso como erro.
        CoreEvent::Refused { .. } => None,
    }
}
