//! Envio de arquivos: uma stream QUIC por arquivo, à parte da stream de mensagens.
//!
//! Quem envia abre a stream e manda `Offer`; o outro lado responde `Accepted`,
//! recebe exatamente `size` bytes e responde `Done`. O TLS já garante a integridade.
//!
//! Se a conexão cair, os dois lados esperam. Quem envia reconecta e repete a oferta
//! com o mesmo `id`; quem recebe responde `Resume` com o ponto onde parou.
//!
//! Um arquivo pedido (`FileDownloadRequest`) vem do mesmo jeito, com o `id` do pedido.

use crate::wire::{read_frame, write_frame};
use crate::{browse, CoreEvent, Result, SynoError};
use iroh::endpoint::{Connection, ReadError, RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use syno_protocol::FileAccessError;
use tokio::sync::{broadcast, mpsc, Notify};
use tokio::time::{timeout, timeout_at, Instant};
use uuid::Uuid;

const MAX_FRAME: usize = 16 * 1024;
const BUFFER: usize = 256 * 1024;
const REPLY_TIMEOUT: Duration = Duration::from_secs(20);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);
const PART_PREFIX: &str = ".syno-";
const PART_SUFFIX: &str = ".part";
const MAX_NAME_BYTES: usize = 200;
const CODE_CANCELLED: u32 = 1;
const CODE_FAILED: u32 = 2;
/// Quem envia desistiu desta stream, mas vai tentar de novo.
const CODE_INTERRUPTED: u32 = 3;
/// Prazo para o começo do envio: a conexão pode ser de um app que acabou de fechar,
/// e isso só aparece ao usá-la.
const FIRST_CONTACT_WINDOW: Duration = Duration::from_secs(20);
const RETRY_INTERVAL: Duration = Duration::from_secs(1);
/// Quantos recebimentos terminados lembrar, para responder a quem não soube do fim.
const MAX_ENDED: usize = 64;
/// Sobras de quando o programa fechou no meio; as mais novas podem estar em uso.
const STALE_PART: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Offer {
    /// O mesmo em todas as tentativas de um envio.
    #[serde(default = "Uuid::new_v4")]
    id: Uuid,
    name: String,
    size: u64,
    /// `id` é de um pedido de quem recebe.
    #[serde(default)]
    requested: bool,
    /// Pasta de quem recebe onde gravar; sem ela, vai para a dos recebidos.
    #[serde(default)]
    folder: Option<String>,
}

/// O que vai na oferta, além do arquivo.
pub(crate) struct Outgoing {
    pub id: Uuid,
    pub name: String,
    pub requested: bool,
    pub folder: Option<String>,
    /// Não aparece na lista de transferências.
    pub quiet: bool,
    /// Para quem acompanha de fora.
    pub meter: Option<Arc<Meter>>,
}

/// Andamento de um arquivo que faz parte de um envio maior.
#[derive(Default)]
pub(crate) struct Meter {
    moved: AtomicU64,
    waiting: AtomicBool,
}

impl Meter {
    pub fn moved(&self) -> u64 {
        self.moved.load(Ordering::Relaxed)
    }

    pub fn waiting(&self) -> bool {
        self.waiting.load(Ordering::Relaxed)
    }
}

/// O que o dispositivo pode fazer agora.
pub(crate) struct Permissions {
    pub transfer: bool,
    pub browse: bool,
    pub shelf: bool,
}

/// O que combinamos com quem vai mandar um arquivo pedido.
struct Request {
    progress: mpsc::UnboundedSender<Fetch>,
    place: Place,
}

/// Onde gravar um arquivo pedido. Só os que vão para os recebidos aparecem na lista de transferências.
#[derive(Clone)]
enum Place {
    Downloads,
    /// Com o tamanho que o arquivo tem de ter.
    Shelf(PathBuf, u64),
    Folder(PathBuf),
}

/// Como anda um arquivo que pedimos.
pub(crate) enum Fetch {
    Started,
    Ended(std::result::Result<PathBuf, FileError>),
}

/// Enquanto existir, o arquivo com este `id` é aceito.
pub(crate) struct Expected<'a> {
    owner: &'a FileTransfers,
    key: IncomingKey,
    pub progress: mpsc::UnboundedReceiver<Fetch>,
}

impl Drop for Expected<'_> {
    fn drop(&mut self) {
        self.owner.expected.lock().unwrap().remove(&self.key);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum Reply {
    Accepted,
    /// Já tem os primeiros `offset` bytes.
    Resume { offset: u64 },
    Done,
    Failed(FileError),
}

/// O texto já serve para mostrar ao usuário.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
pub enum FileError {
    #[error("cancelado")]
    Cancelled,
    #[error("o envio de arquivos está desligado no outro dispositivo")]
    Disabled,
    #[error("o outro dispositivo não conseguiu gravar o arquivo")]
    Storage,
    #[error("o arquivo mudou durante o envio")]
    Changed,
    #[error("isso não é um arquivo comum")]
    NotAFile,
    #[error("a conexão caiu")]
    Disconnected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferState {
    Active,
    /// A conexão caiu; continua sozinha se ela voltar a tempo.
    Waiting,
    /// Ao receber, traz onde o arquivo ficou.
    Done { path: Option<PathBuf> },
    Failed(FileError),
}

#[derive(Debug, Clone)]
pub struct Transfer {
    pub id: Uuid,
    pub device_id: Uuid,
    pub name: String,
    pub size: u64,
    pub transferred: u64,
    pub incoming: bool,
    /// Pedido por quem recebe, em vez de enviado por conta própria.
    pub requested: bool,
    pub state: TransferState,
}

type Streams = (SendStream, RecvStream);
/// Dispositivo que envia e o `Offer::id` dele.
type IncomingKey = (Uuid, Uuid);

struct Active {
    device_id: Uuid,
    cancel: Arc<Notify>,
}

#[derive(Default)]
struct Incoming {
    /// Entrega a stream nova a quem já cuida do arquivo; `None` manda desistir.
    running: HashMap<IncomingKey, mpsc::UnboundedSender<Option<Streams>>>,
    ended: VecDeque<(IncomingKey, Reply)>,
}

pub struct FileTransfers {
    dir: PathBuf,
    /// Quanto esperar a conexão voltar.
    resume_window: Duration,
    events: broadcast::Sender<CoreEvent>,
    active: Mutex<HashMap<Uuid, Active>>,
    incoming: Mutex<Incoming>,
    expected: Mutex<HashMap<IncomingKey, Request>>,
    /// O que os outros dispositivos podem ver; vazio enquanto não houver permissão.
    shared_root: Mutex<Option<PathBuf>>,
}

impl FileTransfers {
    pub(crate) fn new(dir: PathBuf, resume_window: Duration, events: broadcast::Sender<CoreEvent>) -> Self {
        remove_stale_parts(&dir);
        Self { dir, resume_window, events, active: Mutex::default(), incoming: Mutex::default(), expected: Mutex::default(), shared_root: Mutex::default() }
    }

    pub(crate) fn shared_root(&self) -> Option<PathBuf> {
        self.shared_root.lock().unwrap().clone()
    }

    pub(crate) fn set_shared_root(&self, root: Option<PathBuf>) {
        *self.shared_root.lock().unwrap() = root;
    }

    pub(crate) fn expect(&self, device_id: Uuid, id: Uuid) -> Expected<'_> {
        self.expect_file((device_id, id), Place::Downloads)
    }

    /// Grava em `dir`, sem aparecer na lista de transferências.
    pub(crate) fn expect_on_shelf(&self, device_id: Uuid, id: Uuid, dir: PathBuf, size: u64) -> Expected<'_> {
        self.expect_file((device_id, id), Place::Shelf(dir, size))
    }

    /// Como em `expect_on_shelf`, para uma pasta sincronizada.
    pub(crate) fn expect_in_folder(&self, device_id: Uuid, id: Uuid, dir: PathBuf) -> Expected<'_> {
        self.expect_file((device_id, id), Place::Folder(dir))
    }

    fn expect_file(&self, key: IncomingKey, place: Place) -> Expected<'_> {
        let (sender, progress) = mpsc::unbounded_channel();
        self.expected.lock().unwrap().insert(key, Request { progress: sender, place });
        Expected { owner: self, key, progress }
    }

    fn tell(&self, key: &IncomingKey, fetch: Fetch) {
        if let Some(waiting) = self.expected.lock().unwrap().get(key) {
            let _ = waiting.progress.send(fetch);
        }
    }

    fn requested_place(&self, offer: &Offer, key: &IncomingKey) -> Option<Place> {
        self.expected.lock().unwrap().get(key).filter(|_| offer.requested).map(|r| r.place.clone())
    }

    /// Onde gravar, ou por que não.
    async fn destination(&self, offer: &Offer, key: &IncomingKey, permissions: &Permissions) -> std::result::Result<PathBuf, FileError> {
        let allowed = if offer.requested {
            match self.requested_place(offer, key) {
                Some(Place::Shelf(dir, size)) if permissions.shelf => {
                    return if offer.size == size { Ok(dir) } else { Err(FileError::Changed) };
                }
                Some(Place::Folder(dir)) if permissions.browse => return Ok(dir),
                Some(Place::Downloads) => permissions.browse,
                _ => false,
            }
        } else if offer.folder.is_some() {
            permissions.browse
        } else {
            permissions.transfer
        };
        if !allowed {
            return Err(FileError::Disabled);
        }
        // A pasta não vale para o que pedimos: quem envia não escolhe onde gravar aqui.
        let Some(folder) = offer.folder.clone().filter(|_| !offer.requested) else { return Ok(self.dir.clone()) };
        let root = self.shared_root();
        let resolved = tokio::task::spawn_blocking(move || {
            let dir = browse::resolve(root.as_deref(), &folder)?;
            remove_stale_parts(&dir);
            Ok::<_, FileAccessError>(dir)
        });
        resolved.await.map_err(|_| FileError::Storage)?.map_err(|e| {
            tracing::debug!("pasta recusada: {e}");
            FileError::Storage
        })
    }

    pub(crate) fn resume_window(&self) -> Duration {
        self.resume_window
    }

    /// Põe na lista de transferências algo que não é um arquivo só.
    pub(crate) fn track(&self, transfer: Transfer) -> Job<'_> {
        Job::start(self, transfer, false)
    }

    pub fn cancel(&self, id: Uuid) {
        if let Some(active) = self.active.lock().unwrap().get(&id) {
            active.cancel.notify_one();
        }
    }

    pub(crate) fn cancel_device(&self, device_id: Uuid) {
        for active in self.active.lock().unwrap().values().filter(|a| a.device_id == device_id) {
            active.cancel.notify_one();
        }
    }

    /// Uma queda não encerra o envio: `reconnect` é chamado até dar certo ou acabar o prazo.
    pub(crate) async fn send<F>(&self, connection: Connection, reconnect: impl Fn() -> F, device_id: Uuid, outgoing: Outgoing, file: std::fs::File) -> Result<()>
    where
        F: Future<Output = Result<Connection>>,
    {
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(FileError::NotAFile.into());
        }
        let mut source = Source { file: File::from_std(file), modified: metadata.modified().ok(), folder: outgoing.folder, accepted: false };
        let mut job = Job::start(self, Transfer {
            id: outgoing.id,
            device_id,
            name: safe_name(&outgoing.name),
            size: metadata.len(),
            transferred: 0,
            incoming: false,
            requested: outgoing.requested,
            state: TransferState::Active,
        }, outgoing.quiet);
        job.meter = outgoing.meter;
        let result = self.send_until_done(connection, reconnect, &mut source, &mut job).await;
        job.finish(result.clone().map(|()| None));
        result.map_err(Into::into)
    }

    async fn send_until_done<F>(&self, first: Connection, reconnect: impl Fn() -> F, source: &mut Source, job: &mut Job<'_>) -> std::result::Result<(), FileError>
    where
        F: Future<Output = Result<Connection>>,
    {
        let mut connection = Some(first);
        let mut deadline = Instant::now();
        let mut waiting = false;
        loop {
            if let Some(connection) = connection.take() {
                let before = (source.accepted, job.moved);
                let result = attempt(&connection, source, job).await;
                if result != Err(FileError::Disconnected) {
                    return result;
                }
                // O prazo só recomeça se houve avanço.
                if !waiting || (source.accepted, job.moved) != before {
                    let window = if source.accepted { self.resume_window } else { self.resume_window.min(FIRST_CONTACT_WINDOW) };
                    deadline = Instant::now() + window;
                }
                waiting = true;
                job.wait();
            }
            let retry = async {
                tokio::time::sleep(RETRY_INTERVAL).await;
                reconnect().await
            };
            let retried = tokio::select! {
                r = timeout_at(deadline, retry) => r,
                _ = job.cancel.notified() => return Err(FileError::Cancelled),
            };
            connection = match retried {
                Err(_) => return Err(FileError::Disconnected),
                Ok(Ok(connection)) => Some(connection),
                // Desligado ou despareado enquanto esperava.
                Ok(Err(SynoError::NotPaired | SynoError::PermissionDenied(_))) => return Err(FileError::Cancelled),
                Ok(Err(e)) => {
                    tracing::debug!("envio ainda sem conexão: {e}");
                    None
                }
            };
        }
    }

    /// Atende uma stream aberta pelo outro lado.
    pub(crate) async fn receive(&self, mut send: SendStream, mut recv: RecvStream, device_id: Uuid, permissions: Permissions) -> Result<()> {
        let offer: Offer = timeout(REPLY_TIMEOUT, read_frame(&mut recv, MAX_FRAME)).await
            .map_err(|_| FileError::Disconnected)??;
        let key = (device_id, offer.id);
        let quiet = matches!(self.requested_place(&offer, &key), Some(Place::Shelf(..) | Place::Folder(_)));
        let destination = self.destination(&offer, &key, &permissions).await;
        let mut resumes = {
            let mut incoming = self.incoming.lock().unwrap();
            if let Some(running) = incoming.running.get(&key) {
                let _ = running.send(destination.is_ok().then_some((send, recv)));
                return Ok(());
            }
            let ended = incoming.ended.iter().find(|(k, _)| *k == key).map(|(_, reply)| reply.clone());
            match (ended, destination) {
                (Some(reply), _) => Err(reply),
                (None, Err(e)) => Err(Reply::Failed(e)),
                (None, Ok(dir)) => {
                    let (running, resumes) = mpsc::unbounded_channel();
                    incoming.running.insert(key, running);
                    Ok((resumes, dir))
                }
            }
        };
        let (resumes, dir) = match &mut resumes {
            Ok((resumes, dir)) => (resumes, dir),
            Err(reply) => return conclude(&mut send, &mut recv, reply).await,
        };

        self.tell(&key, Fetch::Started);
        let mut job = Job::start(self, Transfer {
            id: Uuid::new_v4(),
            device_id,
            name: safe_name(&offer.name),
            size: offer.size,
            transferred: 0,
            incoming: true,
            requested: offer.requested,
            state: TransferState::Active,
        }, quiet);
        let mut streams = (send, recv);
        let result = self.receive_until_done(dir, &mut streams, resumes, &mut job).await;
        let reply = match &result {
            Ok(_) => Reply::Done,
            Err(e) => Reply::Failed(e.clone()),
        };
        {
            let mut incoming = self.incoming.lock().unwrap();
            incoming.running.remove(&key);
            // Se só faltou conexão, quem envia ainda pode recomeçar do zero.
            if result != Err(FileError::Disconnected) {
                incoming.ended.push_back((key, reply.clone()));
                if incoming.ended.len() > MAX_ENDED {
                    incoming.ended.pop_front();
                }
            }
        }
        job.finish(result.clone().map(Some));
        self.tell(&key, Fetch::Ended(result));
        while let Ok(Some(newer)) = resumes.try_recv() {
            streams = newer;
        }
        conclude(&mut streams.0, &mut streams.1, &reply).await
    }

    async fn receive_until_done(&self, dir: &Path, streams: &mut Streams, resumes: &mut mpsc::UnboundedReceiver<Option<Streams>>, job: &mut Job<'_>) -> std::result::Result<PathBuf, FileError> {
        let cancel = job.cancel.clone();
        let mut partial = Partial::create(dir, job.transfer.id).await.map_err(storage)?;
        loop {
            let result = tokio::select! {
                r = receive_file(streams, &mut partial.file, job) => r,
                // Quem envia notou a queda antes de nós.
                next = resumes.recv() => match next.flatten() {
                    Some(newer) => {
                        *streams = newer;
                        continue;
                    }
                    None => Err(FileError::Cancelled),
                },
                _ = cancel.notified() => Err(FileError::Cancelled),
            };
            match result {
                Ok(()) => return partial.complete(dir, &job.transfer.name).await.map_err(storage),
                Err(FileError::Disconnected) => {}
                Err(e) => return Err(e),
            }
            job.wait();
            tokio::select! {
                next = timeout(self.resume_window, resumes.recv()) => match next {
                    Ok(Some(Some(newer))) => *streams = newer,
                    Ok(_) => return Err(FileError::Cancelled),
                    Err(_) => return Err(FileError::Disconnected),
                },
                _ = cancel.notified() => return Err(FileError::Cancelled),
            }
        }
    }
}

fn storage(e: io::Error) -> FileError {
    tracing::warn!("não foi possível gravar o arquivo recebido: {e}");
    FileError::Storage
}

/// Diz a quem envia como terminou.
async fn conclude(send: &mut SendStream, recv: &mut RecvStream, reply: &Reply) -> Result<()> {
    // A resposta vai antes do `stop`, para quem envia saber o motivo.
    write_frame(send, reply, MAX_FRAME).await?;
    let _ = send.finish();
    if matches!(reply, Reply::Failed(_)) {
        let _ = recv.stop(CODE_FAILED.into());
    }
    Ok(())
}

/// O arquivo de quem envia, mantido aberto entre as tentativas.
struct Source {
    file: File,
    modified: Option<SystemTime>,
    folder: Option<String>,
    /// O outro lado já aceitou alguma vez.
    accepted: bool,
}

async fn attempt(connection: &Connection, source: &mut Source, job: &mut Job<'_>) -> std::result::Result<(), FileError> {
    let (mut send, mut recv) = connection.open_bi().await.map_err(|_| FileError::Disconnected)?;
    let cancel = job.cancel.clone();
    let result = tokio::select! {
        r = send_file(&mut send, &mut recv, source, job) => r,
        _ = cancel.notified() => Err(FileError::Cancelled),
    };
    if let Err(e) = &result {
        let code = match e {
            FileError::Cancelled => CODE_CANCELLED,
            FileError::Disconnected => CODE_INTERRUPTED,
            _ => CODE_FAILED,
        };
        let _ = send.reset(code.into());
    }
    result
}

async fn send_file(send: &mut SendStream, recv: &mut RecvStream, source: &mut Source, job: &mut Job<'_>) -> std::result::Result<(), FileError> {
    let offer = Offer { id: job.transfer.id, name: job.transfer.name.clone(), size: job.transfer.size, requested: job.transfer.requested, folder: source.folder.clone() };
    write_frame(send, &offer, MAX_FRAME).await.map_err(|_| FileError::Disconnected)?;
    let offset = match reply(recv).await? {
        Reply::Accepted => 0,
        Reply::Resume { offset } if offset <= offer.size => offset,
        Reply::Resume { .. } => return Err(FileError::Storage),
        // Já tinha terminado; só a resposta se perdeu na queda.
        Reply::Done => return Ok(()),
        Reply::Failed(e) => return Err(e),
    };
    let file = &mut source.file;
    if source.accepted {
        // Continuar um arquivo alterado juntaria pedaços de versões diferentes.
        let now = file.metadata().await.map_err(|_| FileError::Changed)?;
        if now.len() != offer.size || now.modified().ok() != source.modified {
            return Err(FileError::Changed);
        }
        file.seek(io::SeekFrom::Start(offset)).await.map_err(|_| FileError::Changed)?;
    }
    source.accepted = true;
    job.continue_from(offset);

    let mut buffer = vec![0; BUFFER];
    let mut left = offer.size - offset;
    while left > 0 {
        let want = buffer.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        let n = file.read(&mut buffer[..want]).await.map_err(|_| FileError::Changed)?;
        if n == 0 {
            return Err(FileError::Changed);
        }
        if send.write_all(&buffer[..n]).await.is_err() {
            // O outro lado parou de ler; a resposta dele diz por quê.
            return Err(match reply(recv).await? {
                Reply::Failed(e) => e,
                _ => FileError::Disconnected,
            });
        }
        left -= n as u64;
        job.advance(n);
    }
    let _ = send.finish();
    match reply(recv).await? {
        Reply::Done => Ok(()),
        Reply::Failed(e) => Err(e),
        _ => Err(FileError::Disconnected),
    }
}

async fn reply(recv: &mut RecvStream) -> std::result::Result<Reply, FileError> {
    match timeout(REPLY_TIMEOUT, read_frame(recv, MAX_FRAME)).await {
        Ok(Ok(reply)) => Ok(reply),
        _ => Err(FileError::Disconnected),
    }
}

/// Recebe o que falta. Pode ser interrompida e chamada de novo com outra stream.
async fn receive_file((send, recv): &mut Streams, file: &mut File, job: &mut Job<'_>) -> std::result::Result<(), FileError> {
    // Uma gravação interrompida pode ter ido além do que foi contado.
    let offset = job.transfer.transferred;
    file.flush().await.map_err(storage)?;
    file.set_len(offset).await.map_err(storage)?;
    file.seek(io::SeekFrom::Start(offset)).await.map_err(storage)?;
    let accept = if offset == 0 { Reply::Accepted } else { Reply::Resume { offset } };
    write_frame(send, &accept, MAX_FRAME).await.map_err(|_| FileError::Disconnected)?;
    job.continue_from(offset);

    let mut buffer = vec![0; BUFFER];
    let mut left = job.transfer.size - offset;
    while left > 0 {
        let want = buffer.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        let n = match recv.read(&mut buffer[..want]).await {
            Ok(Some(n)) => n,
            Err(ReadError::Reset(code)) if code == CODE_CANCELLED.into() => return Err(FileError::Cancelled),
            Err(ReadError::Reset(code)) if code == CODE_FAILED.into() => return Err(FileError::Changed),
            Ok(None) | Err(_) => return Err(FileError::Disconnected),
        };
        file.write_all(&buffer[..n]).await.map_err(storage)?;
        left -= n as u64;
        job.advance(n);
    }
    file.flush().await.map_err(storage)
}

/// Arquivo ainda incompleto; some se o recebimento não terminar.
struct Partial {
    file: File,
    path: PartPath,
}

struct PartPath(PathBuf);

impl Drop for PartPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Partial {
    async fn create(dir: &Path, id: Uuid) -> io::Result<Self> {
        tokio::fs::create_dir_all(dir).await?;
        let path = dir.join(format!("{PART_PREFIX}{id}{PART_SUFFIX}"));
        let file = File::create_new(&path).await?;
        Ok(Self { file, path: PartPath(path) })
    }

    async fn complete(self, dir: &Path, name: &str) -> io::Result<PathBuf> {
        drop(self.file);
        let path = reserve(dir, name)?;
        if let Err(e) = tokio::fs::rename(&self.path.0, &path).await {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        Ok(path)
    }
}

/// Arquivo que ainda está chegando.
pub(crate) fn is_part(name: &str) -> bool {
    name.starts_with(PART_PREFIX) && name.ends_with(PART_SUFFIX)
}

fn remove_stale_parts(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let age = entry.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok());
        if entry.file_name().to_str().is_some_and(is_part) && age.is_some_and(|age| age > STALE_PART) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Cria um arquivo vazio com um nome livre, sem nunca sobrescrever outro.
pub(crate) fn reserve(dir: &Path, name: &str) -> io::Result<PathBuf> {
    let (stem, extension) = split_extension(name);
    for n in 0..10_000 {
        let path = dir.join(if n == 0 { name.to_string() } else { format!("{stem} ({n}){extension}") });
        match std::fs::File::create_new(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

pub(crate) fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 && name.len() - dot <= 16 => name.split_at(dot),
        _ => (name, ""),
    }
}

/// O nome vem do outro lado: vira um nome simples, válido em qualquer sistema.
pub(crate) fn safe_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = name.chars()
        // Os invisíveis de direção de texto servem para disfarçar a extensão.
        .filter(|c| !c.is_control() && !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    let name = name.trim().trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return "arquivo".into();
    }
    let (stem, extension) = split_extension(name);
    let mut end = stem.len().min(MAX_NAME_BYTES - extension.len());
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    let device = stem.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (device.len() == 4 && (device.starts_with("COM") || device.starts_with("LPT")) && device.ends_with(|c: char| c.is_ascii_digit()));
    format!("{}{}{extension}", if reserved { "_" } else { "" }, &stem[..end])
}

/// Uma transferência em andamento; avisa a interface e some da lista ao terminar.
pub(crate) struct Job<'a> {
    owner: &'a FileTransfers,
    pub transfer: Transfer,
    quiet: bool,
    meter: Option<Arc<Meter>>,
    pub cancel: Arc<Notify>,
    reported: Instant,
    /// Bytes que passaram por aqui, somando todas as tentativas.
    moved: u64,
}

impl<'a> Job<'a> {
    fn start(owner: &'a FileTransfers, transfer: Transfer, quiet: bool) -> Self {
        let device_id = transfer.device_id;
        let cancel = Arc::new(Notify::new());
        owner.active.lock().unwrap().insert(transfer.id, Active { device_id, cancel: cancel.clone() });
        let job = Self { owner, transfer, quiet, meter: None, cancel, reported: Instant::now(), moved: 0 };
        job.report();
        job
    }

    fn advance(&mut self, bytes: usize) {
        self.transfer.transferred += bytes as u64;
        self.moved += bytes as u64;
        self.measure();
        if self.reported.elapsed() >= PROGRESS_INTERVAL {
            self.reported = Instant::now();
            self.report();
        }
    }

    fn wait(&mut self) {
        self.transfer.state = TransferState::Waiting;
        self.measure();
        self.report();
    }

    fn measure(&self) {
        if let Some(meter) = &self.meter {
            meter.moved.store(self.transfer.transferred, Ordering::Relaxed);
            meter.waiting.store(self.transfer.state == TransferState::Waiting, Ordering::Relaxed);
        }
    }

    /// Para um conjunto de arquivos, medido por quem o envia.
    pub fn show(&mut self, transferred: u64, waiting: bool) {
        let state = if waiting { TransferState::Waiting } else { TransferState::Active };
        let changed = self.transfer.state != state;
        self.transfer.transferred = transferred;
        self.transfer.state = state;
        if changed || self.reported.elapsed() >= PROGRESS_INTERVAL {
            self.reported = Instant::now();
            self.report();
        }
    }

    fn continue_from(&mut self, offset: u64) {
        self.transfer.transferred = offset;
        if self.transfer.state != TransferState::Active {
            self.transfer.state = TransferState::Active;
            self.report();
        }
        self.measure();
    }

    pub fn finish(mut self, result: std::result::Result<Option<PathBuf>, FileError>) {
        self.transfer.state = match result {
            Ok(path) => TransferState::Done { path },
            Err(e) => TransferState::Failed(e),
        };
        self.report();
    }

    fn report(&self) {
        if !self.quiet {
            let _ = self.owner.events.send(CoreEvent::Transfer(self.transfer.clone()));
        }
    }
}

impl Drop for Job<'_> {
    fn drop(&mut self) {
        self.owner.active.lock().unwrap().remove(&self.transfer.id);
    }
}

impl From<FileError> for SynoError {
    fn from(e: FileError) -> Self {
        SynoError::File(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_the_network_are_made_safe() {
        for (given, expected) in [
            ("foto.jpg", "foto.jpg"),
            ("férias de verão.tar.gz", "férias de verão.tar.gz"),
            ("../../.bashrc", ".bashrc"),
            ("C:\\Windows\\a.exe", "a.exe"),
            ("/", "arquivo"),
            ("..", "arquivo"),
            ("a:b?.txt", "a_b_.txt"),
            ("con.txt", "_con.txt"),
            ("nota\u{202e}fdp.exe", "notafdp.exe"),
            ("a\nb\0.txt", "ab.txt"),
        ] {
            assert_eq!(safe_name(given), expected, "{given:?}");
        }
        let long = safe_name(&format!("{}.jpeg", "ç".repeat(300)));
        assert!(long.len() <= MAX_NAME_BYTES && long.ends_with("ç.jpeg"), "{long}");
    }

    #[test]
    fn only_old_leftovers_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let old = SystemTime::now() - STALE_PART * 2;
        for (name, modified) in [(".syno-a.part", old), (".syno-b.part", SystemTime::now()), ("foto.part", old)] {
            std::fs::File::create(dir.path().join(name)).unwrap().set_modified(modified).unwrap();
        }
        remove_stale_parts(dir.path());
        let mut left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, [".syno-b.part", "foto.part"]);
    }

    async fn offer(connection: &Connection, id: Uuid, content: &[u8]) -> (SendStream, RecvStream, Reply) {
        let (mut send, mut recv) = connection.open_bi().await.unwrap();
        write_frame(&mut send, &Offer { id, name: "a.txt".into(), size: content.len() as u64, requested: false, folder: None }, MAX_FRAME).await.unwrap();
        let reply = reply(&mut recv).await.unwrap();
        (send, recv, reply)
    }

    /// Uma conexão de verdade e quem recebe os arquivos do outro lado dela.
    async fn receiver(dir: &Path) -> (Connection, [iroh::Endpoint; 2]) {
        use iroh::{endpoint::presets, Endpoint, EndpointAddr, RelayMode};
        let bind = || Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled).alpns(vec![b"t".to_vec()]).bind();
        let (us, them) = (bind().await.unwrap(), bind().await.unwrap());
        let port = us.bound_sockets().iter().find(|a| a.is_ipv4()).unwrap().port();
        let addr = EndpointAddr::new(us.id()).with_ip_addr(([127, 0, 0, 1], port).into());
        let accepting = us.clone();
        let accepted = tokio::spawn(async move { accepting.accept().await.unwrap().await.unwrap() });
        let sender = them.connect(addr, b"t").await.unwrap();
        let receiver = accepted.await.unwrap();

        let files = Arc::new(FileTransfers::new(dir.into(), Duration::from_secs(20), broadcast::channel(64).0));
        let device = Uuid::new_v4();
        tokio::spawn(async move {
            while let Ok((send, recv)) = receiver.accept_bi().await {
                let files = files.clone();
                tokio::spawn(async move { files.receive(send, recv, device, Permissions { transfer: true, browse: false, shelf: false }).await });
            }
        });
        (sender, [us, them])
    }

    #[tokio::test]
    async fn dead_first_connection_is_replaced() {
        let (dir, unused) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (dead, _dead_ends) = receiver(unused.path()).await;
        dead.close(0u32.into(), b"");
        let (alive, _ends) = receiver(dir.path()).await;
        let source = dir.path().join("origem");
        std::fs::write(&source, "oi").unwrap();
        let files = FileTransfers::new(unused.path().into(), Duration::from_secs(20), broadcast::channel(64).0);
        let reconnect = || async { Ok(alive.clone()) };
        files.send(dead, reconnect, Uuid::new_v4(), Outgoing { id: Uuid::new_v4(), name: "a.txt".into(), requested: false, folder: None, quiet: false, meter: None }, std::fs::File::open(source).unwrap()).await.unwrap();
        assert_eq!(std::fs::read(dir.path().join("a.txt")).unwrap(), b"oi");
    }

    /// Se o `Done` se perde na queda, repetir a oferta não pode duplicar o arquivo.
    #[tokio::test]
    async fn repeated_offers_continue_or_learn_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let (sender, _ends) = receiver(dir.path()).await;
        let (id, content) = (Uuid::new_v4(), b"0123456789");
        let (mut first, _first_recv, answer) = offer(&sender, id, content).await;
        assert!(matches!(answer, Reply::Accepted), "{answer:?}");
        first.write_all(&content[..4]).await.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        // A primeira stream continua aberta: a nova oferta toma o lugar dela.
        let (mut second, mut second_recv, answer) = offer(&sender, id, content).await;
        assert!(matches!(answer, Reply::Resume { offset: 4 }), "{answer:?}");
        second.write_all(&content[4..]).await.unwrap();
        assert!(matches!(reply(&mut second_recv).await, Ok(Reply::Done)));

        let (_, _, answer) = offer(&sender, id, content).await;
        assert!(matches!(answer, Reply::Done), "{answer:?}");
        let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["a.txt"]);
        assert_eq!(std::fs::read(dir.path().join("a.txt")).unwrap(), content);
    }

    #[test]
    fn existing_files_are_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let names: Vec<_> = (0..3).map(|_| reserve(dir.path(), "a.txt").unwrap().file_name().unwrap().to_owned()).collect();
        assert_eq!(names, ["a.txt", "a (1).txt", "a (2).txt"]);
    }
}
