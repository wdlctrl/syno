use syno_protocol::*;
use thiserror::Error;
use uuid::Uuid;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;

pub mod identity;
pub mod trust;
pub mod session;
pub mod capability;
mod browse;
mod folders;
mod send_folder;
mod shelf;
pub mod storage;
mod timeline;
pub mod transport;
pub mod features;
pub mod files;
pub mod pairing;
mod wire;

pub use identity::*;
pub use trust::*;
pub use session::*;
pub use capability::*;
pub use storage::*;
pub use folders::SyncedFolder;
pub use send_folder::FolderSent;
pub use shelf::ShelfEntry;
pub use timeline::{Activity, TimelineEntry};
pub use transport::*;
pub use features::*;
pub use files::{FileError, Transfer, TransferState};
pub use pairing::{PairingError, PairingOffer};
pub use iroh::EndpointAddr;

#[derive(Debug, Error)]
pub enum SynoError {
    #[error("Identity error: {0}")]
    Identity(#[from] IdentityError),
    #[error("Trust error: {0}")]
    Trust(#[from] TrustError),
    #[error("Session error: {0}")]
    Session(#[from] SessionError),
    #[error("Storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("Transport error: {0}")]
    Transport(String),
    #[error("Capability error: {0}")]
    Capability(String),
    #[error("Feature error: {0}")]
    Feature(#[from] FeatureError),
    #[error("Protocol error: {0}")]
    Protocol(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("CBOR error: {0}")]
    Cbor(#[from] serde_cbor::Error),
    #[error("Crypto error: {0}")]
    Crypto(String),
    #[error(transparent)]
    Pairing(#[from] PairingError),
    #[error(transparent)]
    File(FileError),
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
    #[error("{0}")]
    Shelf(String),
    #[error("{0}")]
    Folder(String),
    #[error("Not paired")]
    NotPaired,
    #[error("Not connected")]
    NotConnected,
    #[error("Capability not supported: {0:?}")]
    CapabilityNotSupported(Capability),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
}

/// Quanto o outro lado tem para listar pastas e apps ou começar a mandar um arquivo.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);

pub const DEFAULT_RESUME_WINDOW: Duration = Duration::from_secs(5 * 60);

pub type Result<T> = std::result::Result<T, SynoError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynoConfig {
    pub device_name: String,
    pub platform: Platform,
    pub os_version: String,
    pub data_dir: String,
    /// Onde ficam os arquivos recebidos.
    pub downloads_dir: String,
    /// Quanto um envio interrompido espera a conexão voltar.
    pub resume_window: Duration,
    pub allowed_capabilities: Vec<Capability>,
    pub enable_mdns: bool,
    /// Tenta manter uma sessão com cada dispositivo pareado.
    pub auto_connect: bool,
}

impl Default for SynoConfig {
    fn default() -> Self {
        Self {
            device_name: hostname::get().unwrap_or_default().to_string_lossy().to_string(),
            platform: current_platform(),
            os_version: get_os_version(),
            data_dir: default_data_dir(),
            downloads_dir: default_downloads_dir(),
            resume_window: DEFAULT_RESUME_WINDOW,
            allowed_capabilities: Capability::implemented(),
            enable_mdns: true,
            auto_connect: true,
        }
    }
}

fn current_platform() -> Platform {
    #[cfg(target_os = "windows")]
    return Platform::Windows;
    #[cfg(target_os = "linux")]
    return Platform::Linux;
    #[cfg(target_os = "macos")]
    return Platform::MacOS;
    #[cfg(target_os = "android")]
    return Platform::Android;
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos", target_os = "android")))]
    return Platform::Linux;
}

fn get_os_version() -> String {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("VERSION_ID="))
                    .and_then(|l| l.split('=').nth(1))
                    .map(|s| s.trim_matches('"').to_string())
            })
            .unwrap_or_else(|| "unknown".to_string())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("sw_vers")
            .arg("-productVersion")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| "unknown".to_string())
    }
    #[cfg(target_os = "windows")]
    {
        "10.0".to_string()
    }
    // No Android, o app informa a versão em `SynoConfig::os_version`.
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        "unknown".to_string()
    }
}

fn default_data_dir() -> String {
    dirs::data_dir()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("syno")
        .to_string_lossy()
        .to_string()
}

fn default_downloads_dir() -> String {
    dirs::download_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("syno")
        .to_string_lossy()
        .to_string()
}

/// O que acontece no núcleo, para a interface reagir.
#[derive(Debug, Clone)]
pub enum CoreEvent {
    Paired { device: DeviceInfo },
    /// Códigos errados demais: é preciso gerar outro.
    PairingLocked,
    Connected { device_id: Uuid },
    Disconnected { device_id: Uuid },
    Message { device_id: Uuid, message: Box<Message> },
    /// O outro lado descartou a mensagem porque o recurso está desligado lá.
    Refused { device_id: Uuid, capability: Capability },
    /// Um arquivo começou, avançou ou terminou.
    Transfer(Transfer),
    /// Um item entrou, saiu ou terminou de chegar.
    ShelfChanged,
    /// Uma pasta sincronizada entrou, saiu, avançou ou terminou.
    FoldersChanged,
}

pub struct SynoCore {
    config: SynoConfig,
    identity: Arc<IdentityManager>,
    trust_store: Arc<TrustStore>,
    session_manager: Arc<SessionManager>,
    capability_matrix: Arc<CapabilityMatrix>,
    timeline: timeline::Timeline,
    feature_manager: Arc<FeatureManager>,
    transport: Arc<TransportManager>,
    files: Arc<files::FileTransfers>,
    shelf: Arc<shelf::Shelf>,
    folders: folders::Folders,
    events: broadcast::Sender<CoreEvent>,
}

impl SynoCore {
    pub async fn new(config: SynoConfig) -> Result<Arc<Self>> {
        let storage = Arc::new(Storage::new(&config.data_dir).await?);
        let identity = Arc::new(IdentityManager::new(storage.clone()).await?);
        let trust_store = Arc::new(TrustStore::new(storage.clone()).await?);
        let capability_matrix = Arc::new(CapabilityMatrix::new());
        let feature_manager = Arc::new(FeatureManager::new(storage.clone(), capability_matrix.clone(), trust_store.clone()).await?);
        let timeline = timeline::Timeline::new(storage.clone()).await?;
        let folders = folders::Folders::new(storage.clone());
        let shelf = Arc::new(shelf::Shelf::new(storage, std::path::Path::new(&config.data_dir).join("prateleira")).await?);
        let (events, _) = broadcast::channel(256);
        let session_manager = Arc::new(SessionManager::new(events.clone()));

        capability_matrix.set_local_capabilities(config.allowed_capabilities.clone()).await;
        for device in trust_store.get_all_devices().await? {
            capability_matrix.set_remote_capabilities(device.id, device.capabilities).await;
            feature_manager.sync_features(device.id).await?;
        }

        let files = Arc::new(files::FileTransfers::new(config.downloads_dir.clone().into(), config.resume_window, events.clone()));
        let transport = Arc::new(TransportManager::new(
            config.clone(),
            identity.clone(),
            trust_store.clone(),
            session_manager.clone(),
            capability_matrix.clone(),
            feature_manager.clone(),
            files.clone(),
            shelf.clone(),
            events.clone(),
        ));

        let core = Arc::new(Self {
            config,
            identity,
            trust_store,
            session_manager,
            capability_matrix,
            timeline,
            feature_manager,
            transport,
            files,
            shelf,
            folders,
            events,
        });

        Ok(core)
    }

    pub async fn start(&self) -> Result<()> {
        self.transport.start().await?;
        Ok(())
    }

    pub async fn stop(&self) -> Result<()> {
        self.transport.stop().await?;
        Ok(())
    }

    pub fn identity(&self) -> &IdentityManager {
        &self.identity
    }

    pub fn trust_store(&self) -> &TrustStore {
        &self.trust_store
    }

    pub fn session_manager(&self) -> &SessionManager {
        &self.session_manager
    }

    pub fn capability_matrix(&self) -> &CapabilityMatrix {
        &self.capability_matrix
    }

    pub fn feature_manager(&self) -> &FeatureManager {
        &self.feature_manager
    }

    pub fn transport(&self) -> &Arc<TransportManager> {
        &self.transport
    }

    pub fn config(&self) -> &SynoConfig {
        &self.config
    }

    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.events.subscribe()
    }

    /// Passa a aguardar pareamento e devolve o código e o conteúdo do QR.
    pub async fn start_pairing(&self) -> Result<PairingOffer> {
        self.transport.start_pairing().await
    }

    pub async fn cancel_pairing(&self) {
        self.transport.cancel_pairing().await
    }

    pub async fn pair_by_qr(&self, qr_data: Vec<u8>) -> Result<DeviceInfo> {
        let text = String::from_utf8(qr_data).map_err(|_| PairingError::InvalidFormat)?;
        self.transport.pair_by_ticket(&text).await
    }

    pub async fn pair_by_code(&self, code: String) -> Result<DeviceInfo> {
        self.transport.pair_by_code(&code).await
    }

    pub async fn connect_device(&self, device_id: Uuid) -> Result<()> {
        self.transport.connect_device(device_id).await
    }

    pub async fn connected_devices(&self) -> Vec<Uuid> {
        self.session_manager.connected_devices().await
    }

    pub async fn get_paired_devices(&self) -> Result<Vec<DeviceInfo>> {
        self.trust_store.get_all_devices().await.map_err(SynoError::from)
    }

    pub async fn remove_device(&self, device_id: Uuid) -> Result<()> {
        self.trust_store.remove_device(device_id).await.map_err(SynoError::from)?;
        self.feature_manager.clear_device(device_id).await?;
        self.files.cancel_device(device_id);
        self.folders.forget_device(device_id).await?;
        self.timeline.lock().await.forget(device_id).await?;
        self.session_manager.close_session(device_id, CLOSE_NOT_PAIRED, "not paired").await;
        Ok(())
    }

    pub async fn toggle_feature(&self, device_id: Uuid, capability: Capability, enabled: bool) -> Result<()> {
        self.feature_manager.set_feature(device_id, capability, enabled).await?;
        // Um botão só para ver e usar as notificações; depois, cada parte pode ser desligada.
        if capability == Capability::Notifications {
            for part in [Capability::NotificationReply, Capability::NotificationActions] {
                if self.capability_matrix.is_mutual(device_id, part).await {
                    self.feature_manager.set_feature(device_id, part, enabled).await?;
                }
            }
        }
        if capability == Capability::Shelf && enabled {
            self.transport.share_shelf(device_id).await;
        }
        Ok(())
    }

    pub async fn send_message(&self, device_id: Uuid, message: Message) -> Result<()> {
        let capability = transport::required_capability(&message)
            .ok_or_else(|| SynoError::Protocol("recurso ainda não implementado".into()))?;
        if !self.transport.is_active(device_id, capability).await {
            return Err(SynoError::PermissionDenied(format!("{capability:?} está desligado para este dispositivo")));
        }
        let session = self.session_manager.get_session(device_id).await
            .ok_or(SynoError::NotConnected)?;
        session.send(message).await
    }

    /// Envia a quem estiver conectado e com o recurso ligado; pula os demais.
    pub async fn broadcast(&self, message: Message) {
        for device_id in self.connected_devices().await {
            if let Err(e) = self.send_message(device_id, message.clone()).await {
                tracing::debug!("não enviado para {device_id}: {e}");
            }
        }
    }

    /// Conecta se preciso, envia e só retorna quando o outro lado recebeu.
    pub async fn deliver(&self, device_id: Uuid, message: Message, timeout: Duration) -> Result<()> {
        self.connect_device(device_id).await?;
        let mut events = self.subscribe();
        self.send_message(device_id, message).await?;
        self.confirm_delivery(device_id, timeout).await?;
        while let Ok(event) = events.try_recv() {
            if matches!(event, CoreEvent::Refused { device_id: from, .. } if from == device_id) {
                return Err(SynoError::PermissionDenied("o recurso está desligado no outro dispositivo".into()));
            }
        }
        Ok(())
    }

    /// Conecta se preciso e só retorna quando o outro lado gravou o arquivo,
    /// retomando de onde parou se a conexão cair no meio.
    /// O andamento sai em `CoreEvent::Transfer`.
    pub async fn send_file(&self, device_id: Uuid, name: &str, file: std::fs::File) -> Result<()> {
        let outgoing = files::Outgoing { id: Uuid::new_v4(), name: name.into(), requested: false, folder: None, quiet: false, meter: None };
        self.transport.send_file(device_id, Capability::FileTransfer, outgoing, file).await
    }

    /// Como `send_file`, mas grava em uma pasta que o outro lado mostra.
    pub async fn send_file_to(&self, device_id: Uuid, folder: &str, name: &str, file: std::fs::File) -> Result<()> {
        let outgoing = files::Outgoing { id: Uuid::new_v4(), name: name.into(), requested: false, folder: Some(folder.into()), quiet: false, meter: None };
        self.transport.send_file(device_id, Capability::FileManager, outgoing, file).await
    }

    /// Pasta que os dispositivos com `FileManager` ligado podem ver; `None` se falta permissão.
    pub fn set_shared_root(&self, root: Option<std::path::PathBuf>) {
        self.files.set_shared_root(root);
    }

    /// Conteúdo de uma pasta do outro dispositivo. A raiz é "".
    pub async fn list_files(&self, device_id: Uuid, path: &str) -> Result<FileListing> {
        self.connect_device(device_id).await?;
        let mut events = self.subscribe();
        let id = Uuid::new_v4();
        self.send_message(device_id, Message::FileListRequest { id, path: path.into() }).await?;
        let answer = async {
            loop {
                match next_answer(&mut events, device_id, Capability::FileManager).await? {
                    Message::FileListResponse { id: answered, result } if answered == id => return Ok(result?),
                    _ => {}
                }
            }
        };
        tokio::time::timeout(ANSWER_TIMEOUT, answer).await.unwrap_or(Err(SynoError::NotConnected))
    }

    /// Cria uma pasta no outro dispositivo, se ele avisou em `FileListing::can_create` que sabe.
    pub async fn create_folder(&self, device_id: Uuid, path: &str, name: &str) -> Result<()> {
        self.connect_device(device_id).await?;
        let mut events = self.subscribe();
        let id = Uuid::new_v4();
        self.send_message(device_id, Message::FolderCreateRequest { id, path: path.into(), name: name.into() }).await?;
        let answer = async {
            loop {
                match next_answer(&mut events, device_id, Capability::FileManager).await? {
                    Message::FolderCreateResponse { id: answered, result } if answered == id => return Ok(result?),
                    _ => {}
                }
            }
        };
        tokio::time::timeout(ANSWER_TIMEOUT, answer).await.unwrap_or(Err(SynoError::NotConnected))
    }

    /// Miniatura de uma foto ou vídeo do outro dispositivo, se ela existir.
    pub async fn thumbnail(&self, device_id: Uuid, path: &str) -> Result<Option<Vec<u8>>> {
        let mut events = self.subscribe();
        let id = Uuid::new_v4();
        self.send_message(device_id, Message::FileThumbnailRequest { id, path: path.into() }).await?;
        let answer = async {
            loop {
                match next_answer(&mut events, device_id, Capability::FileManager).await? {
                    Message::FileThumbnailResponse { id: answered, data } if answered == id => return Ok(data),
                    _ => {}
                }
            }
        };
        tokio::time::timeout(ANSWER_TIMEOUT, answer).await.unwrap_or(Err(SynoError::NotConnected))
    }

    /// Caminho real de um arquivo que o outro lado pediu; nulo se ele não puder ver.
    pub fn shared_file(&self, path: &str) -> Option<std::path::PathBuf> {
        browse::file(self.files.shared_root().as_deref(), path).ok()
    }

    pub async fn shelf(&self) -> Vec<ShelfEntry> {
        self.shelf.entries().await
    }

    /// Deixa um texto na prateleira de todos os dispositivos com ela ligada.
    pub async fn shelve_text(&self, text: String) -> Result<()> {
        self.shelf.add_text(self.config.device_name.clone(), text).await?;
        self.shelf_edited().await;
        Ok(())
    }

    pub async fn shelve_file(&self, name: &str, file: std::fs::File) -> Result<()> {
        self.shelf.add_file(self.config.device_name.clone(), name, file).await?;
        self.shelf_edited().await;
        Ok(())
    }

    /// Copia um arquivo da prateleira para a pasta dos recebidos.
    pub async fn save_from_shelf(&self, id: Uuid) -> Result<std::path::PathBuf> {
        let missing = || SynoError::Shelf("o arquivo ainda não chegou neste dispositivo".into());
        let entry = self.shelf().await.into_iter().find(|e| e.item.id == id).ok_or_else(missing)?;
        let (Some(source), ShelfContent::File { name, .. }) = (entry.path, entry.item.content) else { return Err(missing()) };
        let dir = std::path::PathBuf::from(&self.config.downloads_dir);
        let saved = tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(&dir)?;
            let target = files::reserve(&dir, &name)?;
            std::fs::copy(source, &target).inspect_err(|_| { let _ = std::fs::remove_file(&target); })?;
            Ok::<_, std::io::Error>(target)
        });
        Ok(saved.await.map_err(|e| SynoError::Io(std::io::Error::other(e)))??)
    }

    pub async fn unshelve(&self, id: Uuid) -> Result<()> {
        self.shelf.remove(id).await?;
        self.shelf_edited().await;
        Ok(())
    }

    async fn shelf_edited(&self) {
        self.transport.shelf_changed();
        self.transport.share_shelf_except(None).await;
    }

    /// Apps instalados no outro dispositivo.
    pub async fn list_apps(&self, device_id: Uuid) -> Result<Vec<AppInfo>> {
        self.connect_device(device_id).await?;
        let mut events = self.subscribe();
        self.send_message(device_id, Message::AppListRequest).await?;
        let answer = async {
            loop {
                if let Message::AppListResponse { apps } = next_answer(&mut events, device_id, Capability::PhoneApps).await? {
                    return Ok(apps);
                }
            }
        };
        tokio::time::timeout(ANSWER_TIMEOUT, answer).await.unwrap_or(Err(SynoError::NotConnected))
    }

    /// Pede um arquivo e só retorna quando ele estiver na pasta dos recebidos.
    pub async fn download_file(&self, device_id: Uuid, path: &str) -> Result<std::path::PathBuf> {
        let id = Uuid::new_v4();
        self.fetch_file(device_id, id, path.into(), false, self.files.expect(device_id, id)).await
    }

    async fn fetch_file(&self, device_id: Uuid, id: Uuid, path: String, quiet: bool, mut expected: files::Expected<'_>) -> Result<std::path::PathBuf> {
        self.connect_device(device_id).await?;
        let mut events = self.subscribe();
        self.send_message(device_id, Message::FileDownloadRequest { id, path, quiet }).await?;
        let start = async {
            loop {
                tokio::select! {
                    fetch = expected.progress.recv() => return Ok(fetch),
                    answer = next_answer(&mut events, device_id, Capability::FileManager) => match answer? {
                        Message::FileDownloadFailed { id: failed, error } if failed == id => return Err(error.into()),
                        _ => {}
                    },
                }
            }
        };
        let mut fetch = tokio::time::timeout(ANSWER_TIMEOUT, start).await.unwrap_or(Err(SynoError::NotConnected))?;
        loop {
            match fetch {
                Some(files::Fetch::Started) => fetch = expected.progress.recv().await,
                Some(files::Fetch::Ended(result)) => return Ok(result?),
                None => return Err(FileError::Disconnected.into()),
            }
        }
    }

    pub fn cancel_transfer(&self, id: Uuid) {
        self.files.cancel(id);
    }

    /// Do mais novo para o mais antigo.
    pub async fn timeline(&self) -> Vec<TimelineEntry> {
        self.timeline.lock().await.list()
    }

    /// Ignora dispositivos já removidos: o "desconectado" deles chega depois.
    pub async fn record(&self, device_id: Uuid, activity: Activity) -> Result<()> {
        let timeline = self.timeline.lock().await;
        if self.trust_store.get_all_devices().await?.iter().any(|d| d.id == device_id) {
            timeline.record(device_id, activity, chrono::Utc::now()).await?;
        }
        Ok(())
    }

    pub async fn clear_timeline(&self) -> Result<()> {
        Ok(self.timeline.lock().await.clear().await?)
    }

    /// Avisa que o Wi-Fi mudou; no Android o sistema não deixa detectar sozinho.
    pub async fn network_changed(&self) {
        self.transport.network_changed().await
    }

    /// Espera o outro lado processar o que já foi enviado.
    pub async fn confirm_delivery(&self, device_id: Uuid, timeout: Duration) -> Result<()> {
        let session = self.session_manager.get_session(device_id).await
            .ok_or(SynoError::NotConnected)?;
        session.confirm(timeout).await
    }
}

/// Próxima mensagem do dispositivo; falha se ele recusar este recurso.
async fn next_answer(events: &mut broadcast::Receiver<CoreEvent>, device_id: Uuid, wanted: Capability) -> Result<Message> {
    loop {
        match events.recv().await {
            Ok(CoreEvent::Message { device_id: from, message }) if from == device_id => return Ok(*message),
            Ok(CoreEvent::Refused { device_id: from, capability }) if from == device_id && capability == wanted => {
                return Err(SynoError::PermissionDenied("isso está desligado no outro dispositivo; ligue em recursos, no app dele".into()));
            }
            Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
            Err(broadcast::error::RecvError::Closed) => return Err(SynoError::NotConnected),
        }
    }
}
