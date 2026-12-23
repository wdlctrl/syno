use thiserror::Error;
use uuid::Uuid;
use ed25519_dalek::{SigningKey, VerifyingKey, Signature, Signer, Verifier};
use rand::{rngs::OsRng, RngCore};
use zeroize::Zeroize;
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::storage::Storage;

#[derive(Debug, Error)]
pub enum IdentityError {
    #[error("Key generation failed: {0}")]
    KeyGeneration(String),
    #[error("Key not found")]
    KeyNotFound,
    #[error("Invalid key format")]
    InvalidKeyFormat,
    #[error("Signing failed: {0}")]
    Signing(String),
    #[error("Verification failed: {0}")]
    Verification(String),
    #[error("Storage error: {0}")]
    Storage(#[from] crate::storage::StorageError),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, IdentityError>;

/// O ID vem da chave pública: ninguém consegue se passar pelo ID de outro.
pub fn device_id_from_key(public_key: &[u8; 32]) -> Uuid {
    let hash = blake3::derive_key("syno 2026 device id v1", public_key);
    let mut id = [0u8; 16];
    id.copy_from_slice(&hash[..16]);
    uuid::Builder::from_custom_bytes(id).into_uuid()
}

// Sem `Debug`: contém a chave privada.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Identity {
    pub id: Uuid,
    pub signing_key: Vec<u8>,
    pub verifying_key: Vec<u8>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl Identity {
    pub fn generate() -> Result<Self> {
        let mut csprng = OsRng;

        let mut signing_key_bytes = [0u8; 32];
        csprng.fill_bytes(&mut signing_key_bytes);
        let signing_key = SigningKey::from_bytes(&signing_key_bytes);
        let verifying_key = signing_key.verifying_key();

        Ok(Self {
            id: device_id_from_key(&verifying_key.to_bytes()),
            signing_key: signing_key.to_bytes().to_vec(),
            verifying_key: verifying_key.to_bytes().to_vec(),
            created_at: chrono::Utc::now(),
        })
    }

    pub fn signing_key(&self) -> Result<SigningKey> {
        let bytes: [u8; 32] = self.signing_key.as_slice().try_into()
            .map_err(|_| IdentityError::InvalidKeyFormat)?;
        Ok(SigningKey::from_bytes(&bytes))
    }

    pub fn verifying_key(&self) -> Result<VerifyingKey> {
        let bytes: [u8; 32] = self.verifying_key.as_slice().try_into()
            .map_err(|_| IdentityError::InvalidKeyFormat)?;
        Ok(VerifyingKey::from_bytes(&bytes).map_err(|_| IdentityError::InvalidKeyFormat)?)
    }

    pub fn public_key(&self) -> Vec<u8> {
        self.verifying_key.clone()
    }

    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>> {
        let signing_key = self.signing_key()?;
        let signature = signing_key.sign(message);
        Ok(signature.to_bytes().to_vec())
    }

    pub fn verify(&self, message: &[u8], signature: &[u8]) -> Result<bool> {
        let verifying_key = self.verifying_key()?;
        let sig: [u8; 64] = signature.try_into()
            .map_err(|_| IdentityError::InvalidKeyFormat)?;
        let signature = Signature::from_bytes(&sig);
        Ok(verifying_key.verify(message, &signature).is_ok())
    }
}

impl Drop for Identity {
    fn drop(&mut self) {
        self.signing_key.zeroize();
    }
}

pub struct IdentityManager {
    storage: Arc<Storage>,
    identity: RwLock<Option<Identity>>,
}

impl IdentityManager {
    pub async fn new(storage: Arc<Storage>) -> Result<Self> {
        let manager = Self {
            storage: storage.clone(),
            identity: RwLock::new(None),
        };

        let identity = manager.load_or_create().await?;
        *manager.identity.write().await = Some(identity);

        Ok(manager)
    }

    async fn load_or_create(&self) -> Result<Identity> {
        if let Some(data) = self.storage.get(b"identity").await? {
            let mut identity: Identity = serde_json::from_slice(&data)?;
            identity.id = device_id_from_key(&identity.verifying_key()?.to_bytes());
            return Ok(identity);
        }

        let identity = Identity::generate()?;
        let data = serde_json::to_vec(&identity)?;
        self.storage.set(b"identity", &data).await?;
        Ok(identity)
    }

    pub async fn get_identity(&self) -> Result<Identity> {
        self.identity.read().await.clone()
            .ok_or(IdentityError::KeyNotFound)
    }

    pub async fn get_public_key(&self) -> Result<Vec<u8>> {
        let identity = self.get_identity().await?;
        Ok(identity.public_key())
    }

    pub async fn sign(&self, message: &[u8]) -> Result<Vec<u8>> {
        let identity = self.get_identity().await?;
        identity.sign(message)
    }

    pub async fn verify(&self, message: &[u8], signature: &[u8]) -> Result<bool> {
        let identity = self.get_identity().await?;
        identity.verify(message, signature)
    }

    pub async fn rotate_identity(&self) -> Result<Identity> {
        let new_identity = Identity::generate()?;
        let data = serde_json::to_vec(&new_identity)?;
        self.storage.set(b"identity", &data).await?;
        *self.identity.write().await = Some(new_identity.clone());
        Ok(new_identity)
    }
}