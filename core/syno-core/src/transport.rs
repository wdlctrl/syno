//! Rede: um endpoint QUIC (iroh) restrito à rede local.
//!
//! Sem relay, sem DNS público e sem abrir portas no roteador. Os dispositivos
//! se encontram por mDNS, ou pelos endereços contidos no QR code.

use crate::browse;
use crate::shelf::Shelf;
use crate::files::{FileTransfers, Outgoing, Permissions};
use crate::pairing::*;
use crate::session::*;
use crate::wire::{read_frame, write_frame};
use crate::{
    device_id_from_key, CapabilityMatrix, CoreEvent, FeatureManager, IdentityManager, Result,
    SynoConfig, SynoError, TrustStore,
};
use iroh::address_lookup::{memory::MemoryLookup, AddrFilter};
use iroh::endpoint::{
    presets, Connection, ConnectionError, IncomingAddr, PortmapperConfig, QuicTransportConfig,
    RecvStream, RelayMode,
};
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey, TransportAddr};
use iroh_mdns_address_lookup::{DiscoveryEvent, MdnsAddressLookup};
use n0_future::StreamExt;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use syno_protocol::{Capability, DeviceInfo, FileAccessError, Message, MAX_MESSAGE_SIZE, PROTOCOL_VERSION};
use tokio::sync::{broadcast, Mutex, RwLock};
use tokio::task::JoinSet;
use tokio::time::{timeout, timeout_at, Instant};
use uuid::Uuid;

const SESSION_ALPN: &[u8] = b"syno/session/1";
const PAIRING_ALPN: &[u8] = b"syno/pair/1";
const MDNS_SERVICE: &str = "syno";
const MAX_PAIRING_FRAME: usize = 64 * 1024;

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(15);
/// Depois de um código errado, ainda dá tempo a outro dispositivo da rede.
const AFTER_WRONG_CODE: Duration = Duration::from_secs(3);
const RECONNECT_INTERVAL: Duration = Duration::from_secs(5);
const KEEP_ALIVE: Duration = Duration::from_secs(4);
const IDLE_TIMEOUT: Duration = Duration::from_secs(15);

struct Net {
    endpoint: Endpoint,
    mdns: Option<MdnsAddressLookup>,
    known: MemoryLookup,
    reconnect: Option<tokio::task::JoinHandle<()>>,
}

pub struct TransportManager {
    config: SynoConfig,
    identity: Arc<IdentityManager>,
    trust_store: Arc<TrustStore>,
    pub(crate) sessions: Arc<SessionManager>,
    pub(crate) capabilities: Arc<CapabilityMatrix>,
    features: Arc<FeatureManager>,
    pub(crate) files: Arc<FileTransfers>,
    pub(crate) shelf: Arc<Shelf>,
    pub(crate) events: broadcast::Sender<CoreEvent>,
    net: RwLock<Option<Net>>,
    pairing: Mutex<Option<PairingWindow>>,
    /// Evita discar duas vezes ao mesmo tempo para o mesmo dispositivo.
    dialing: Mutex<HashMap<Uuid, Arc<Mutex<()>>>>,
}

impl TransportManager {
    pub(crate) fn new(
        config: SynoConfig,
        identity: Arc<IdentityManager>,
        trust_store: Arc<TrustStore>,
        sessions: Arc<SessionManager>,
        capabilities: Arc<CapabilityMatrix>,
        features: Arc<FeatureManager>,
        files: Arc<FileTransfers>,
        shelf: Arc<Shelf>,
        events: broadcast::Sender<CoreEvent>,
    ) -> Self {
        Self {
            config,
            identity,
            trust_store,
            sessions,
            capabilities,
            features,
            files,
            shelf,
            events,
            net: RwLock::new(None),
            pairing: Mutex::new(None),
            dialing: Mutex::new(HashMap::new()),
        }
    }

    pub async fn start(self: &Arc<Self>) -> Result<()> {
        let mut net = self.net.write().await;
        if net.is_some() {
            return Ok(());
        }
        let secret = SecretKey::from_bytes(&self.identity.get_identity().await?.signing_key()?.to_bytes());
        let known = MemoryLookup::new();
        let idle = IDLE_TIMEOUT.try_into().map_err(|_| SynoError::Transport("idle timeout".into()))?;

        // `Minimal` só escolhe a criptografia: nenhum servidor da n0 é usado.
        let endpoint = Endpoint::builder(presets::Minimal)
            .secret_key(secret)
            .alpns(vec![SESSION_ALPN.to_vec(), PAIRING_ALPN.to_vec()])
            .relay_mode(RelayMode::Disabled)
            .portmapper_config(PortmapperConfig::Disabled)
            .addr_filter(lan_only())
            .address_lookup(known.clone())
            .transport_config(
                QuicTransportConfig::builder()
                    .keep_alive_interval(KEEP_ALIVE)
                    .max_idle_timeout(Some(idle))
                    .build(),
            )
            .bind()
            .await
            .map_err(transport)?;

        let mdns = if self.config.enable_mdns {
            let mdns = MdnsAddressLookup::builder()
                .service_name(MDNS_SERVICE)
                .addr_filter(lan_only())
                .build(endpoint.id())
                .map_err(transport)?;
            endpoint.address_lookup().map_err(transport)?.add(mdns.clone());
            Some(mdns)
        } else {
            None
        };

        let this = self.clone();
        let accepting = endpoint.clone();
        tokio::spawn(async move {
            while let Some(incoming) = accepting.accept().await {
                if !matches!(incoming.remote_addr(), IncomingAddr::Ip(a) if is_on_our_network(a.ip(), &accepting.addr())) {
                    tracing::debug!("recusada conexão de fora da rede local: {:?}", incoming.remote_addr());
                    incoming.refuse();
                    continue;
                }
                let this = this.clone();
                tokio::spawn(async move {
                    match timeout(HANDSHAKE_TIMEOUT, incoming).await {
                        Ok(Ok(connection)) => this.handle_incoming(connection).await,
                        Ok(Err(e)) => tracing::debug!("conexão recebida falhou: {e}"),
                        Err(_) => tracing::debug!("conexão recebida expirou"),
                    }
                });
            }
        });

        let reconnect = self.config.auto_connect.then(|| {
            let this = self.clone();
            tokio::spawn(async move { this.reconnect_loop().await })
        });

        *net = Some(Net { endpoint, mdns, known, reconnect });
        Ok(())
    }

    pub async fn stop(&self) -> Result<()> {
        if let Some(net) = self.net.write().await.take() {
            if let Some(task) = net.reconnect {
                task.abort();
            }
            net.endpoint.close().await;
        }
        Ok(())
    }

    pub async fn network_changed(&self) {
        if let Ok(endpoint) = self.endpoint().await {
            endpoint.network_change().await;
        }
    }

    async fn endpoint(&self) -> Result<Endpoint> {
        self.net.read().await.as_ref().map(|n| n.endpoint.clone()).ok_or(SynoError::NotConnected)
    }

    /// Endereço deste dispositivo na rede local.
    pub async fn local_addr(&self) -> Result<EndpointAddr> {
        let endpoint = self.endpoint().await?;
        // Os endereços são descobertos logo após o bind.
        for _ in 0..40 {
            let addrs: Vec<_> = lan_addrs(&endpoint.addr());
            if !addrs.is_empty() {
                return Ok(addrs.into_iter().fold(EndpointAddr::new(endpoint.id()), |a, ip| a.with_ip_addr(ip)));
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        Err(SynoError::Transport("nenhum endereço de rede local disponível".into()))
    }

    async fn our_info(&self) -> Result<DeviceInfo> {
        let identity = self.identity.get_identity().await?;
        Ok(DeviceInfo {
            id: identity.id,
            name: self.config.device_name.clone(),
            platform: self.config.platform,
            os_version: self.config.os_version.clone(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            capabilities: self.config.allowed_capabilities.clone(),
            public_key: identity.public_key(),
            added_at: chrono::Utc::now(),
            last_seen: chrono::Utc::now(),
            is_trusted: false,
        })
    }

    // ---- Pareamento ----

    /// Abre a janela de pareamento e devolve o que mostrar na tela.
    pub async fn start_pairing(&self) -> Result<PairingOffer> {
        let addr = self.local_addr().await?;
        let window = PairingWindow::new();
        let offer = window.offer(addr.id, lan_addrs(&addr));
        *self.pairing.lock().await = Some(window);
        Ok(offer)
    }

    pub async fn cancel_pairing(&self) {
        *self.pairing.lock().await = None;
    }

    pub async fn pair_by_ticket(self: &Arc<Self>, text: &str) -> Result<DeviceInfo> {
        let ticket = Ticket::decode(text)?;
        self.pair_and_connect(ticket.addr()?, SecretKind::Ticket, &ticket.secret).await
    }

    /// Pareia por código com um dispositivo cujo endereço já é conhecido.
    pub async fn pair_by_code_at(self: &Arc<Self>, addr: EndpointAddr, code: &str) -> Result<DeviceInfo> {
        let code = normalize_code(code)?;
        self.pair_and_connect(addr, SecretKind::Code, code.as_bytes()).await
    }

    /// Procura na rede local quem está aguardando este código.
    pub async fn pair_by_code(self: &Arc<Self>, code: &str) -> Result<DeviceInfo> {
        let code = normalize_code(code)?;
        let mdns = self.net.read().await.as_ref().and_then(|n| n.mdns.clone())
            .ok_or(SynoError::Pairing(PairingError::NoDeviceFound))?;
        let mut found = mdns.subscribe().await;
        let mut deadline = Instant::now() + DISCOVERY_TIMEOUT;
        let mut tried = HashSet::new();
        let mut attempts = JoinSet::new();
        let mut failure = PairingError::NoDeviceFound;

        loop {
            tokio::select! {
                event = timeout_at(deadline, found.next()) => match event {
                    Ok(Some(DiscoveryEvent::Discovered { endpoint_info, .. })) => {
                        let addr = endpoint_info.to_endpoint_addr();
                        if tried.insert(addr.id) {
                            let (this, code) = (self.clone(), code.clone());
                            attempts.spawn(async move { this.pair_by_code_at(addr, &code).await });
                        }
                    }
                    Ok(Some(_)) => {}
                    Ok(None) | Err(_) => return Err(failure.into()),
                },
                Some(Ok(result)) = attempts.join_next() => match result {
                    Ok(device) => return Ok(device),
                    Err(SynoError::Pairing(PairingError::WrongSecret)) => {
                        failure = PairingError::WrongSecret;
                        deadline = deadline.min(Instant::now() + AFTER_WRONG_CODE);
                    }
                    Err(e) => tracing::debug!("candidato descartado: {e}"),
                },
            }
        }
    }

    async fn pair_and_connect(self: &Arc<Self>, addr: EndpointAddr, kind: SecretKind, secret: &[u8]) -> Result<DeviceInfo> {
        self.remember_addr(addr.clone()).await?;
        let device = timeout(CONNECT_TIMEOUT, self.pair_as_initiator(addr, kind, secret)).await
            .map_err(|_| SynoError::Pairing(PairingError::Timeout))??;
        // O pareamento já valeu; se a sessão falhar, dá para reconectar depois.
        if let Err(e) = self.connect_device(device.id).await {
            tracing::warn!("pareado, mas a sessão não abriu: {e}");
        }
        Ok(device)
    }

    async fn pair_as_initiator(&self, addr: EndpointAddr, kind: SecretKind, secret: &[u8]) -> Result<DeviceInfo> {
        let endpoint = self.endpoint().await?;
        let connection = endpoint.connect(addr, PAIRING_ALPN).await.map_err(transport)?;
        let peer = connection.remote_id();
        let (mut send, mut recv) = connection.open_bi().await.map_err(transport)?;

        let (exchange, spake) = Exchange::start(Role::Initiator, secret, endpoint.id(), peer);
        write_frame(&mut send, &PairHello { kind, spake }, MAX_PAIRING_FRAME).await?;
        let reply: std::result::Result<Vec<u8>, PairingError> = read_frame(&mut recv, MAX_PAIRING_FRAME).await?;
        let key = exchange.finish(&reply?)?;

        let confirm = PairConfirm { mac: key.tag(Role::Initiator), device_info: self.our_info().await? };
        write_frame(&mut send, &confirm, MAX_PAIRING_FRAME).await?;
        let reply: std::result::Result<PairConfirm, PairingError> = read_frame(&mut recv, MAX_PAIRING_FRAME).await?;
        let confirm = reply?;
        if !key.verify(Role::Listener, &confirm.mac) {
            return Err(PairingError::WrongSecret.into());
        }
        let device = self.trust_peer(peer, confirm.device_info).await?;
        connection.close(CLOSE_NORMAL.into(), b"paired");
        Ok(device)
    }

    async fn pair_as_listener(&self, connection: &Connection) -> Result<()> {
        let peer = connection.remote_id();
        let us = self.endpoint().await?.id();
        let (mut send, mut recv) = connection.accept_bi().await.map_err(transport)?;
        let hello: PairHello = read_frame(&mut recv, MAX_PAIRING_FRAME).await?;

        let open = self.pairing.lock().await.as_ref()
            .filter(|w| w.is_open())
            .map(|w| (w.id, w.secret(hello.kind)));
        let Some((window_id, secret)) = open else {
            return self.reject_pairing(&mut send, connection, PairingError::NotPairing).await;
        };
        let (exchange, spake) = Exchange::start(Role::Listener, &secret, peer, us);
        let key = exchange.finish(&hello.spake)?;
        write_frame(&mut send, &Ok::<_, PairingError>(spake), MAX_PAIRING_FRAME).await?;
        let confirm: PairConfirm = read_frame(&mut recv, MAX_PAIRING_FRAME).await?;

        // Verificar e gastar a janela sob o mesmo lock: tentativas em paralelo
        // não escapam do limite, e o código serve para um dispositivo só.
        let verdict = {
            let mut pairing = self.pairing.lock().await;
            match pairing.as_mut().filter(|w| w.id == window_id && w.is_open()) {
                None => Err(PairingError::NotPairing),
                Some(_) if key.verify(Role::Initiator, &confirm.mac) => {
                    *pairing = None;
                    Ok(())
                }
                Some(window) => {
                    window.record_failure();
                    if !window.is_open() {
                        *pairing = None;
                        let _ = self.events.send(CoreEvent::PairingLocked);
                    }
                    Err(PairingError::WrongSecret)
                }
            }
        };
        if let Err(e) = verdict {
            return self.reject_pairing(&mut send, connection, e).await;
        }

        let device = self.trust_peer(peer, confirm.device_info).await?;
        let reply = PairConfirm { mac: key.tag(Role::Listener), device_info: self.our_info().await? };
        write_frame(&mut send, &Ok::<_, PairingError>(reply), MAX_PAIRING_FRAME).await?;
        let _ = self.events.send(CoreEvent::Paired { device });
        // Quem iniciou fecha a conexão depois de ler a resposta.
        connection.closed().await;
        Ok(())
    }

    async fn reject_pairing(&self, send: &mut iroh::endpoint::SendStream, connection: &Connection, error: PairingError) -> Result<()> {
        write_frame(send, &Err::<(), _>(error), MAX_PAIRING_FRAME).await?;
        let _ = send.finish();
        connection.closed().await;
        Ok(())
    }

    /// Grava o dispositivo usando a chave que o TLS autenticou; o ID e a chave
    /// que o outro lado diz ter são ignorados.
    async fn trust_peer(&self, peer: EndpointId, mut info: DeviceInfo) -> Result<DeviceInfo> {
        info.id = device_id_from_key(peer.as_bytes());
        info.public_key = peer.as_bytes().to_vec();
        info.name = info.name.chars().filter(|c| !c.is_control()).take(64).collect();
        info.added_at = chrono::Utc::now();
        info.last_seen = info.added_at;
        info.is_trusted = true;
        self.trust_store.upsert_device(info.clone()).await?;
        self.capabilities.set_remote_capabilities(info.id, info.capabilities.clone()).await;
        // Ligados por padrão; os demais recursos são opt-in.
        for capability in [Capability::ClipboardText, Capability::Battery] {
            if self.capabilities.is_mutual(info.id, capability).await {
                self.features.set_feature(info.id, capability, true).await?;
            }
        }
        Ok(info)
    }

    // ---- Sessões ----

    /// Guarda um endereço para quando o mDNS não estiver disponível.
    pub async fn remember_addr(&self, addr: EndpointAddr) -> Result<()> {
        let net = self.net.read().await;
        net.as_ref().ok_or(SynoError::NotConnected)?.known.add_endpoint_info(addr);
        Ok(())
    }

    pub async fn connect_device(self: &Arc<Self>, device_id: Uuid) -> Result<()> {
        let dialing = self.dialing.lock().await.entry(device_id).or_default().clone();
        let _dialing = dialing.lock().await;
        if self.sessions.get_session(device_id).await.is_some() {
            return Ok(());
        }
        let device = self.trust_store.get_device(device_id).await.map_err(|_| SynoError::NotPaired)?;
        let key: [u8; 32] = device.info.public_key.as_slice().try_into()
            .map_err(|_| SynoError::Crypto("chave pública inválida".into()))?;
        let peer = EndpointId::from_bytes(&key).map_err(|e| SynoError::Crypto(e.to_string()))?;
        let result = timeout(CONNECT_TIMEOUT, self.dial_session(peer, device_id)).await
            .unwrap_or_else(|_| Err(SynoError::Transport("tempo esgotado ao conectar".into())));
        // O outro lado pode ter discado ao mesmo tempo e vencido.
        if result.is_err() && self.sessions.get_session(device_id).await.is_some() {
            return Ok(());
        }
        result
    }

    async fn dial_session(self: &Arc<Self>, peer: EndpointId, device_id: Uuid) -> Result<()> {
        let endpoint = self.endpoint().await?;
        let connection = endpoint.connect(peer, SESSION_ALPN).await.map_err(transport)?;
        let handshake = async {
            let (mut send, mut recv) = connection.open_bi().await.map_err(transport)?;
            write_frame(&mut send, &self.hello(), MAX_MESSAGE_SIZE).await?;
            match read_frame(&mut recv, MAX_MESSAGE_SIZE).await? {
                Message::HelloAck { version: PROTOCOL_VERSION, capabilities, .. } => Ok((send, recv, capabilities)),
                Message::HelloAck { version, .. } => Err(SynoError::Protocol(format!("versão {version} incompatível"))),
                _ => Err(SynoError::Protocol("esperava HelloAck".into())),
            }
        }.await;
        let (send, recv, capabilities) = handshake.map_err(|e| match connection.close_reason() {
            Some(ConnectionError::ApplicationClosed(c)) if c.error_code == CLOSE_NOT_PAIRED.into() => SynoError::NotPaired,
            _ => e,
        })?;
        let session = Session::new(device_id, connection, send, true);
        self.run_session(session, recv, capabilities).await
    }

    async fn handle_incoming(self: Arc<Self>, connection: Connection) {
        let result = if connection.alpn() == PAIRING_ALPN {
            timeout(HANDSHAKE_TIMEOUT, self.pair_as_listener(&connection)).await
        } else {
            timeout(HANDSHAKE_TIMEOUT, self.accept_session(&connection)).await
        };
        match result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                tracing::debug!("conexão recebida encerrada: {e}");
                connection.close(CLOSE_PROTOCOL.into(), b"error");
            }
            Err(_) => connection.close(CLOSE_PROTOCOL.into(), b"timeout"),
        }
    }

    async fn accept_session(self: &Arc<Self>, connection: &Connection) -> Result<()> {
        // `remote_id` é a chave provada no TLS.
        let device_id = device_id_from_key(connection.remote_id().as_bytes());
        let trusted = self.trust_store.get_device(device_id).await
            .is_ok_and(|d| d.info.is_trusted && !d.is_blocked);
        if !trusted {
            connection.close(CLOSE_NOT_PAIRED.into(), b"not paired");
            return Ok(());
        }
        let (mut send, mut recv) = connection.accept_bi().await.map_err(transport)?;
        let capabilities = match read_frame(&mut recv, MAX_MESSAGE_SIZE).await? {
            Message::Hello { version: PROTOCOL_VERSION, capabilities } => capabilities,
            Message::Hello { version, .. } => return Err(SynoError::Protocol(format!("versão {version} incompatível"))),
            _ => return Err(SynoError::Protocol("esperava Hello".into())),
        };
        let ack = Message::HelloAck {
            version: PROTOCOL_VERSION,
            capabilities: self.config.allowed_capabilities.clone(),
            session_id: Uuid::new_v4(),
        };
        write_frame(&mut send, &ack, MAX_MESSAGE_SIZE).await?;
        let session = Session::new(device_id, connection.clone(), send, false);
        self.run_session(session, recv, capabilities).await
    }

    fn hello(&self) -> Message {
        Message::Hello { version: PROTOCOL_VERSION, capabilities: self.config.allowed_capabilities.clone() }
    }

    async fn run_session(self: &Arc<Self>, session: Arc<Session>, mut recv: RecvStream, capabilities: Vec<Capability>) -> Result<()> {
        let device_id = session.device_id;
        self.capabilities.set_remote_capabilities(device_id, capabilities).await;
        self.features.sync_features(device_id).await?;
        self.trust_store.record_connection(device_id).await?;
        let our_id = self.identity.get_identity().await?.id;
        if !self.sessions.register(our_id, session.clone()).await {
            return Ok(());
        }
        tokio::spawn(self.clone().accept_files(session.clone()));
        let device_id = session.device_id;
        let sharing = self.clone();
        tokio::spawn(async move { sharing.share_shelf(device_id).await });
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                let message = match read_frame::<Message>(&mut recv, MAX_MESSAGE_SIZE).await {
                    Ok(message) => message,
                    Err(e) => {
                        tracing::debug!("sessão encerrada: {e}");
                        break;
                    }
                };
                if this.handle_message(&session, message).await.is_err() {
                    break;
                }
            }
            session.close(CLOSE_NORMAL, "closed");
            this.sessions.unregister(&session).await;
        });
        Ok(())
    }

    /// Depois da stream de mensagens, cada stream aberta pelo outro lado é um arquivo.
    async fn accept_files(self: Arc<Self>, session: Arc<Session>) {
        while let Ok((send, recv)) = session.connection().accept_bi().await {
            let (this, device_id) = (self.clone(), session.device_id);
            tokio::spawn(async move {
                let permissions = Permissions {
                    transfer: this.is_active(device_id, Capability::FileTransfer).await,
                    browse: this.is_active(device_id, Capability::FileManager).await,
                    shelf: this.is_active(device_id, Capability::Shelf).await,
                };
                if let Err(e) = this.files.receive(send, recv, device_id, permissions).await {
                    tracing::debug!("recebimento encerrado: {e}");
                }
            });
        }
    }

    async fn handle_message(self: &Arc<Self>, session: &Arc<Session>, message: Message) -> Result<()> {
        let device_id = session.device_id;
        match message {
            Message::Ping => session.send(Message::Pong).await?,
            Message::Pong => session.pong_received(),
            Message::FeatureToggleAck { capability, enabled: false } => {
                let _ = self.events.send(CoreEvent::Refused { device_id, capability });
            }
            message => match required_capability(&message) {
                Some(capability) if self.is_active(device_id, capability).await => {
                    let message = match message {
                        Message::FileListRequest { id, path } => {
                            tokio::spawn(self.clone().answer_list(session.clone(), id, path));
                            return Ok(());
                        }
                        Message::FolderCreateRequest { id, path, name } => {
                            tokio::spawn(self.clone().answer_create(session.clone(), id, path, name));
                            return Ok(());
                        }
                        Message::ShelfState { items, removed, answer } => {
                            tokio::spawn(self.clone().receive_shelf(device_id, items, removed, answer));
                            return Ok(());
                        }
                        Message::ShelfFileRequest { id, item } => {
                            tokio::spawn(self.clone().answer_shelf_file(session.clone(), id, item));
                            return Ok(());
                        }
                        Message::FileDownloadRequest { id, path, quiet } => {
                            tokio::spawn(self.clone().answer_download(session.clone(), id, path, quiet));
                            return Ok(());
                        }
                        message => message,
                    };
                    let _ = self.events.send(CoreEvent::Message { device_id, message: Box::new(message) });
                }
                Some(capability) => {
                    session.send(Message::FeatureToggleAck { capability, enabled: false }).await?;
                }
                // Inclui FeatureToggle: o outro lado não liga recursos aqui.
                None => tracing::debug!("mensagem não suportada ignorada"),
            },
        }
        Ok(())
    }

    async fn answer_list(self: Arc<Self>, session: Arc<Session>, id: Uuid, path: String) {
        let root = self.files.shared_root();
        let result = tokio::task::spawn_blocking(move || browse::list(root.as_deref(), &path)).await
            .unwrap_or(Err(FileAccessError::Failed));
        let _ = session.send(Message::FileListResponse { id, result }).await;
    }

    async fn answer_create(self: Arc<Self>, session: Arc<Session>, id: Uuid, path: String, name: String) {
        let root = self.files.shared_root();
        let result = tokio::task::spawn_blocking(move || browse::create_folder(root.as_deref(), &path, &name)).await
            .unwrap_or(Err(FileAccessError::Failed));
        let _ = session.send(Message::FolderCreateResponse { id, result }).await;
    }

    /// Sem `async fn`: enviar pode reconectar, o que volta a chamar `handle_message`.
    fn answer_download(self: Arc<Self>, session: Arc<Session>, id: Uuid, path: String, quiet: bool) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        Box::pin(async move {
            let root = self.files.shared_root();
            let opened = tokio::task::spawn_blocking(move || browse::open(root.as_deref(), &path)).await
                .unwrap_or(Err(FileAccessError::Failed));
            let (name, file) = match opened {
                Ok(opened) => opened,
                Err(error) => {
                    let _ = session.send(Message::FileDownloadFailed { id, error }).await;
                    return;
                }
            };
            let outgoing = Outgoing { id, name, requested: true, folder: None, quiet, meter: None };
            if let Err(e) = self.send_file(session.device_id, Capability::FileManager, outgoing, file).await {
                tracing::debug!("arquivo pedido não foi: {e}");
            }
        })
    }

    pub(crate) async fn send_file(self: &Arc<Self>, device_id: Uuid, capability: Capability, outgoing: Outgoing, file: std::fs::File) -> Result<()> {
        let connect = || self.connection_for_files(device_id, capability);
        self.files.send(connect().await?, connect, device_id, outgoing, file).await
    }

    async fn connection_for_files(self: &Arc<Self>, device_id: Uuid, capability: Capability) -> Result<Connection> {
        if !self.is_active(device_id, capability).await {
            return Err(SynoError::PermissionDenied("o envio de arquivos está desligado neste dispositivo".into()));
        }
        self.connect_device(device_id).await?;
        let session = self.sessions.get_session(device_id).await.ok_or(SynoError::NotConnected)?;
        Ok(session.connection().clone())
    }

    /// Recurso permitido para o dispositivo e ligado neste lado.
    pub(crate) async fn is_active(&self, device_id: Uuid, capability: Capability) -> bool {
        self.features.is_enabled(device_id, capability).await
            && self.trust_store.is_capability_allowed(device_id, capability).await.unwrap_or(false)
    }

    async fn reconnect_loop(self: Arc<Self>) {
        loop {
            let mut dials = JoinSet::new();
            for device in self.trust_store.get_all_devices().await.unwrap_or_default() {
                let this = self.clone();
                dials.spawn(async move {
                    if let Err(e) = this.connect_device(device.id).await {
                        tracing::debug!("sem conexão com {}: {e}", device.name);
                    }
                });
            }
            while dials.join_next().await.is_some() {}
            tokio::time::sleep(RECONNECT_INTERVAL).await;
        }
    }
}

/// Recurso que governa cada mensagem já implementada; `None` para o resto.
pub(crate) fn required_capability(message: &Message) -> Option<Capability> {
    match message {
        Message::ClipboardText { .. } => Some(Capability::ClipboardText),
        Message::ShelfState { .. } | Message::ShelfFileRequest { .. } | Message::ShelfFileMissing { .. } => Some(Capability::Shelf),
        Message::ClipboardImage { .. } => Some(Capability::ClipboardImage),
        Message::DeviceStatusRequest | Message::DeviceStatus(_) => Some(Capability::Battery),
        Message::NotificationsRequest
        | Message::NotificationList { .. }
        | Message::NotificationPosted(_)
        | Message::NotificationRemoved { .. } => Some(Capability::Notifications),
        Message::FileListRequest { .. }
        | Message::FileListResponse { .. }
        | Message::FileDownloadRequest { .. }
        | Message::FolderCreateRequest { .. }
        | Message::FolderCreateResponse { .. }
        | Message::FileThumbnailRequest { .. }
        | Message::FileThumbnailResponse { .. }
        | Message::FileDownloadFailed { .. } => Some(Capability::FileManager),
        Message::AppListRequest | Message::AppListResponse { .. } => Some(Capability::PhoneApps),
        Message::FindDeviceRing | Message::FindDeviceStop | Message::FindDeviceState { .. } => Some(Capability::FindDevice),
        Message::PhoneControlsRequest | Message::PhoneControlsState { .. } | Message::PhoneControlSet(_) => Some(Capability::PhoneControls),
        Message::MediaRequest | Message::MediaState { .. } | Message::MediaCommand(_) => Some(Capability::MediaControls),
        Message::NotificationAction { reply: Some(_), .. } => Some(Capability::NotificationReply),
        Message::NotificationAction { reply: None, .. } => Some(Capability::NotificationActions),
        _ => None,
    }
}

fn transport(e: impl std::fmt::Display) -> SynoError {
    SynoError::Transport(e.to_string())
}

fn lan_addrs(addr: &EndpointAddr) -> Vec<SocketAddr> {
    addr.ip_addrs().filter(|a| is_lan(a.ip())).copied().collect()
}

fn lan_only() -> AddrFilter {
    AddrFilter::new(|addrs| {
        std::borrow::Cow::Owned(
            addrs.iter()
                .filter(|a| matches!(a, TransportAddr::Ip(ip) if is_lan(ip.ip())))
                .cloned()
                .collect(),
        )
    })
}

fn is_lan(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_unicast_link_local() || ip.is_loopback(),
    }
}

/// Com IPv6, dois aparelhos do mesmo Wi-Fi costumam se falar pelos endereços
/// globais; eles contam como rede local se dividem a sub-rede /64 com a nossa.
fn is_on_our_network(ip: IpAddr, ours: &EndpointAddr) -> bool {
    let prefix = |ip: IpAddr| match ip.to_canonical() {
        IpAddr::V6(ip) => Some(ip.to_bits() >> 64),
        IpAddr::V4(_) => None,
    };
    is_lan(ip) || prefix(ip).is_some_and(|p| ours.ip_addrs().any(|a| prefix(a.ip()) == Some(p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_addresses_are_lan() {
        for ip in ["192.168.0.10", "10.1.2.3", "172.16.0.1", "169.254.1.1", "127.0.0.1", "::1", "fe80::1", "fd00::1", "::ffff:192.168.0.1"] {
            assert!(is_lan(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "172.32.0.1", "2001:4860:4860::8888", "::ffff:8.8.8.8"] {
            assert!(!is_lan(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn global_ipv6_needs_our_prefix() {
        let ours = EndpointAddr::new(SecretKey::generate().public())
            .with_ip_addr("[2001:db8:1:2::10]:1".parse().unwrap())
            .with_ip_addr("203.0.113.5:1".parse().unwrap());
        let on_network = |ip: &str| is_on_our_network(ip.parse().unwrap(), &ours);
        assert!(on_network("2001:db8:1:2::99"));
        assert!(on_network("192.168.0.9"));
        assert!(!on_network("2001:db8:1:3::99"));
        assert!(!on_network("203.0.113.6"));
    }
}
