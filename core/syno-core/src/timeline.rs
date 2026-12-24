//! O que aconteceu com os dispositivos, guardado entre uma abertura e outra.
//! Nomes de arquivos entram; o texto copiado, não.

use crate::storage::{Storage, StorageError};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::{Mutex, MutexGuard};
use uuid::Uuid;

const KEY: &[u8] = b"timeline";
const LIMIT: usize = 300;
/// Uma queda mais curta que isto não vira duas linhas.
const BRIEF_DROP: Duration = Duration::minutes(2);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Activity {
    Connected,
    Disconnected,
    TextSent,
    TextReceived,
    ImageSent,
    ImageReceived,
    FileSent { name: String },
    FileReceived { name: String, folder: Option<String> },
    FileFailed { name: String, incoming: bool, error: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEntry {
    pub device_id: Uuid,
    pub time: DateTime<Utc>,
    #[serde(flatten)]
    pub activity: Activity,
}

/// Do mais novo para o mais antigo.
pub(crate) struct Timeline {
    storage: Arc<Storage>,
    entries: Mutex<VecDeque<TimelineEntry>>,
}

impl Timeline {
    pub async fn new(storage: Arc<Storage>) -> Result<Self, StorageError> {
        let entries = match storage.get(KEY).await? {
            Some(data) => serde_json::from_slice(&data).unwrap_or_else(|e| {
                tracing::warn!("linha do tempo ilegível, começando outra: {e}");
                VecDeque::new()
            }),
            None => VecDeque::new(),
        };
        Ok(Self { storage, entries: Mutex::new(entries) })
    }

    pub async fn lock(&self) -> TimelineGuard<'_> {
        TimelineGuard { storage: &self.storage, entries: self.entries.lock().await }
    }
}

pub(crate) struct TimelineGuard<'a> {
    storage: &'a Storage,
    entries: MutexGuard<'a, VecDeque<TimelineEntry>>,
}

impl TimelineGuard<'_> {
    pub fn list(&self) -> Vec<TimelineEntry> {
        self.entries.iter().cloned().collect()
    }

    pub async fn record(mut self, device_id: Uuid, activity: Activity, time: DateTime<Utc>) -> Result<(), StorageError> {
        add(&mut self.entries, TimelineEntry { device_id, time, activity });
        self.save().await
    }

    pub async fn forget(mut self, device_id: Uuid) -> Result<(), StorageError> {
        self.entries.retain(|e| e.device_id != device_id);
        self.save().await
    }

    pub async fn clear(mut self) -> Result<(), StorageError> {
        self.entries.clear();
        self.save().await
    }

    async fn save(&self) -> Result<(), StorageError> {
        let data = serde_json::to_vec(&*self.entries).expect("a linha do tempo sempre vira JSON");
        self.storage.set(KEY, &data).await
    }
}

fn add(entries: &mut VecDeque<TimelineEntry>, entry: TimelineEntry) {
    if entry.activity == Activity::Connected {
        let last = entries.iter().position(|e| e.device_id == entry.device_id);
        if let Some(i) = last.filter(|&i| entries[i].activity == Activity::Disconnected && entry.time - entries[i].time < BRIEF_DROP) {
            entries.remove(i);
            return;
        }
    }
    entries.push_front(entry);
    entries.truncate(LIMIT);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(device_id: Uuid, activity: Activity, seconds: i64) -> TimelineEntry {
        TimelineEntry { device_id, activity, time: DateTime::from_timestamp(seconds, 0).unwrap() }
    }

    #[test]
    fn brief_drops_leave_no_trace() {
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let mut entries = VecDeque::new();
        add(&mut entries, entry(a, Activity::Connected, 0));
        add(&mut entries, entry(a, Activity::Disconnected, 1000));
        add(&mut entries, entry(b, Activity::Connected, 1010));
        assert_eq!(entries.len(), 3);
        add(&mut entries, entry(a, Activity::Connected, 1060));
        assert_eq!(entries, [entry(b, Activity::Connected, 1010), entry(a, Activity::Connected, 0)]);

        add(&mut entries, entry(a, Activity::Disconnected, 2000));
        add(&mut entries, entry(a, Activity::Connected, 2000 + 120));
        assert_eq!(entries.len(), 4);
    }

    #[test]
    fn oldest_entries_leave_first() {
        let id = Uuid::new_v4();
        let mut entries = VecDeque::new();
        for i in 0..=LIMIT as i64 {
            add(&mut entries, entry(id, Activity::TextSent, i));
        }
        assert_eq!(entries.len(), LIMIT);
        assert_eq!(entries.back(), Some(&entry(id, Activity::TextSent, 1)));
    }
}
