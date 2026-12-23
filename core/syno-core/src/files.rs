//! Envio de arquivos: uma stream QUIC por arquivo, à parte da stream de mensagens.
//!
//! Quem envia abre a stream e manda `Offer`; o outro lado responde `Accepted`,
//! recebe exatamente `size` bytes e responde `Done`. O TLS já garante a integridade.

use crate::wire::{read_frame, write_frame};
use crate::{CoreEvent, Result, SynoError};
use iroh::endpoint::{Connection, ReadError, RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{broadcast, Notify};
use tokio::time::{timeout, Instant};
use uuid::Uuid;

const MAX_FRAME: usize = 16 * 1024;
const BUFFER: usize = 256 * 1024;
const REPLY_TIMEOUT: Duration = Duration::from_secs(20);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);
const MAX_NAME_BYTES: usize = 200;
const CODE_CANCELLED: u32 = 1;
const CODE_FAILED: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Offer {
    name: String,
    size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum Reply {
    Accepted,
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
    pub state: TransferState,
}

pub struct FileTransfers {
    dir: PathBuf,
    events: broadcast::Sender<CoreEvent>,
    active: Mutex<HashMap<Uuid, Arc<Notify>>>,
}

impl FileTransfers {
    pub(crate) fn new(dir: PathBuf, events: broadcast::Sender<CoreEvent>) -> Self {
        Self { dir, events, active: Mutex::default() }
    }

    pub fn cancel(&self, id: Uuid) {
        if let Some(cancel) = self.active.lock().unwrap().get(&id) {
            cancel.notify_one();
        }
    }

    pub(crate) async fn send(&self, connection: &Connection, device_id: Uuid, name: &str, file: std::fs::File) -> Result<()> {
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(FileError::NotAFile.into());
        }
        let mut job = Job::start(self, device_id, safe_name(name), metadata.len(), false);
        let cancel = job.cancel.clone();
        let result = async {
            let (mut send, mut recv) = connection.open_bi().await.map_err(|_| FileError::Disconnected)?;
            let result = tokio::select! {
                r = send_file(&mut send, &mut recv, File::from_std(file), &mut job) => r,
                _ = cancel.notified() => Err(FileError::Cancelled),
            };
            if let Err(e) = &result {
                let _ = send.reset(if *e == FileError::Cancelled { CODE_CANCELLED } else { CODE_FAILED }.into());
            }
            result
        }.await;
        job.finish(result.clone().map(|()| None));
        result.map_err(Into::into)
    }

    /// Atende uma stream aberta pelo outro lado.
    pub(crate) async fn receive(&self, mut send: SendStream, mut recv: RecvStream, device_id: Uuid, allowed: bool) -> Result<()> {
        let offer: Offer = timeout(REPLY_TIMEOUT, read_frame(&mut recv, MAX_FRAME)).await
            .map_err(|_| FileError::Disconnected)??;
        if !allowed {
            return refuse(&mut send, &mut recv, FileError::Disabled).await;
        }
        let mut job = Job::start(self, device_id, safe_name(&offer.name), offer.size, true);
        let cancel = job.cancel.clone();
        let result = tokio::select! {
            r = receive_file(&mut send, &mut recv, &self.dir, &mut job) => r,
            _ = cancel.notified() => Err(FileError::Cancelled),
        };
        job.finish(result.clone().map(Some));
        match result {
            Ok(_) => {
                write_frame(&mut send, &Reply::Done, MAX_FRAME).await?;
                let _ = send.finish();
                Ok(())
            }
            Err(e) => refuse(&mut send, &mut recv, e).await,
        }
    }
}

async fn refuse(send: &mut SendStream, recv: &mut RecvStream, error: FileError) -> Result<()> {
    // A resposta vai antes do `stop`, para quem envia saber o motivo.
    write_frame(send, &Reply::Failed(error), MAX_FRAME).await?;
    let _ = send.finish();
    let _ = recv.stop(CODE_FAILED.into());
    Ok(())
}

async fn send_file(send: &mut SendStream, recv: &mut RecvStream, mut file: File, job: &mut Job<'_>) -> std::result::Result<(), FileError> {
    let offer = Offer { name: job.transfer.name.clone(), size: job.transfer.size };
    write_frame(send, &offer, MAX_FRAME).await.map_err(|_| FileError::Disconnected)?;
    match reply(recv).await? {
        Reply::Accepted => {}
        Reply::Failed(e) => return Err(e),
        Reply::Done => return Err(FileError::Disconnected),
    }
    let mut buffer = vec![0; BUFFER];
    let mut left = offer.size;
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
        Reply::Accepted => Err(FileError::Disconnected),
    }
}

async fn reply(recv: &mut RecvStream) -> std::result::Result<Reply, FileError> {
    match timeout(REPLY_TIMEOUT, read_frame(recv, MAX_FRAME)).await {
        Ok(Ok(reply)) => Ok(reply),
        _ => Err(FileError::Disconnected),
    }
}

async fn receive_file(send: &mut SendStream, recv: &mut RecvStream, dir: &Path, job: &mut Job<'_>) -> std::result::Result<PathBuf, FileError> {
    let storage = |e: io::Error| {
        tracing::warn!("não foi possível gravar o arquivo recebido: {e}");
        FileError::Storage
    };
    tokio::fs::create_dir_all(dir).await.map_err(storage)?;
    let part = PartFile(dir.join(format!(".syno-{}.part", job.transfer.id)));
    let mut file = File::create_new(&part.0).await.map_err(storage)?;
    write_frame(send, &Reply::Accepted, MAX_FRAME).await.map_err(|_| FileError::Disconnected)?;

    let mut buffer = vec![0; BUFFER];
    let mut left = job.transfer.size;
    while left > 0 {
        let want = buffer.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        let n = match recv.read(&mut buffer[..want]).await {
            Ok(Some(n)) => n,
            Err(ReadError::Reset(code)) if code == CODE_CANCELLED.into() => return Err(FileError::Cancelled),
            Err(ReadError::Reset(_)) => return Err(FileError::Changed),
            Ok(None) | Err(_) => return Err(FileError::Disconnected),
        };
        file.write_all(&buffer[..n]).await.map_err(storage)?;
        left -= n as u64;
        job.advance(n);
    }
    file.flush().await.map_err(storage)?;
    drop(file);
    let path = reserve(dir, &job.transfer.name).map_err(storage)?;
    if let Err(e) = tokio::fs::rename(&part.0, &path).await {
        let _ = std::fs::remove_file(&path);
        return Err(storage(e));
    }
    Ok(path)
}

/// Apaga o arquivo parcial se o recebimento não terminar.
struct PartFile(PathBuf);

impl Drop for PartFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Cria um arquivo vazio com um nome livre, sem nunca sobrescrever outro.
fn reserve(dir: &Path, name: &str) -> io::Result<PathBuf> {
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

fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 && name.len() - dot <= 16 => name.split_at(dot),
        _ => (name, ""),
    }
}

/// O nome vem do outro lado: vira um nome simples, válido em qualquer sistema.
fn safe_name(name: &str) -> String {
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
struct Job<'a> {
    owner: &'a FileTransfers,
    transfer: Transfer,
    cancel: Arc<Notify>,
    reported: Instant,
}

impl<'a> Job<'a> {
    fn start(owner: &'a FileTransfers, device_id: Uuid, name: String, size: u64, incoming: bool) -> Self {
        let transfer = Transfer { id: Uuid::new_v4(), device_id, name, size, transferred: 0, incoming, state: TransferState::Active };
        let cancel = Arc::new(Notify::new());
        owner.active.lock().unwrap().insert(transfer.id, cancel.clone());
        let job = Self { owner, transfer, cancel, reported: Instant::now() };
        job.report();
        job
    }

    fn advance(&mut self, bytes: usize) {
        self.transfer.transferred += bytes as u64;
        if self.reported.elapsed() >= PROGRESS_INTERVAL {
            self.reported = Instant::now();
            self.report();
        }
    }

    fn finish(mut self, result: std::result::Result<Option<PathBuf>, FileError>) {
        self.transfer.state = match result {
            Ok(path) => TransferState::Done { path },
            Err(e) => TransferState::Failed(e),
        };
        self.report();
    }

    fn report(&self) {
        let _ = self.owner.events.send(CoreEvent::Transfer(self.transfer.clone()));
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
    fn existing_files_are_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let names: Vec<_> = (0..3).map(|_| reserve(dir.path(), "a.txt").unwrap().file_name().unwrap().to_owned()).collect();
        assert_eq!(names, ["a.txt", "a (1).txt", "a (2).txt"]);
    }
}
