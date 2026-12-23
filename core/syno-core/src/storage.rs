use thiserror::Error;
use redb::{Database, TableDefinition, ReadableTable, ReadableDatabase, CommitError, DatabaseError};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Database error: {0}")]
    Database(#[from] redb::Error),
    #[error("Database error: {0}")]
    DatabaseError(#[from] DatabaseError),
    #[error("Transaction error: {0}")]
    Transaction(#[from] redb::TransactionError),
    #[error("Table error: {0}")]
    Table(#[from] redb::TableError),
    #[error("Commit error: {0}")]
    Commit(#[from] CommitError),
    #[error("Storage error: {0}")]
    Redb(#[from] redb::StorageError),
    #[error("Key not found")]
    KeyNotFound,
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, StorageError>;

const MAIN_TABLE: TableDefinition<&[u8], &[u8]> = TableDefinition::new("main");

pub struct Storage {
    db: Arc<tokio::sync::Mutex<Database>>,
}

impl Storage {
    pub async fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        std::fs::create_dir_all(path.as_ref())?;
        let db_path = path.as_ref().join("syno.redb");
        restrict_to_owner(&db_path)?;
        let db = Database::create(&db_path)?;
        let storage = Self {
            db: Arc::new(tokio::sync::Mutex::new(db)),
        };
        storage.init().await?;
        Ok(storage)
    }

    async fn init(&self) -> Result<()> {
        let db = self.db.lock().await;
        let txn = db.begin_write()?;
        txn.open_table(MAIN_TABLE)?;
        txn.commit()?;
        Ok(())
    }

    pub async fn set(&self, key: &[u8], value: &[u8]) -> Result<()> {
        let db = self.db.lock().await;
        let txn = db.begin_write()?;
        {
            let mut table = txn.open_table(MAIN_TABLE)?;
            table.insert(key, value)?;
        }
        txn.commit()?;
        Ok(())
    }

    pub async fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        let db = self.db.lock().await;
        let txn = db.begin_read()?;
        let table = txn.open_table(MAIN_TABLE)?;
        let value = table.get(key)?;
        Ok(value.map(|v| v.value().to_vec()))
    }

    pub async fn delete(&self, key: &[u8]) -> Result<bool> {
        let db = self.db.lock().await;
        let txn = db.begin_write()?;
        let mut table = txn.open_table(MAIN_TABLE)?;
        let removed = table.remove(key)?.is_some();
        drop(table);
        txn.commit()?;
        Ok(removed)
    }

    pub async fn list_prefix(&self, prefix: &[u8]) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let db = self.db.lock().await;
        let txn = redb::ReadableDatabase::begin_read(&*db)?;
        let table = txn.open_table(MAIN_TABLE)?;
        let mut results = Vec::new();
        for entry in table.iter()? {
            let (k, v) = entry?;
            if k.value().starts_with(prefix) {
                results.push((k.value().to_vec(), v.value().to_vec()));
            }
        }
        Ok(results)
    }

    pub async fn set_with_prefix(&self, prefix: &[u8], key: &[u8], value: &[u8]) -> Result<()> {
        let mut full_key = Vec::with_capacity(prefix.len() + key.len());
        full_key.extend_from_slice(prefix);
        full_key.extend_from_slice(key);
        self.set(&full_key, value).await
    }

    pub async fn get_with_prefix(&self, prefix: &[u8], key: &[u8]) -> Result<Option<Vec<u8>>> {
        let mut full_key = Vec::with_capacity(prefix.len() + key.len());
        full_key.extend_from_slice(prefix);
        full_key.extend_from_slice(key);
        self.get(&full_key).await
    }

    pub async fn delete_with_prefix(&self, prefix: &[u8], key: &[u8]) -> Result<bool> {
        let mut full_key = Vec::with_capacity(prefix.len() + key.len());
        full_key.extend_from_slice(prefix);
        full_key.extend_from_slice(key);
        self.delete(&full_key).await
    }

    pub async fn list_keys_with_prefix(&self, prefix: &[u8]) -> Result<Vec<Vec<u8>>> {
        let db = self.db.lock().await;
        let txn = redb::ReadableDatabase::begin_read(&*db)?;
        let table = txn.open_table(MAIN_TABLE)?;
        let mut keys = Vec::new();
        for entry in table.iter()? {
            let (k, _) = entry?;
            if k.value().starts_with(prefix) {
                keys.push(k.value().to_vec());
            }
        }
        Ok(keys)
    }
}

/// O banco guarda a chave privada: só o dono do arquivo pode ler.
#[cfg(unix)]
fn restrict_to_owner(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict_to_owner(_path: &Path) -> std::io::Result<()> {
    Ok(())
}
