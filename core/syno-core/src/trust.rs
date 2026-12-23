use syno_protocol::*;
use thiserror::Error;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::storage::Storage;
use serde::{Serialize, Deserialize, Serializer, Deserializer};
use serde::ser::SerializeStruct;
use serde::de::{self, Visitor, MapAccess, SeqAccess};
use std::fmt;

#[derive(Debug, Error)]
pub enum TrustError {
    #[error("Device not found: {0}")]
    NotFound(Uuid),
    #[error("Device already exists: {0}")]
    AlreadyExists(Uuid),
    #[error("Storage error: {0}")]
    Storage(#[from] crate::storage::StorageError),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, TrustError>;

#[derive(Debug, Clone)]
pub struct TrustedDevice {
    pub info: DeviceInfo,
    pub allowed_capabilities: Vec<Capability>,
    pub blocked_capabilities: Vec<Capability>,
    pub paired_at: DateTime<Utc>,
    pub last_connected: Option<DateTime<Utc>>,
    pub connection_count: u64,
    pub is_blocked: bool,
}

impl Serialize for TrustedDevice {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("TrustedDevice", 7)?;
        state.serialize_field("info", &self.info)?;
        state.serialize_field("allowed_capabilities", &self.allowed_capabilities)?;
        state.serialize_field("blocked_capabilities", &self.blocked_capabilities)?;
        state.serialize_field("paired_at", &self.paired_at)?;
        state.serialize_field("last_connected", &self.last_connected)?;
        state.serialize_field("connection_count", &self.connection_count)?;
        state.serialize_field("is_blocked", &self.is_blocked)?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for TrustedDevice {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(field_identifier, rename_all = "snake_case")]
        enum Field {
            Info,
            AllowedCapabilities,
            BlockedCapabilities,
            PairedAt,
            LastConnected,
            ConnectionCount,
            IsBlocked,
        }

        struct TrustedDeviceVisitor;

        impl<'de> Visitor<'de> for TrustedDeviceVisitor {
            type Value = TrustedDevice;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("struct TrustedDevice")
            }

            fn visit_map<V>(self, mut map: V) -> std::result::Result<TrustedDevice, V::Error>
            where
                V: MapAccess<'de>,
            {
                let mut info = None;
                let mut allowed_capabilities = None;
                let mut blocked_capabilities = None;
                let mut paired_at = None;
                let mut last_connected = None;
                let mut connection_count = None;
                let mut is_blocked = None;

                while let Some(key) = map.next_key()? {
                    match key {
                        Field::Info => {
                            if info.is_some() {
                                return Err(de::Error::duplicate_field("info"));
                            }
                            info = Some(map.next_value()?);
                        }
                        Field::AllowedCapabilities => {
                            if allowed_capabilities.is_some() {
                                return Err(de::Error::duplicate_field("allowed_capabilities"));
                            }
                            allowed_capabilities = Some(map.next_value()?);
                        }
                        Field::BlockedCapabilities => {
                            if blocked_capabilities.is_some() {
                                return Err(de::Error::duplicate_field("blocked_capabilities"));
                            }
                            blocked_capabilities = Some(map.next_value()?);
                        }
                        Field::PairedAt => {
                            if paired_at.is_some() {
                                return Err(de::Error::duplicate_field("paired_at"));
                            }
                            paired_at = Some(map.next_value()?);
                        }
                        Field::LastConnected => {
                            if last_connected.is_some() {
                                return Err(de::Error::duplicate_field("last_connected"));
                            }
                            last_connected = Some(map.next_value()?);
                        }
                        Field::ConnectionCount => {
                            if connection_count.is_some() {
                                return Err(de::Error::duplicate_field("connection_count"));
                            }
                            connection_count = Some(map.next_value()?);
                        }
                        Field::IsBlocked => {
                            if is_blocked.is_some() {
                                return Err(de::Error::duplicate_field("is_blocked"));
                            }
                            is_blocked = Some(map.next_value()?);
                        }
                    }
                }

                let info = info.ok_or_else(|| de::Error::missing_field("info"))?;
                let allowed_capabilities = allowed_capabilities.unwrap_or_default();
                let blocked_capabilities = blocked_capabilities.unwrap_or_default();
                let paired_at = paired_at.ok_or_else(|| de::Error::missing_field("paired_at"))?;
                let last_connected = last_connected.ok_or_else(|| de::Error::missing_field("last_connected"))?;
                let connection_count = connection_count.ok_or_else(|| de::Error::missing_field("connection_count"))?;
                let is_blocked = is_blocked.ok_or_else(|| de::Error::missing_field("is_blocked"))?;

                Ok(TrustedDevice {
                    info,
                    allowed_capabilities,
                    blocked_capabilities,
                    paired_at,
                    last_connected,
                    connection_count,
                    is_blocked,
                })
            }
        }

        const FIELDS: &[&str] = &[
            "info",
            "allowed_capabilities",
            "blocked_capabilities",
            "paired_at",
            "last_connected",
            "connection_count",
            "is_blocked",
        ];
        deserializer.deserialize_struct("TrustedDevice", FIELDS, TrustedDeviceVisitor)
    }
}

pub struct TrustStore {
    storage: Arc<Storage>,
    devices: RwLock<HashMap<Uuid, TrustedDevice>>,
}

impl TrustStore {
    pub async fn new(storage: Arc<Storage>) -> Result<Self> {
        let store = Self {
            storage: storage.clone(),
            devices: RwLock::new(HashMap::new()),
        };
        store.load().await?;
        Ok(store)
    }

    async fn load(&self) -> Result<()> {
        let prefix = b"device:";
        let devices_data = self.storage.list_prefix(prefix).await?;
        let mut devices = self.devices.write().await;
        for (_, data) in devices_data {
            let device: TrustedDevice = serde_json::from_slice(&data)?;
            devices.insert(device.info.id, device);
        }
        Ok(())
    }

    async fn save_device(&self, device: &TrustedDevice) -> Result<()> {
        let key = format!("device:{}", device.info.id).into_bytes();
        let data = serde_json::to_vec(device)?;
        self.storage.set(&key, &data).await?;
        Ok(())
    }

    pub async fn add_device(&self, info: DeviceInfo) -> Result<()> {
        let mut devices = self.devices.write().await;
        if devices.contains_key(&info.id) {
            return Err(TrustError::AlreadyExists(info.id));
        }
        let device = TrustedDevice {
            info,
            allowed_capabilities: Capability::all(),
            blocked_capabilities: vec![],
            paired_at: Utc::now(),
            last_connected: None,
            connection_count: 0,
            is_blocked: false,
        };
        self.save_device(&device).await?;
        devices.insert(device.info.id, device);
        Ok(())
    }

    /// Adiciona ou, ao parear de novo, atualiza mantendo as permissões.
    pub async fn upsert_device(&self, info: DeviceInfo) -> Result<()> {
        let known = self.devices.read().await.contains_key(&info.id);
        if known {
            self.update_device(info).await
        } else {
            self.add_device(info).await
        }
    }

    pub async fn get_device(&self, device_id: Uuid) -> Result<TrustedDevice> {
        let devices = self.devices.read().await;
        devices.get(&device_id).cloned()
            .ok_or(TrustError::NotFound(device_id))
    }

    pub async fn get_all_devices(&self) -> Result<Vec<DeviceInfo>> {
        let devices = self.devices.read().await;
        Ok(devices.values().map(|d| d.info.clone()).collect())
    }

    pub async fn update_device(&self, info: DeviceInfo) -> Result<()> {
        let mut devices = self.devices.write().await;
        if let Some(device) = devices.get_mut(&info.id) {
            device.info = info;
            self.save_device(device).await?;
        } else {
            return Err(TrustError::NotFound(info.id));
        }
        Ok(())
    }

    pub async fn set_trusted(&self, device_id: Uuid, trusted: bool) -> Result<()> {
        let mut devices = self.devices.write().await;
        if let Some(device) = devices.get_mut(&device_id) {
            device.info.is_trusted = trusted;
            self.save_device(device).await?;
        } else {
            return Err(TrustError::NotFound(device_id));
        }
        Ok(())
    }

    pub async fn set_blocked(&self, device_id: Uuid, blocked: bool) -> Result<()> {
        let mut devices = self.devices.write().await;
        if let Some(device) = devices.get_mut(&device_id) {
            device.is_blocked = blocked;
            self.save_device(device).await?;
        } else {
            return Err(TrustError::NotFound(device_id));
        }
        Ok(())
    }

    pub async fn allow_capability(&self, device_id: Uuid, capability: Capability) -> Result<()> {
        let mut devices = self.devices.write().await;
        if let Some(device) = devices.get_mut(&device_id) {
            device.blocked_capabilities.retain(|c| *c != capability);
            if !device.allowed_capabilities.contains(&capability) {
                device.allowed_capabilities.push(capability);
            }
            self.save_device(device).await?;
        } else {
            return Err(TrustError::NotFound(device_id));
        }
        Ok(())
    }

    pub async fn block_capability(&self, device_id: Uuid, capability: Capability) -> Result<()> {
        let mut devices = self.devices.write().await;
        if let Some(device) = devices.get_mut(&device_id) {
            device.allowed_capabilities.retain(|c| *c != capability);
            if !device.blocked_capabilities.contains(&capability) {
                device.blocked_capabilities.push(capability);
            }
            self.save_device(device).await?;
        } else {
            return Err(TrustError::NotFound(device_id));
        }
        Ok(())
    }

    pub async fn get_allowed_capabilities(&self, device_id: Uuid) -> Result<Vec<Capability>> {
        let devices = self.devices.read().await;
        if let Some(device) = devices.get(&device_id) {
            Ok(device.allowed_capabilities.clone())
        } else {
            Err(TrustError::NotFound(device_id))
        }
    }

    pub async fn record_connection(&self, device_id: Uuid) -> Result<()> {
        let mut devices = self.devices.write().await;
        if let Some(device) = devices.get_mut(&device_id) {
            device.last_connected = Some(Utc::now());
            device.connection_count += 1;
            self.save_device(device).await?;
        } else {
            return Err(TrustError::NotFound(device_id));
        }
        Ok(())
    }

    pub async fn remove_device(&self, device_id: Uuid) -> Result<()> {
        let mut devices = self.devices.write().await;
        if devices.remove(&device_id).is_some() {
            let key = format!("device:{}", device_id).into_bytes();
            self.storage.delete(&key).await?;
            Ok(())
        } else {
            Err(TrustError::NotFound(device_id))
        }
    }

    pub async fn is_capability_allowed(&self, device_id: Uuid, capability: Capability) -> Result<bool> {
        let devices = self.devices.read().await;
        if let Some(device) = devices.get(&device_id) {
            if device.is_blocked {
                return Ok(false);
            }
            if device.blocked_capabilities.contains(&capability) {
                return Ok(false);
            }
            Ok(device.allowed_capabilities.contains(&capability))
        } else {
            Err(TrustError::NotFound(device_id))
        }
    }
}