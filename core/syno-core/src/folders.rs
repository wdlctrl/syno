//! Pastas sincronizadas, por enquanto em um sentido: do outro dispositivo para este.
//!
//! A cada rodada, lista a pasta de lá, compara com o que já veio e busca só a diferença.
//! O que muda ou some lá não é apagado aqui: a versão antiga vai para `.syno/lixeira`.
//! O que foi mexido aqui nunca é trocado: fica ao lado, com outro nome.
//!
//! Só usa o que `FileManager` já oferece, então vale também para versões antigas do outro lado.

use crate::storage::Storage;
use crate::{files, CoreEvent, FileError, Result, SynoCore, SynoError};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use syno_protocol::{FileAccessError, FileEntry};
use uuid::Uuid;

/// Existe em toda pasta sincronizada. Sem ela, o disco pode não estar montado.
const OWN_DIR: &str = ".syno";
const TRASH: &str = "lixeira";
const INCOMING: &str = "chegando";
const TRASH_DAYS: i64 = 30;
const MAX_DEPTH: usize = 32;
/// Gravar a lista a cada arquivo seria lento; o que se perder é reconhecido na próxima rodada.
const SAVE_EVERY: usize = 50;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(300);
/// Alguns sistemas de arquivos só guardam segundos pares.
const SAME_TIME: i64 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncedFolder {
    pub id: Uuid,
    pub device_id: Uuid,
    /// Relativo à raiz do outro dispositivo.
    pub remote: String,
    pub local: PathBuf,
    pub last_sync: Option<DateTime<Utc>>,
    /// Por que a última rodada falhou, ou o que ficou de fora dela.
    pub problem: Option<String>,
    #[serde(default)]
    pub files: usize,
    /// Arquivos já vistos e o total desta rodada; vazio se está parada.
    #[serde(default)]
    pub progress: Option<(usize, usize)>,
}

/// Como um arquivo estava quando veio, nos dois lados.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Known {
    size: u64,
    modified: Option<DateTime<Utc>>,
    local: Stamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Stamp {
    size: u64,
    modified: Option<DateTime<Utc>>,
}

type KnownFiles = BTreeMap<String, Known>;

pub(crate) struct Folders {
    storage: Arc<Storage>,
    running: Mutex<HashMap<Uuid, (usize, usize)>>,
}

/// Enquanto existir, a pasta está sendo sincronizada.
struct Turn<'a>(&'a Folders, Uuid);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.running.lock().unwrap().remove(&self.1);
    }
}

fn folder_key(id: Uuid) -> Vec<u8> {
    format!("folder:{id}").into_bytes()
}

fn known_key(id: Uuid) -> Vec<u8> {
    format!("folder-known:{id}").into_bytes()
}

impl Folders {
    pub(crate) fn new(storage: Arc<Storage>) -> Self {
        Self { storage, running: Mutex::default() }
    }

    async fn list(&self) -> Result<Vec<SyncedFolder>> {
        let mut folders = Vec::new();
        for (_, data) in self.storage.list_prefix(b"folder:").await? {
            let mut folder: SyncedFolder = serde_json::from_slice(&data)?;
            folder.progress = self.running.lock().unwrap().get(&folder.id).copied();
            folders.push(folder);
        }
        folders.sort_by(|a, b| a.remote.cmp(&b.remote));
        Ok(folders)
    }

    async fn get(&self, id: Uuid) -> Result<Option<SyncedFolder>> {
        Ok(self.storage.get(&folder_key(id)).await?.map(|data| serde_json::from_slice(&data)).transpose()?)
    }

    async fn save(&self, folder: &SyncedFolder) -> Result<()> {
        Ok(self.storage.set(&folder_key(folder.id), &serde_json::to_vec(folder)?).await?)
    }

    async fn known(&self, id: Uuid) -> Result<KnownFiles> {
        Ok(self.storage.get(&known_key(id)).await?.map(|data| serde_json::from_slice(&data)).transpose()?.unwrap_or_default())
    }

    async fn save_known(&self, id: Uuid, known: &KnownFiles) -> Result<()> {
        // Pode ter sido removida no meio da rodada.
        if self.get(id).await?.is_some() {
            self.storage.set(&known_key(id), &serde_json::to_vec(known)?).await?;
        }
        Ok(())
    }

    async fn remove(&self, id: Uuid) -> Result<()> {
        self.storage.delete(&folder_key(id)).await?;
        self.storage.delete(&known_key(id)).await?;
        Ok(())
    }

    pub(crate) async fn forget_device(&self, device_id: Uuid) -> Result<()> {
        for folder in self.list().await?.iter().filter(|f| f.device_id == device_id) {
            self.remove(folder.id).await?;
        }
        Ok(())
    }

    /// Nulo se ela já está sendo sincronizada.
    fn start(&self, id: Uuid) -> Option<Turn<'_>> {
        let mut running = self.running.lock().unwrap();
        if running.contains_key(&id) {
            return None;
        }
        running.insert(id, (0, 0));
        Some(Turn(self, id))
    }
}

impl SynoCore {
    pub async fn synced_folders(&self) -> Result<Vec<SyncedFolder>> {
        self.folders.list().await
    }

    /// Passa a trazer para `local` o que estiver em `remote`. Não começa sozinha.
    pub async fn add_synced_folder(&self, device_id: Uuid, remote: &str, local: &Path) -> Result<SyncedFolder> {
        if remote.is_empty() {
            return Err(problem("abra a pasta do telefone que você quer sincronizar"));
        }
        let local = local.canonicalize()?;
        if let Some(other) = self.folders.list().await?.iter().find(|f| f.local.starts_with(&local) || local.starts_with(&f.local)) {
            return Err(problem(format!("essa pasta do PC já recebe {}; escolha outra", other.remote)));
        }
        std::fs::create_dir_all(local.join(OWN_DIR))?;
        let folder = SyncedFolder {
            id: Uuid::new_v4(), device_id, remote: remote.into(), local,
            last_sync: None, problem: None, files: 0, progress: None,
        };
        self.folders.save(&folder).await?;
        self.folders_changed();
        Ok(folder)
    }

    /// Para de sincronizar; os arquivos ficam onde estão.
    pub async fn remove_synced_folder(&self, id: Uuid) -> Result<()> {
        self.folders.remove(id).await?;
        self.folders_changed();
        Ok(())
    }

    /// Sincroniza as pastas do dispositivo, uma por vez. O resultado de cada uma fica nela.
    pub async fn sync_folders(&self, device_id: Uuid) -> Result<()> {
        for folder in self.folders.list().await?.into_iter().filter(|f| f.device_id == device_id) {
            if let Err(e) = self.sync_folder(folder.id).await {
                tracing::debug!("{} não sincronizada: {e}", folder.remote);
            }
        }
        Ok(())
    }

    /// Faz uma rodada. Não faz nada se já houver uma em andamento.
    pub async fn sync_folder(&self, id: Uuid) -> Result<()> {
        let Some(folder) = self.folders.get(id).await? else { return Ok(()) };
        let Some(turn) = self.folders.start(id) else { return Ok(()) };
        self.folders_changed();
        let mut known = self.folders.known(id).await?;
        let result = self.sync_once(&folder, &mut known).await;
        let saved = self.folders.save_known(id, &known).await;
        if let Some(mut folder) = self.folders.get(id).await? {
            folder.files = known.len();
            match &result {
                Ok(left_out) => {
                    folder.last_sync = Some(Utc::now());
                    folder.problem = left_out.clone();
                }
                // Longe não é um problema: continua quando ele voltar.
                Err(e) if is_connection(e) => {}
                Err(SynoError::PermissionDenied(reason)) => folder.problem = Some(reason.clone()),
                Err(e) => folder.problem = Some(e.to_string()),
            }
            self.folders.save(&folder).await?;
        }
        drop(turn);
        self.folders_changed();
        saved?;
        result.map(|_| ())
    }

    fn folders_changed(&self) {
        let _ = self.events.send(CoreEvent::FoldersChanged);
    }

    /// Devolve o que ficou de fora, se algo ficou.
    async fn sync_once(&self, folder: &SyncedFolder, known: &mut KnownFiles) -> Result<Option<String>> {
        let own = folder.local.join(OWN_DIR);
        if !own.is_dir() {
            return Err(problem("a pasta do PC não está disponível; veja se o disco está montado"));
        }
        let incoming = own.join(INCOMING);
        // Sobra de uma rodada interrompida.
        if incoming.exists() {
            std::fs::remove_dir_all(&incoming)?;
        }
        empty_old_trash(&own.join(TRASH), Utc::now().date_naive());

        let Remote { files, mut left_out } = self.walk(folder).await?;
        let trash = own.join(TRASH).join(Utc::now().format("%Y-%m-%d %H-%M-%S").to_string());
        // Só uma lista completa prova que um arquivo sumiu.
        if left_out.is_none() {
            let gone: Vec<_> = known.keys().filter(|path| !files.contains_key(*path)).cloned().collect();
            if !gone.is_empty() && files.is_empty() {
                return Err(problem("a pasta do telefone ficou vazia; por segurança, nada saiu do PC"));
            }
            for path in gone {
                if matches!(stamp(&folder.local.join(&path)), Ok(Some(here)) if here == known[&path].local) {
                    move_to_trash(&folder.local, &path, &trash)?;
                    remove_empty_parents(&folder.local, &path);
                }
                known.remove(&path);
            }
        }

        let total = files.len();
        let (mut fetched, mut reported) = (0, None::<Instant>);
        for (done, (path, entry)) in files.into_iter().enumerate() {
            if reported.is_none_or(|at| at.elapsed() >= PROGRESS_INTERVAL) {
                reported = Some(Instant::now());
                if let Some(progress) = self.folders.running.lock().unwrap().get_mut(&folder.id) {
                    *progress = (done, total);
                }
                self.folders_changed();
            }
            let target = folder.local.join(&path);
            let here = match stamp(&target) {
                Ok(here) => here,
                Err(e) => {
                    left_out.get_or_insert(format!("{path}: {e}"));
                    continue;
                }
            };
            let same_there = known.get(&path).is_some_and(|k| k.size == entry.size && k.modified == entry.modified);
            if let Some(here) = &here {
                if same_there {
                    continue;
                }
                // Já estava aqui, trazido por outro programa ou por uma rodada interrompida.
                if !known.contains_key(&path) && same_file(here, &entry) {
                    known.insert(path, Known { size: entry.size, modified: entry.modified, local: here.clone() });
                    continue;
                }
            }
            if self.folders.get(folder.id).await?.is_none() {
                return Ok(None);
            }
            let arrived = match self.fetch_into(folder, &path, &incoming).await {
                Ok(arrived) => arrived,
                Err(e) if is_about_one_file(&e) => {
                    left_out.get_or_insert(format!("{path}: {e}"));
                    continue;
                }
                Err(SynoError::File(FileError::Storage)) => return Err(problem("não foi possível gravar no PC; veja o espaço livre")),
                Err(e) => return Err(e),
            };
            if let Some(modified) = entry.modified {
                std::fs::File::options().write(true).open(&arrived)?.set_modified(modified.into())?;
            }
            // Relê: pode ter mudado enquanto o arquivo vinha.
            match place(folder, &path, &arrived, known.get(&path), &trash) {
                Ok(local) => known.insert(path, Known { size: entry.size, modified: entry.modified, local }),
                Err(e) => {
                    let _ = std::fs::remove_file(&arrived);
                    left_out.get_or_insert(format!("{path}: {e}"));
                    continue;
                }
            };
            fetched += 1;
            if fetched % SAVE_EVERY == 0 {
                self.folders.save_known(folder.id, known).await?;
            }
        }
        let _ = std::fs::remove_dir(&incoming);
        Ok(left_out)
    }

    async fn fetch_into(&self, folder: &SyncedFolder, path: &str, dir: &Path) -> Result<PathBuf> {
        let id = Uuid::new_v4();
        let expected = self.files.expect_in_folder(folder.device_id, id, dir.into());
        self.fetch_file(folder.device_id, id, format!("{}/{path}", folder.remote), true, expected).await
    }

    async fn walk(&self, folder: &SyncedFolder) -> Result<Remote> {
        let mut remote = Remote::default();
        let mut pending = vec![(String::new(), 0)];
        while let Some((dir, depth)) = pending.pop() {
            let full = if dir.is_empty() { folder.remote.clone() } else { format!("{}/{dir}", folder.remote) };
            let listing = match self.list_files(folder.device_id, &full).await {
                Ok(listing) => listing,
                Err(SynoError::FileAccess(FileAccessError::NotFound)) if dir.is_empty() => {
                    return Err(problem("a pasta não existe mais no telefone; nada saiu do PC"));
                }
                Err(e @ SynoError::FileAccess(_)) if !dir.is_empty() => {
                    remote.left_out.get_or_insert(format!("{dir}: {e}"));
                    continue;
                }
                Err(e) => return Err(e),
            };
            if listing.truncated {
                remote.left_out.get_or_insert(format!("{full} tem itens demais; só os primeiros {} vieram", listing.entries.len()));
            }
            for entry in listing.entries {
                if is_ignored(&entry.name) {
                    continue;
                }
                let path = if dir.is_empty() { entry.name.clone() } else { format!("{dir}/{}", entry.name) };
                if !is_plain_name(&entry.name) || (entry.is_dir && depth >= MAX_DEPTH) {
                    remote.left_out.get_or_insert(format!("{path}: não dá para guardar com esse nome ou nessa profundidade"));
                } else if entry.is_dir {
                    pending.push((path, depth + 1));
                } else {
                    remote.files.insert(path, entry);
                }
            }
        }
        Ok(remote)
    }
}

#[derive(Default)]
struct Remote {
    files: BTreeMap<String, FileEntry>,
    /// O primeiro motivo de a lista não estar completa.
    left_out: Option<String>,
}

fn problem(text: impl Into<String>) -> SynoError {
    SynoError::Folder(text.into())
}

fn is_connection(e: &SynoError) -> bool {
    matches!(e, SynoError::NotConnected | SynoError::Transport(_) | SynoError::Session(_) | SynoError::File(FileError::Disconnected | FileError::Cancelled))
}

fn is_about_one_file(e: &SynoError) -> bool {
    matches!(e, SynoError::FileAccess(FileAccessError::NotFound | FileAccessError::Denied | FileAccessError::Failed) | SynoError::File(FileError::Changed | FileError::NotAFile))
}

/// O nome vem de fora e vira parte de um caminho daqui.
fn is_plain_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!((parts.next(), parts.next()), (Some(std::path::Component::Normal(only)), None) if only == name)
        && !name.contains(['\0', '\n'])
}

/// Coisas do próprio Android, do Syncthing e do syno.
fn is_ignored(name: &str) -> bool {
    matches!(name, OWN_DIR | ".stfolder" | ".stversions" | ".thumbnails")
        || [".trashed-", ".pending-", ".syncthing."].iter().any(|prefix| name.starts_with(prefix))
}

/// Nulo se não existe; falha se há outra coisa no lugar.
fn stamp(path: &Path) -> io::Result<Option<Stamp>> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(Some(Stamp { size: m.len(), modified: m.modified().ok().map(Into::into) })),
        Ok(_) => Err(io::Error::other("no PC há uma pasta ou um atalho com esse nome")),
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(e),
    }
}

fn same_file(here: &Stamp, there: &FileEntry) -> bool {
    here.size == there.size
        && matches!((here.modified, there.modified), (Some(a), Some(b)) if (a - b).num_seconds().abs() <= SAME_TIME)
}

/// Põe o arquivo que chegou no lugar, guardando antes o que houver lá.
fn place(folder: &SyncedFolder, path: &str, arrived: &Path, known: Option<&Known>, trash: &Path) -> io::Result<Stamp> {
    let target = folder.local.join(path);
    match (stamp(&target)?, known) {
        (Some(here), Some(known)) if here == known.local => move_to_trash(&folder.local, path, trash)?,
        // Mexido aqui: as duas versões ficam.
        (Some(_), _) => keep_beside(&target)?,
        (None, _) => {}
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(arrived, &target)?;
    stamp(&target)?.ok_or_else(|| io::ErrorKind::NotFound.into())
}

fn move_to_trash(root: &Path, path: &str, trash: &Path) -> io::Result<()> {
    let target = trash.join(path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if target.exists() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    std::fs::rename(root.join(path), target)
}

fn keep_beside(path: &Path) -> io::Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (stem, extension) = files::split_extension(&name);
    let free = files::reserve(path.parent().unwrap_or(path), &format!("{stem} (versão do PC){extension}"))?;
    std::fs::rename(path, free)
}

fn remove_empty_parents(root: &Path, path: &str) {
    for parent in Path::new(path).ancestors().skip(1).filter(|p| !p.as_os_str().is_empty()) {
        // Falha se ainda houver algo dentro.
        if std::fs::remove_dir(root.join(parent)).is_err() {
            break;
        }
    }
}

/// Cada rodada tem a própria pasta, com a data no começo do nome.
fn empty_old_trash(trash: &Path, today: NaiveDate) {
    for entry in std::fs::read_dir(trash).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let day = name.to_str().and_then(|n| n.get(..10)).and_then(|n| n.parse::<NaiveDate>().ok());
        if day.is_some_and(|day| (today - day).num_days() > TRASH_DAYS) {
            if let Err(e) = std::fs::remove_dir_all(entry.path()) {
                tracing::warn!("lixeira antiga não foi apagada: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_become_paths() {
        for name in ["a.txt", ".oculto", "férias 1.", "a:b", "..."] {
            assert!(is_plain_name(name), "{name}");
        }
        for name in ["", ".", "..", "/etc", "a/b", "../a", "a/", "a\0b"] {
            assert!(!is_plain_name(name), "{name:?}");
        }
    }

    #[test]
    fn only_old_trash_is_emptied() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["2026-11-01 10-00-00", "2026-12-20 10-00-00", "outra coisa"] {
            std::fs::create_dir_all(dir.path().join(name).join("a")).unwrap();
        }
        empty_old_trash(dir.path(), "2026-12-23".parse().unwrap());
        let mut left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["2026-12-20 10-00-00", "outra coisa"]);
    }
}
