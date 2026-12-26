use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};

pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_MESSAGE_SIZE: usize = 16 * 1024 * 1024;
/// Imagem copiada, com folga para o resto da mensagem.
pub const MAX_IMAGE_SIZE: usize = 15 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Capability {
    Pairing = 0,
    ClipboardText = 1,
    ClipboardImage = 2,
    ClipboardHistory = 3,
    FileTransfer = 4,
    FileManager = 5,
    SyncedFolders = 6,
    Notifications = 7,
    NotificationReply = 8,
    NotificationActions = 9,
    Calls = 10,
    CallHistory = 11,
    Messages = 12,
    MessagesSend = 13,
    MessagesMms = 14,
    ScreenMirroring = 15,
    ScreenRecording = 16,
    PhoneApps = 17,
    KeyboardInput = 18,
    TouchInput = 19,
    PhoneControls = 20,
    Touchpad = 21,
    AirMouse = 22,
    Keyboard = 23,
    VoiceTyping = 24,
    PresentationRemote = 25,
    Deck = 26,
    PcFileBrowser = 27,
    PcLock = 28,
    PcSleep = 29,
    PcWake = 30,
    Webcam = 31,
    PhotoScan = 32,
    PhoneSpeaker = 33,
    PhoneMic = 34,
    PcAudioToPhone = 35,
    MediaControls = 36,
    Battery = 37,
    FindDevice = 38,
    Timeline = 39,
    CommandPalette = 40,
    Shelf = 41,
    ConnectionDoctor = 42,
}

impl Capability {
    /// Recursos que já funcionam de ponta a ponta. Só estes são anunciados.
    pub fn implemented() -> Vec<Self> {
        vec![
            Self::Pairing, Self::ClipboardText, Self::Battery, Self::FileTransfer,
            Self::Notifications, Self::NotificationReply, Self::NotificationActions, Self::MediaControls,
            Self::FindDevice, Self::PhoneControls, Self::FileManager,
            Self::PhoneApps, Self::ClipboardImage, Self::Shelf,
        ]
    }

    pub fn all() -> Vec<Capability> {
        (0..=42).filter_map(|i| {
            match i {
                0 => Some(Capability::Pairing),
                1 => Some(Capability::ClipboardText),
                2 => Some(Capability::ClipboardImage),
                3 => Some(Capability::ClipboardHistory),
                4 => Some(Capability::FileTransfer),
                5 => Some(Capability::FileManager),
                6 => Some(Capability::SyncedFolders),
                7 => Some(Capability::Notifications),
                8 => Some(Capability::NotificationReply),
                9 => Some(Capability::NotificationActions),
                10 => Some(Capability::Calls),
                11 => Some(Capability::CallHistory),
                12 => Some(Capability::Messages),
                13 => Some(Capability::MessagesSend),
                14 => Some(Capability::MessagesMms),
                15 => Some(Capability::ScreenMirroring),
                16 => Some(Capability::ScreenRecording),
                17 => Some(Capability::PhoneApps),
                18 => Some(Capability::KeyboardInput),
                19 => Some(Capability::TouchInput),
                20 => Some(Capability::PhoneControls),
                21 => Some(Capability::Touchpad),
                22 => Some(Capability::AirMouse),
                23 => Some(Capability::Keyboard),
                24 => Some(Capability::VoiceTyping),
                25 => Some(Capability::PresentationRemote),
                26 => Some(Capability::Deck),
                27 => Some(Capability::PcFileBrowser),
                28 => Some(Capability::PcLock),
                29 => Some(Capability::PcSleep),
                30 => Some(Capability::PcWake),
                31 => Some(Capability::Webcam),
                32 => Some(Capability::PhotoScan),
                33 => Some(Capability::PhoneSpeaker),
                34 => Some(Capability::PhoneMic),
                35 => Some(Capability::PcAudioToPhone),
                36 => Some(Capability::MediaControls),
                37 => Some(Capability::Battery),
                38 => Some(Capability::FindDevice),
                39 => Some(Capability::Timeline),
                40 => Some(Capability::CommandPalette),
                41 => Some(Capability::Shelf),
                42 => Some(Capability::ConnectionDoctor),
                _ => None,
            }
        }).collect()
    }

    pub fn requires_elevated(&self) -> bool {
        matches!(
            self,
            Capability::PhoneApps
                | Capability::TouchInput
                | Capability::KeyboardInput
                | Capability::ClipboardHistory
                | Capability::ScreenRecording
                | Capability::PhoneMic
                | Capability::PcLock
                | Capability::PcSleep
        )
    }

    pub fn requires_adb(&self) -> bool {
        matches!(
            self,
            Capability::PhoneApps
                | Capability::TouchInput
                | Capability::KeyboardInput
                | Capability::ScreenRecording
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: Uuid,
    pub name: String,
    pub platform: Platform,
    pub os_version: String,
    pub app_version: String,
    pub capabilities: Vec<Capability>,
    pub public_key: Vec<u8>,
    pub added_at: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    pub is_trusted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Platform {
    Windows = 0,
    Linux = 1,
    MacOS = 2,
    Android = 3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingRequest {
    pub device_info: DeviceInfo,
    pub pairing_code: Option<String>,
    pub qr_data: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingResponse {
    pub accepted: bool,
    pub device_info: Option<DeviceInfo>,
    pub session_key: Option<Vec<u8>>,
    pub error: Option<String>,
}

/// Estado do aparelho. Governado por `Capability::Battery`. Tamanhos em bytes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceStatus {
    /// De 0 a 100.
    pub battery_level: u8,
    pub charging: bool,
    pub power_saver: bool,
    pub temperature_celsius: Option<f32>,
    pub storage_total: u64,
    pub storage_free: u64,
    pub memory_total: u64,
    pub memory_free: u64,
    /// `None` fora do Wi-Fi ou quando o sistema não informa.
    pub wifi_dbm: Option<i32>,
    /// `None` em versões antigas do syno.
    #[serde(default)]
    pub peripherals: Option<Peripherals>,
}

/// O que está ligado ao telefone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Peripherals {
    /// `false` quando falta a permissão do Android; os de cabo aparecem mesmo assim.
    pub bluetooth_granted: bool,
    pub items: Vec<Peripheral>,
}

/// `kind` e `connection` são textos para um valor novo não derrubar versões antigas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Peripheral {
    pub name: String,
    /// `headphones`, `watch`, `keyboard`…; `other` quando não se sabe.
    pub kind: String,
    /// `bluetooth`, `usb` ou `cable`.
    pub connection: String,
    /// De 0 a 100; `None` se o aparelho não informa.
    pub battery: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Message {
    // Pairing
    PairingRequest(PairingRequest),
    PairingResponse(PairingResponse),
    PairingComplete { device_id: Uuid },
    PairingRejected { reason: String },

    // Session
    Hello { version: u16, capabilities: Vec<Capability> },
    HelloAck { version: u16, capabilities: Vec<Capability>, session_id: Uuid },
    Ping,
    Pong,
    Goodbye { reason: String },

    // Clipboard
    ClipboardText { content: String, timestamp: DateTime<Utc> },
    /// PNG ou JPEG, até `MAX_IMAGE_SIZE`.
    ClipboardImage { #[serde(with = "serde_bytes")] data: Vec<u8>, mime: String, timestamp: DateTime<Utc> },
    // Prateleira: ver `syno-core/src/shelf.rs`.
    /// Tudo o que há nela. `answer` marca a resposta a outra lista.
    ShelfState { items: Vec<ShelfItem>, removed: Vec<(Uuid, DateTime<Utc>)>, answer: bool },
    /// O arquivo chega em uma stream com o mesmo `id`.
    ShelfFileRequest { id: Uuid, item: Uuid },
    ShelfFileMissing { id: Uuid },

    ClipboardHistoryRequest { limit: usize },
    ClipboardHistoryResponse { items: Vec<ClipboardItem> },

    // Files
    // O conteúdo dos arquivos vai em streams próprias: ver `syno-core/src/files.rs`.
    // Caminhos são relativos à raiz que o telefone mostra; a raiz é "".
    FileListRequest { id: Uuid, path: String },
    FileListResponse { id: Uuid, result: Result<FileListing, FileAccessError> },
    /// O arquivo chega em uma stream com o mesmo `id`.
    FileDownloadRequest {
        id: Uuid,
        path: String,
        /// Faz parte de uma sincronização: não aparece na lista de transferências.
        #[serde(default)]
        quiet: bool,
    },
    FileDownloadFailed { id: Uuid, error: FileAccessError },
    /// Só para quem avisou em `FileListing::can_create`: versões antigas não conhecem.
    FolderCreateRequest { id: Uuid, path: String, name: String },
    FolderCreateResponse { id: Uuid, result: Result<(), FileAccessError> },
    /// Só para quem avisou em `FileListing::thumbnails`: versões antigas não conhecem.
    FileThumbnailRequest { id: Uuid, path: String },
    /// JPEG pequeno; vazio se o arquivo não tiver miniatura.
    FileThumbnailResponse { id: Uuid, #[serde(with = "serde_bytes")] data: Option<Vec<u8>> },
    FileDeleteRequest { paths: Vec<String> },
    FileMkdirRequest { path: String },
    FileMoveRequest { from: Vec<String>, to: String },

    // Notifications
    /// Pede um `NotificationList`.
    NotificationsRequest,
    /// Tudo o que está no telefone agora; substitui o que o PC tinha.
    /// `granted` é `false` quando falta a permissão do Android.
    NotificationList { granted: bool, items: Vec<Notification> },
    /// Nova ou atualizada.
    NotificationPosted(Notification),
    /// Do telefone: sumiu de lá. Do PC: pedido para dispensar.
    NotificationRemoved { id: String },
    NotificationAction { id: String, action_id: String, reply: Option<String> },

    // Calls
    CallIncoming { call_id: Uuid, number: String, name: Option<String>, photo: Option<Vec<u8>> },
    CallStateChanged { call_id: Uuid, state: CallState },
    CallDial { number: String },
    CallHangup { call_id: Uuid },

    // Messages
    MessageListRequest { limit: usize, offset: usize },
    MessageListResponse { conversations: Vec<Conversation> },
    MessageSend { conversation_id: String, content: String, attachments: Vec<MessageAttachment> },
    MessageReceived(Box<Message>),

    // Screen
    ScreenMirrorStart { quality: MirrorQuality },
    ScreenMirrorStop,
    ScreenFrame { data: Vec<u8>, width: u32, height: u32, timestamp: u64 },
    ScreenTouch { x: f32, y: f32, action: TouchAction },
    ScreenKey { key: String, action: KeyAction },

    // Phone Apps
    AppListRequest,
    AppListResponse { apps: Vec<AppInfo> },
    AppLaunch { package_name: String },
    AppWindowCreate { window_id: Uuid, package_name: String },
    AppWindowDestroy { window_id: Uuid },
    AppWindowFrame { window_id: Uuid, data: Vec<u8> },
    AppWindowTouch { window_id: Uuid, x: f32, y: f32, action: TouchAction },
    AppWindowKey { window_id: Uuid, key: String, action: KeyAction },

    // PC Remote
    TouchpadMove { dx: f32, dy: f32 },
    TouchpadClick { button: MouseButton, action: ClickAction },
    TouchpadScroll { dx: f32, dy: f32 },
    AirMouseMove { x: f32, y: f32 },
    AirMouseClick { action: ClickAction },
    KeyboardInput { text: String },
    KeyboardKey { key: String, action: KeyAction, modifiers: Vec<String> },
    VoiceTypingStart { language: String },
    VoiceTypingStop,
    VoiceTypingResult { text: String },
    PresentationRemote { action: PresentationAction },
    DeckButtonPress { button_id: String },
    PcLock,
    PcSleep,
    PcWake { mac: String },
    PcFileListRequest { path: String },
    PcFileListResponse { entries: Vec<FileEntry> },
    PcFileDownloadRequest { path: String },

    // Camera
    WebcamStart { width: u32, height: u32, fps: u32 },
    WebcamStop,
    WebcamFrame { data: Vec<u8>, timestamp: u64 },
    PhotoCapture,
    DocumentScan,

    // Audio
    AudioStreamStart { format: AudioFormat },
    AudioStreamStop,
    AudioChunk { data: Vec<u8>, timestamp: u64 },
    PhoneSpeakerStart,
    PhoneSpeakerStop,
    PhoneMicStart { format: AudioFormat },
    PhoneMicStop,

    // Media
    /// Pede um `MediaState` completo.
    MediaRequest,
    /// `granted` é `false` quando falta a permissão do Android; `media` é `None` quando nada toca.
    MediaState { granted: bool, media: Option<Media> },
    MediaCommand(MediaCommand),

    // System
    /// Pede um `DeviceStatus` na hora, sem esperar a próxima mudança.
    DeviceStatusRequest,
    DeviceStatus(DeviceStatus),
    FindDeviceRing,
    FindDeviceStop,
    /// O telefone começou ou parou de tocar.
    FindDeviceState { ringing: bool },
    /// Pede um `PhoneControlsState`.
    PhoneControlsRequest,
    /// `silent` é `None` quando falta o acesso ao "não perturbe"; `torch`, quando não há lanterna livre.
    PhoneControlsState { silent: Option<bool>, torch: Option<bool> },
    PhoneControlSet(PhoneControl),

    // Timeline
    TimelineRequest { limit: usize, offset: usize },
    TimelineResponse { events: Vec<TimelineEvent> },

    // Settings
    FeatureToggle { capability: Capability, enabled: bool },
    FeatureToggleAck { capability: Capability, enabled: bool },
    SettingsRequest,
    SettingsResponse { settings: HashMap<String, serde_json::Value> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardItem {
    pub id: Uuid,
    pub content_type: ClipboardContentType,
    pub text: Option<String>,
    pub image_data: Option<Vec<u8>>,
    pub image_mime: Option<String>,
    pub timestamp: DateTime<Utc>,
    pub source_device: Uuid,
    #[serde(default)]
    pub is_password: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ClipboardContentType {
    Text = 0,
    Image = 1,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    /// Em bytes; 0 para pastas.
    pub size: u64,
    pub modified: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShelfItem {
    pub id: Uuid,
    pub added: DateTime<Utc>,
    /// Nome do dispositivo onde foi deixado.
    pub from: String,
    pub content: ShelfContent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShelfContent {
    Text { text: String },
    File { name: String, size: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileListing {
    pub entries: Vec<FileEntry>,
    /// A pasta tem mais do que veio.
    pub truncated: bool,
    /// Quem mandou sabe responder a `FileThumbnailRequest`.
    #[serde(default)]
    pub thumbnails: bool,
    /// Quem mandou sabe responder a `FolderCreateRequest`.
    #[serde(default)]
    pub can_create: bool,
}

/// O texto já serve para mostrar ao usuário do outro lado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileAccessError {
    /// Falta a permissão do sistema.
    NoAccess,
    NotFound,
    Denied,
    Failed,
    // Estes só saem em resposta a `FolderCreateRequest`: versões antigas não conhecem.
    Exists,
    BadName,
}

impl std::error::Error for FileAccessError {}

impl std::fmt::Display for FileAccessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoAccess => "falta dar ao syno o acesso aos arquivos, em ajustes no app do telefone",
            Self::NotFound => "não existe mais no telefone",
            Self::Denied => "o telefone não deixa abrir isso",
            Self::Failed => "o telefone não conseguiu ler",
            Self::Exists => "já existe algo com esse nome aqui",
            Self::BadName => "esse nome não serve para uma pasta",
        })
    }
}

/// O que está tocando (ou pausado) no telefone. Tempos em milissegundos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Media {
    /// Nome do app.
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Identifica a capa. A imagem só vem quando muda ou quando o PC pede tudo.
    pub artwork_id: Option<i64>,
    /// JPEG pequeno.
    pub artwork: Option<Vec<u8>>,
    pub playing: bool,
    /// No momento do envio.
    pub position: u64,
    /// `None` em transmissões ao vivo.
    pub duration: Option<u64>,
    pub speed: f32,
    /// De 0 a 100; `None` quando o volume não pode ser mudado.
    pub volume: Option<u8>,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_seek: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhoneControl {
    Silent(bool),
    Torch(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum MediaCommand {
    Play,
    Pause,
    Next,
    Previous,
    /// Em milissegundos.
    Seek(u64),
    /// De 0 a 100.
    Volume(u8),
}

/// Notificação do telefone, já pronta para mostrar no PC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub package: String,
    /// Nome do app.
    pub app: String,
    pub title: String,
    pub text: String,
    /// PNG pequeno: a foto de quem escreveu ou o ícone do app.
    pub icon: Option<Vec<u8>>,
    pub actions: Vec<NotificationAction>,
    pub timestamp: DateTime<Utc>,
    /// O telefone deixa dispensar.
    pub dismissible: bool,
    /// Acabou de chegar e merece um aviso; `false` nas silenciosas e nas que já estavam lá.
    pub alert: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationAction {
    pub id: String,
    pub title: String,
    /// Pede um texto, como em "Responder".
    pub reply: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum CallState {
    Incoming = 0,
    Ringing = 1,
    Active = 2,
    Held = 3,
    Ended = 4,
    Missed = 5,
    Declined = 6,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub name: String,
    pub participants: Vec<String>,
    pub last_message: Option<MessagePreview>,
    pub unread_count: u32,
    pub timestamp: DateTime<Utc>,
    pub avatar: Option<Vec<u8>>,
    pub is_group: bool,
    pub platform: MessagePlatform,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessagePreview {
    pub content: String,
    pub sender: String,
    pub timestamp: DateTime<Utc>,
    pub attachment_type: Option<AttachmentType>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum MessagePlatform {
    Sms = 0,
    Mms = 1,
    Rcs = 2,
    WhatsApp = 3,
    Telegram = 4,
    Signal = 5,
    Other = 255,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageAttachment {
    pub id: Uuid,
    pub mime: String,
    pub size: u64,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum AttachmentType {
    Image = 0,
    Video = 1,
    Audio = 2,
    Document = 3,
    Contact = 4,
    Location = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum MirrorQuality {
    Low = 0,
    Medium = 1,
    High = 2,
    Ultra = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum TouchAction {
    Down = 0,
    Move = 1,
    Up = 2,
    Cancel = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum KeyAction {
    Down = 0,
    Up = 1,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    pub package_name: String,
    pub name: String,
    /// PNG pequeno.
    pub icon: Option<Vec<u8>>,
    pub version: String,
    pub updated: DateTime<Utc>,
    /// Vazio se o telefone ainda não manda.
    #[serde(default)]
    pub installed: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum MouseButton {
    Left = 0,
    Right = 1,
    Middle = 2,
    Back = 3,
    Forward = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ClickAction {
    Down = 0,
    Up = 1,
    Click = 2,
    DoubleClick = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum PresentationAction {
    Next = 0,
    Previous = 1,
    First = 2,
    Last = 3,
    BlackScreen = 4,
    WhiteScreen = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum AudioFormat {
    Opus48kHz = 0,
    Opus48kHzStereo = 1,
    Pcm48kHz = 2,
    Pcm48kHzStereo = 3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub id: Uuid,
    pub event_type: TimelineEventType,
    pub device_id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub title: String,
    pub description: String,
    pub metadata: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum TimelineEventType {
    FileReceived = 0,
    FileSent = 1,
    ClipboardText = 2,
    ClipboardImage = 3,
    NotificationReceived = 4,
    CallReceived = 5,
    CallMade = 6,
    MessageReceived = 7,
    MessageSent = 8,
    ScreenMirrorSession = 9,
    AppSession = 10,
    Pairing = 11,
    SyncFolder = 12,
    PhotoBackup = 13,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_from_older_versions_is_accepted() {
        let old = serde_json::json!({
            "battery_level": 78, "charging": true, "power_saver": false, "temperature_celsius": 31.5,
            "storage_total": 1, "storage_free": 1, "memory_total": 1, "memory_free": 1, "wifi_dbm": null,
        });
        let status: DeviceStatus = serde_json::from_value(old).unwrap();
        assert_eq!(status.peripherals, None);
    }
}
