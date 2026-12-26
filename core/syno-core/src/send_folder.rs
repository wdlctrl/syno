//! Envio de uma pasta inteira: refaz as subpastas do outro lado e manda um arquivo por vez.
//!
//! O que já está lá com o mesmo nome e tamanho não vai de novo: repetir um envio
//! interrompido continua de onde parou.

use crate::files::{is_part, safe_name, Meter, Outgoing};
use crate::{FileError, Result, SynoCore, SynoError, Transfer, TransferState};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use syno_protocol::{Capability, FileAccessError, FileListing};
use tokio::time::Instant;
use uuid::Uuid;

const TICK: Duration = Duration::from_millis(150);
const RETRY_INTERVAL: Duration = Duration::from_secs(1);
/// Falhas seguidas de gravação que indicam um problema geral, como falta de espaço.
const MAX_STORAGE_FAILURES: usize = 3;

/// Como terminou o envio de uma pasta.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderSent {
    pub name: String,
    pub sent: usize,
    /// Já estavam do outro lado.
    pub skipped: usize,
    /// O que não foi, com o motivo.
    pub failed: Vec<String>,
}

/// Uma pasta local e o que há direto nela.
struct Folder {
    /// Caminho do outro lado, a partir da pasta de destino.
    parent: String,
    name: String,
    files: Vec<(PathBuf, u64)>,
}

impl Folder {
    fn path(&self) -> String {
        join(&self.parent, &self.name)
    }
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() { name.into() } else { format!("{parent}/{name}") }
}

fn name_of(path: &Path) -> String {
    safe_name(&path.file_name().unwrap_or_default().to_string_lossy())
}

/// As pastas vêm antes das que estão dentro delas. Atalhos ficam de fora: podem dar voltas.
fn plan(source: &Path, destination: &str, failed: &mut Vec<String>) -> Vec<Folder> {
    let mut folders = Vec::new();
    let mut pending = vec![(source.to_path_buf(), destination.to_string())];
    while let Some((dir, parent)) = pending.pop() {
        let mut folder = Folder { parent, name: name_of(&dir), files: Vec::new() };
        let inside = folder.path();
        match std::fs::read_dir(&dir) {
            Ok(entries) => for entry in entries.flatten() {
                let Ok(metadata) = entry.metadata() else { continue };
                if metadata.is_dir() {
                    pending.push((entry.path(), inside.clone()));
                } else if metadata.is_file() && !entry.file_name().to_str().is_some_and(is_part) {
                    folder.files.push((entry.path(), metadata.len()));
                }
            },
            Err(e) => failed.push(format!("{}: {e}", folder.name)),
        }
        folder.files.sort();
        folders.push(folder);
    }
    folders
}

/// Não adianta seguir com os outros arquivos.
fn is_final(e: &SynoError) -> bool {
    is_offline(e)
        || matches!(e, SynoError::File(FileError::Disconnected | FileError::Cancelled | FileError::Disabled))
        || matches!(e, SynoError::NotPaired | SynoError::PermissionDenied(_) | SynoError::FileAccess(FileAccessError::NoAccess))
}

fn is_offline(e: &SynoError) -> bool {
    matches!(e, SynoError::NotConnected | SynoError::Transport(_) | SynoError::Session(_))
}

impl SynoCore {
    /// Envia `source` com tudo o que há dentro, para `destination` no outro dispositivo.
    /// O andamento do conjunto sai em `CoreEvent::Transfer`, como se fosse um arquivo só.
    pub async fn send_folder(&self, device_id: Uuid, destination: &str, source: PathBuf) -> Result<FolderSent> {
        if !self.list_files(device_id, destination).await?.can_create {
            return Err(SynoError::Folder("atualize o syno no telefone para enviar pastas".into()));
        }
        let mut done = FolderSent { name: name_of(&source), ..Default::default() };
        let to = destination.to_string();
        let (folders, failed) = tokio::task::spawn_blocking(move || {
            let mut failed = Vec::new();
            (plan(&source, &to, &mut failed), failed)
        }).await.map_err(|e| SynoError::Folder(e.to_string()))?;
        done.failed = failed;

        let mut job = self.files.track(Transfer {
            id: Uuid::new_v4(),
            device_id,
            name: done.name.clone(),
            size: folders.iter().flat_map(|f| &f.files).map(|(_, size)| size).sum(),
            transferred: 0,
            incoming: false,
            requested: false,
            state: TransferState::Active,
        });
        let result = self.send_folders(device_id, folders, &mut job, &mut done).await;
        job.transfer.name = done.name.clone();
        job.finish(match &result {
            Ok(()) => Ok(None),
            Err(SynoError::File(e)) => Err(e.clone()),
            Err(_) => Err(FileError::Disconnected),
        });
        result.map(|()| done)
    }

    async fn send_folders(&self, device_id: Uuid, folders: Vec<Folder>, job: &mut crate::files::Job<'_>, done: &mut FolderSent) -> Result<()> {
        let total: usize = folders.iter().map(|f| f.files.len()).sum();
        let title = done.name.clone();
        let (mut count, mut passed, mut storage_failures) = (0, 0, 0);
        let mut missing = HashSet::new();
        for folder in folders {
            let path = folder.path();
            let there = if missing.contains(&folder.parent) {
                Err(SynoError::FileAccess(FileAccessError::NotFound))
            } else {
                self.open_folder(device_id, &folder, job).await
            };
            let there = match there {
                Ok(listing) => listing,
                Err(e) if is_final(&e) => return Err(e),
                Err(e) => {
                    if !missing.contains(&folder.parent) {
                        done.failed.push(format!("{path}: {e}"));
                    }
                    missing.insert(path);
                    count += folder.files.len();
                    passed += folder.files.iter().map(|(_, size)| size).sum::<u64>();
                    continue;
                }
            };
            let there: HashSet<_> = there.entries.into_iter().filter(|e| !e.is_dir).map(|e| (e.name, e.size)).collect();
            for (file, size) in folder.files {
                count += 1;
                job.transfer.name = format!("{title}, {count} de {total}");
                let name = name_of(&file);
                if there.contains(&(name.clone(), size)) {
                    done.skipped += 1;
                } else {
                    match self.send_one(device_id, &path, &name, &file, passed, job).await {
                        Ok(()) => {
                            done.sent += 1;
                            storage_failures = 0;
                        }
                        Err(e) if is_final(&e) => return Err(e),
                        Err(e) => {
                            storage_failures = if matches!(e, SynoError::File(FileError::Storage)) { storage_failures + 1 } else { 0 };
                            if storage_failures == MAX_STORAGE_FAILURES {
                                return Err(e);
                            }
                            done.failed.push(format!("{path}/{name}: {e}"));
                        }
                    }
                }
                passed += size;
                job.show(passed, false);
            }
        }
        Ok(())
    }

    /// Cria a pasta, se faltar, e diz o que já há nela.
    async fn open_folder(&self, device_id: Uuid, folder: &Folder, job: &mut crate::files::Job<'_>) -> Result<FileListing> {
        let created = self.patiently(job, || self.create_folder(device_id, &folder.parent, &folder.name)).await;
        match created {
            Ok(()) | Err(SynoError::FileAccess(FileAccessError::Exists)) => {}
            Err(e) => return Err(e),
        }
        let path = folder.path();
        self.patiently(job, || self.list_files(device_id, &path)).await
    }

    async fn send_one(&self, device_id: Uuid, folder: &str, name: &str, file: &Path, passed: u64, job: &mut crate::files::Job<'_>) -> Result<()> {
        let deadline = Instant::now() + self.files.resume_window();
        let mut cancelled = false;
        loop {
            let (id, meter) = (Uuid::new_v4(), Arc::new(Meter::default()));
            let outgoing = Outgoing { id, name: name.into(), requested: false, folder: Some(folder.into()), quiet: true, meter: Some(meter.clone()) };
            let sending = self.transport.send_file(device_id, Capability::FileManager, outgoing, std::fs::File::open(file)?);
            tokio::pin!(sending);
            let result = loop {
                tokio::select! {
                    r = &mut sending => break r,
                    _ = job.cancel.notified() => cancelled = true,
                    _ = tokio::time::sleep(TICK) => job.show(passed + meter.moved(), meter.waiting()),
                }
                // Repetido a cada volta: o envio pode ainda nem ter começado.
                if cancelled {
                    self.files.cancel(id);
                }
            };
            match result {
                _ if cancelled => return Err(FileError::Cancelled.into()),
                Err(e) if is_offline(&e) && Instant::now() < deadline => job.show(passed, true),
                result => return result,
            }
            self.pause(job).await?;
        }
    }

    /// Uma queda rápida do Wi-Fi não pode derrubar um envio longo.
    async fn patiently<T, F: std::future::Future<Output = Result<T>>>(&self, job: &mut crate::files::Job<'_>, action: impl Fn() -> F) -> Result<T> {
        let deadline = Instant::now() + self.files.resume_window();
        loop {
            match action().await {
                Err(e) if is_offline(&e) && Instant::now() < deadline => {
                    job.show(job.transfer.transferred, true);
                    self.pause(job).await?;
                }
                result => return result,
            }
        }
    }

    async fn pause(&self, job: &crate::files::Job<'_>) -> Result<()> {
        tokio::select! {
            _ = tokio::time::sleep(RETRY_INTERVAL) => Ok(()),
            _ = job.cancel.notified() => Err(FileError::Cancelled.into()),
        }
    }
}
