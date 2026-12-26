//! Prateleira: itens que ficam guardados em todos os dispositivos com o recurso ligado.
//!
//! Um item nunca muda, só entra ou sai. Por isso, juntar duas prateleiras é somar os
//! itens e descontar os retirados, em qualquer ordem. Quem mudar manda a lista inteira;
//! o conteúdo dos arquivos é pedido depois, um por vez, a quem mandou a lista.

use crate::files::{safe_name, Fetch, Outgoing};
use crate::session::Session;
use crate::storage::Storage;
use crate::{next_answer, CoreEvent, Result, SynoError, TransportManager};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use syno_protocol::{Capability, Message, ShelfContent, ShelfItem};
use tokio::sync::{broadcast, Mutex};
use uuid::Uuid;

const KEY: &[u8] = b"shelf";
const MAX_ITEMS: usize = 100;
const MAX_TEXT: usize = 64 * 1024;
const MAX_FILE: u64 = 200 * 1024 * 1024;
const MAX_TOTAL: u64 = 1024 * 1024 * 1024;
/// Retirados a lembrar, para um dispositivo que estava longe não os trazer de volta.
const MAX_REMOVED: usize = 1_000;
const START_TIMEOUT: Duration = Duration::from_secs(20);

type Removed = (Uuid, DateTime<Utc>);

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct State {
    items: Vec<ShelfItem>,
    removed: Vec<Removed>,
}

/// Item e, se for um arquivo que já chegou, onde ele está.
#[derive(Debug, Clone)]
pub struct ShelfEntry {
    pub item: ShelfItem,
    pub path: Option<PathBuf>,
}

pub(crate) struct Shelf {
    storage: Arc<Storage>,
    dir: PathBuf,
    state: Mutex<State>,
    fetching: std::sync::Mutex<HashSet<Uuid>>,
    /// Um arquivo por vez.
    fetch_turn: Mutex<()>,
}

impl State {
    fn total(&self) -> u64 {
        self.items.iter().map(size).sum()
    }

    /// Devolve se algo mudou.
    fn merge(&mut self, items: Vec<ShelfItem>, removed: Vec<Removed>) -> bool {
        let before = (self.items.len(), self.removed.len());
        let mut gone: HashSet<Uuid> = self.removed.iter().map(|(id, _)| *id).collect();
        for entry in removed.into_iter().take(MAX_REMOVED) {
            if gone.insert(entry.0) {
                self.removed.push(entry);
            }
        }
        let left = self.items.len();
        self.items.retain(|i| !gone.contains(&i.id));
        let mut changed = left != self.items.len() || before.1 != self.removed.len();
        for item in items {
            // Os limites valem também para o que vem de fora; o dobro cobre dois lados cheios.
            let fits = self.items.len() < MAX_ITEMS * 2 && self.total().saturating_add(size(&item)) <= MAX_TOTAL * 2;
            if !fits || gone.contains(&item.id) || self.items.iter().any(|i| i.id == item.id) {
                continue;
            }
            let Some(item) = checked(item) else { continue };
            self.items.push(item);
            changed = true;
        }
        self.tidy();
        changed
    }

    fn tidy(&mut self) {
        self.items.sort_by(|a, b| b.added.cmp(&a.added).then(a.id.cmp(&b.id)));
        self.removed.sort_by_key(|(id, time)| (std::cmp::Reverse(*time), *id));
        self.removed.truncate(MAX_REMOVED);
    }

    /// Há algo aqui que falta nesta lista.
    fn has_news_for(&self, items: &HashSet<Uuid>, removed: &HashSet<Uuid>) -> bool {
        self.items.iter().any(|i| !items.contains(&i.id)) || self.removed.iter().any(|(id, _)| !removed.contains(id))
    }
}

fn size(item: &ShelfItem) -> u64 {
    match &item.content {
        ShelfContent::Text { .. } => 0,
        ShelfContent::File { size, .. } => *size,
    }
}

fn checked(mut item: ShelfItem) -> Option<ShelfItem> {
    item.from = item.from.chars().filter(|c| !c.is_control()).take(64).collect();
    // Uma data no futuro prenderia o item no topo.
    item.added = item.added.min(Utc::now());
    match &mut item.content {
        ShelfContent::Text { text } if text.len() > MAX_TEXT => return None,
        ShelfContent::File { size, .. } if *size > MAX_FILE => return None,
        ShelfContent::Text { .. } => {}
        ShelfContent::File { name, .. } => *name = safe_name(name),
    }
    Some(item)
}

fn full(reason: &str) -> SynoError {
    SynoError::Shelf(reason.into())
}

impl Shelf {
    pub async fn new(storage: Arc<Storage>, dir: PathBuf) -> Result<Self> {
        let state: State = match storage.get(KEY).await? {
            Some(data) => serde_json::from_slice(&data).unwrap_or_else(|e| {
                tracing::warn!("prateleira ilegível, começando outra: {e}");
                State::default()
            }),
            None => State::default(),
        };
        prepare(&dir, &state)?;
        Ok(Self { storage, dir, state: Mutex::new(state), fetching: Default::default(), fetch_turn: Mutex::new(()) })
    }

    fn path(&self, id: Uuid) -> PathBuf {
        self.dir.join(id.to_string())
    }

    async fn save(&self, state: &State) -> Result<()> {
        Ok(self.storage.set(KEY, &serde_json::to_vec(state)?).await?)
    }

    pub async fn entries(&self) -> Vec<ShelfEntry> {
        self.state.lock().await.items.iter().map(|item| {
            let path = self.path(item.id);
            let there = matches!(item.content, ShelfContent::File { .. }) && path.is_file();
            ShelfEntry { item: item.clone(), path: there.then_some(path) }
        }).collect()
    }

    pub async fn add_text(&self, from: String, text: String) -> Result<()> {
        if text.trim().is_empty() {
            return Err(full("não há texto para guardar"));
        }
        if text.len() > MAX_TEXT {
            return Err(full("texto grande demais para a prateleira"));
        }
        let mut state = self.state.lock().await;
        self.insert(&mut state, Uuid::new_v4(), from, ShelfContent::Text { text }).await
    }

    pub async fn add_file(&self, from: String, name: &str, mut file: std::fs::File) -> Result<()> {
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(crate::FileError::NotAFile.into());
        }
        if metadata.len() > MAX_FILE {
            return Err(full("arquivo grande demais: a prateleira guarda até 200 MB cada"));
        }
        {
            let state = self.state.lock().await;
            room(&state, metadata.len())?;
        }
        let id = Uuid::new_v4();
        let path = self.path(id);
        let target = path.clone();
        let copied = tokio::task::spawn_blocking(move || {
            use std::io::Read;
            let mut out = std::fs::File::create_new(&target)?;
            // O arquivo pode crescer enquanto é copiado.
            std::io::copy(&mut (&mut file).take(MAX_FILE), &mut out)
        }).await.map_err(|e| SynoError::Io(std::io::Error::other(e)))?;
        let result = match copied {
            Ok(size) => {
                let mut state = self.state.lock().await;
                match room(&state, size) {
                    Ok(()) => self.insert(&mut state, id, from, ShelfContent::File { name: safe_name(name), size }).await,
                    Err(e) => Err(e),
                }
            }
            Err(e) => Err(e.into()),
        };
        if result.is_err() {
            let _ = std::fs::remove_file(path);
        }
        result
    }

    async fn insert(&self, state: &mut State, id: Uuid, from: String, content: ShelfContent) -> Result<()> {
        room(state, 0)?;
        let mut next = state.clone();
        next.items.push(ShelfItem { id, added: Utc::now(), from, content });
        next.tidy();
        self.save(&next).await?;
        *state = next;
        Ok(())
    }

    pub async fn remove(&self, id: Uuid) -> Result<()> {
        self.merge(Vec::new(), vec![(id, Utc::now())]).await?;
        Ok(())
    }

    async fn merge(&self, items: Vec<ShelfItem>, removed: Vec<Removed>) -> Result<bool> {
        let mut state = self.state.lock().await;
        let mut next = state.clone();
        if !next.merge(items, removed) {
            return Ok(false);
        }
        self.save(&next).await?;
        for old in state.items.iter().filter(|i| !next.items.iter().any(|n| n.id == i.id)) {
            let _ = std::fs::remove_file(self.path(old.id));
        }
        *state = next;
        Ok(true)
    }

    async fn message(&self, answer: bool) -> Message {
        let state = self.state.lock().await.clone();
        Message::ShelfState { items: state.items, removed: state.removed, answer }
    }

    async fn missing(&self) -> Vec<ShelfItem> {
        self.entries().await.into_iter()
            .filter(|e| e.path.is_none() && matches!(e.item.content, ShelfContent::File { .. }))
            .map(|e| e.item)
            .collect()
    }

    /// Guarda o que chegou, se o item ainda estiver na prateleira.
    async fn keep(&self, id: Uuid, received: &Path) -> Result<bool> {
        let state = self.state.lock().await;
        if !state.items.iter().any(|i| i.id == id) {
            let _ = std::fs::remove_file(received);
            return Ok(false);
        }
        std::fs::rename(received, self.path(id))?;
        Ok(true)
    }
}

fn room(state: &State, size: u64) -> Result<()> {
    if state.items.len() >= MAX_ITEMS || state.total() + size > MAX_TOTAL {
        return Err(full("a prateleira está cheia; tire algo dela antes"));
    }
    Ok(())
}

/// Cria a pasta, só para o dono, e apaga o que não é de nenhum item.
fn prepare(dir: &Path, state: &State) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    let known: HashSet<String> = state.items.iter().map(|i| i.id.to_string()).collect();
    for entry in std::fs::read_dir(dir)?.flatten() {
        if !entry.file_name().to_str().is_some_and(|name| known.contains(name)) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(())
}

impl TransportManager {
    pub(crate) fn shelf_changed(&self) {
        let _ = self.events.send(CoreEvent::ShelfChanged);
    }

    /// Manda a lista a um dispositivo; sem o recurso ligado aqui, não faz nada.
    pub(crate) async fn share_shelf(&self, device_id: Uuid) {
        self.send_shelf(device_id, false).await;
    }

    async fn send_shelf(&self, device_id: Uuid, answer: bool) {
        if !self.is_active(device_id, Capability::Shelf).await || !self.capabilities.is_mutual(device_id, Capability::Shelf).await {
            return;
        }
        let Some(session) = self.sessions.get_session(device_id).await else { return };
        if let Err(e) = session.send(self.shelf.message(answer).await).await {
            tracing::debug!("prateleira não enviada a {device_id}: {e}");
        }
    }

    pub(crate) async fn share_shelf_except(&self, except: Option<Uuid>) {
        for device_id in self.sessions.connected_devices().await {
            if Some(device_id) != except {
                self.send_shelf(device_id, false).await;
            }
        }
    }

    pub(crate) async fn receive_shelf(self: Arc<Self>, device_id: Uuid, items: Vec<ShelfItem>, removed: Vec<Removed>, answer: bool) {
        let theirs = (items.iter().map(|i| i.id).collect(), removed.iter().map(|(id, _)| *id).collect());
        let changed = match self.shelf.merge(items, removed).await {
            Ok(changed) => changed,
            Err(e) => return tracing::warn!("prateleira não gravada: {e}"),
        };
        if changed {
            self.shelf_changed();
            self.share_shelf_except(Some(device_id)).await;
        }
        // Uma resposta não pede outra: os dois lados podem ter limites diferentes.
        if !answer && self.shelf.state.lock().await.has_news_for(&theirs.0, &theirs.1) {
            self.send_shelf(device_id, true).await;
        }
        for item in self.shelf.missing().await {
            // Só o que este dispositivo mostrou ter.
            if !theirs.0.contains(&item.id) || !self.shelf.fetching.lock().unwrap().insert(item.id) {
                continue;
            }
            let result = {
                let _turn = self.shelf.fetch_turn.lock().await;
                self.fetch_shelf_file(device_id, &item).await
            };
            self.shelf.fetching.lock().unwrap().remove(&item.id);
            match result {
                Ok(true) => {
                    self.shelf_changed();
                    // Outro dispositivo pode ter pedido este antes de ele chegar aqui.
                    self.share_shelf_except(Some(device_id)).await;
                }
                Ok(false) => {}
                // Fica para a próxima vez que os dois se encontrarem.
                Err(e) => tracing::debug!("arquivo da prateleira não veio: {e}"),
            }
        }
    }

    async fn fetch_shelf_file(&self, device_id: Uuid, item: &ShelfItem) -> Result<bool> {
        // Pode ter saído ou chegado de outro dispositivo enquanto esperava a vez.
        if !self.shelf.missing().await.iter().any(|i| i.id == item.id) {
            return Ok(false);
        }
        let request = Uuid::new_v4();
        let mut events = self.events.subscribe();
        let mut expected = self.files.expect_on_shelf(device_id, request, self.shelf.dir.clone(), size(item));
        let session = self.sessions.get_session(device_id).await.ok_or(SynoError::NotConnected)?;
        session.send(Message::ShelfFileRequest { id: request, item: item.id }).await?;
        let start = async {
            loop {
                tokio::select! {
                    fetch = expected.progress.recv() => return Ok(fetch),
                    answer = next_answer(&mut events, device_id, Capability::Shelf) => match answer? {
                        Message::ShelfFileMissing { id } if id == request => return Ok(None),
                        _ => {}
                    },
                }
            }
        };
        let mut fetch = tokio::time::timeout(START_TIMEOUT, start).await.unwrap_or(Err(SynoError::NotConnected))?;
        loop {
            match fetch {
                Some(Fetch::Started) => fetch = expected.progress.recv().await,
                Some(Fetch::Ended(result)) => return self.shelf.keep(item.id, &result?).await,
                None => return Ok(false),
            }
        }
    }

    /// Sem `async fn`: enviar pode reconectar, o que volta a chamar `handle_message`.
    pub(crate) fn answer_shelf_file(self: Arc<Self>, session: Arc<Session>, id: Uuid, item: Uuid) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        Box::pin(async move {
            let on_shelf = self.shelf.state.lock().await.items.iter().any(|i| i.id == item);
            let file = on_shelf.then(|| std::fs::File::open(self.shelf.path(item)).ok()).flatten();
            let Some(file) = file else {
                let _ = session.send(Message::ShelfFileMissing { id }).await;
                return;
            };
            let outgoing = Outgoing { id, name: item.to_string(), requested: true, folder: None, quiet: true, meter: None };
            if let Err(e) = self.send_file(session.device_id, Capability::Shelf, outgoing, file).await {
                tracing::debug!("arquivo da prateleira não foi: {e}");
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(minutes: i64) -> ShelfItem {
        ShelfItem {
            id: Uuid::new_v4(),
            added: Utc::now() - chrono::Duration::minutes(minutes),
            from: "pc".into(),
            content: ShelfContent::Text { text: "oi".into() },
        }
    }

    #[test]
    fn merging_in_any_order_gives_the_same_shelf() {
        let (a, b, c) = (text(3), text(2), text(1));
        let removal = (a.id, Utc::now());
        let mut one = State::default();
        assert!(one.merge(vec![a.clone(), b.clone()], vec![]));
        assert!(one.merge(vec![c.clone()], vec![removal]));
        let mut other = State::default();
        assert!(other.merge(vec![], vec![removal]));
        assert!(other.merge(vec![c.clone(), a.clone(), b.clone()], vec![]));
        assert_eq!(one.items, other.items);
        assert_eq!(one.items, [c, b]);
        assert!(!one.merge(vec![a], vec![removal]), "o retirado não volta");
    }

    #[test]
    fn items_from_outside_are_checked() {
        let mut state = State::default();
        let file = |name: &str, size| ShelfItem { content: ShelfContent::File { name: name.into(), size }, ..text(1) };
        let big = ShelfItem { content: ShelfContent::Text { text: "a".repeat(MAX_TEXT + 1) }, ..text(1) };
        assert!(!state.merge(vec![big, file("a", MAX_FILE + 1), file("b", u64::MAX)], vec![]));
        assert!(state.merge(vec![file("../../.bashrc", 1), text(-60)], vec![]));
        assert!(state.items.iter().all(|i| i.added <= Utc::now()));
        assert!(state.items.iter().any(|i| matches!(&i.content, ShelfContent::File { name, .. } if name == ".bashrc")));
        state.merge((0..500).map(|_| text(1)).collect(), vec![]);
        assert_eq!(state.items.len(), MAX_ITEMS * 2);
    }
}
