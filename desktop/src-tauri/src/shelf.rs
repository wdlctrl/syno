//! A prateleira como a interface a mostra.

use syno_core::{ShelfEntry, SynoCore};
use syno_protocol::ShelfContent;
use uuid::Uuid;

#[derive(Debug, Clone, serde::Serialize)]
pub struct ShelfItem {
    id: Uuid,
    added: chrono::DateTime<chrono::Utc>,
    from: String,
    text: Option<String>,
    /// Só em arquivos.
    name: Option<String>,
    size: u64,
    /// Dá para copiar como imagem.
    image: bool,
    /// O conteúdo já está neste PC.
    ready: bool,
}

impl From<ShelfEntry> for ShelfItem {
    fn from(e: ShelfEntry) -> Self {
        let (text, name, size) = match e.item.content {
            ShelfContent::Text { text } => (Some(text), None, 0),
            ShelfContent::File { name, size } => (None, Some(name), size),
        };
        let extension = name.as_deref().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase());
        Self {
            id: e.item.id,
            added: e.item.added,
            from: e.item.from,
            ready: text.is_some() || e.path.is_some(),
            text,
            name,
            size,
            image: matches!(extension.as_deref(), Some("png" | "jpg" | "jpeg")),
        }
    }
}

pub async fn items(core: &SynoCore) -> Vec<ShelfItem> {
    core.shelf().await.into_iter().map(Into::into).collect()
}
