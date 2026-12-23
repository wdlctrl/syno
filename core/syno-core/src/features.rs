use syno_protocol::*;
use thiserror::Error;
use uuid::Uuid;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::storage::Storage;

#[derive(Debug, Error)]
pub enum FeatureError {
    #[error("Feature not found: {0:?}")]
    NotFound(Capability),
    #[error("Feature not allowed: {0:?}")]
    NotAllowed(Capability),
    #[error("Storage error: {0}")]
    Storage(#[from] crate::storage::StorageError),
    #[error("Trust error: {0}")]
    Trust(#[from] crate::trust::TrustError),
    #[error("UUID error: {0}")]
    Uuid(#[from] uuid::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

pub struct FeatureManager {
    storage: Arc<Storage>,
    capability_matrix: Arc<crate::capability::CapabilityMatrix>,
    trust_store: Arc<crate::trust::TrustStore>,
    feature_states: RwLock<HashMap<(Uuid, Capability), bool>>,
}

impl FeatureManager {
    pub async fn new(
        storage: Arc<Storage>,
        capability_matrix: Arc<crate::capability::CapabilityMatrix>,
        trust_store: Arc<crate::trust::TrustStore>,
    ) -> Result<Self, FeatureError> {
        let manager = Self {
            storage: storage.clone(),
            capability_matrix,
            trust_store,
            feature_states: RwLock::new(HashMap::new()),
        };
        manager.load().await?;
        Ok(manager)
    }

    async fn load(&self) -> Result<(), FeatureError> {
        let prefix = b"feature:";
        let features_data = self.storage.list_prefix(prefix).await?;
        let mut states = self.feature_states.write().await;
        for (_, data) in features_data {
            let (device_id_bytes, capability_u8): (Vec<u8>, u8) = serde_json::from_slice(&data)?;
            let device_id = Uuid::from_slice(&device_id_bytes)?;
            let capability = match capability_u8 {
                0 => Capability::Pairing,
                1 => Capability::ClipboardText,
                2 => Capability::ClipboardImage,
                3 => Capability::ClipboardHistory,
                4 => Capability::FileTransfer,
                5 => Capability::FileManager,
                6 => Capability::SyncedFolders,
                7 => Capability::Notifications,
                8 => Capability::NotificationReply,
                9 => Capability::NotificationActions,
                10 => Capability::Calls,
                11 => Capability::CallHistory,
                12 => Capability::Messages,
                13 => Capability::MessagesSend,
                14 => Capability::MessagesMms,
                15 => Capability::ScreenMirroring,
                16 => Capability::ScreenRecording,
                17 => Capability::PhoneApps,
                18 => Capability::KeyboardInput,
                19 => Capability::TouchInput,
                20 => Capability::PhoneControls,
                21 => Capability::Touchpad,
                22 => Capability::AirMouse,
                23 => Capability::Keyboard,
                24 => Capability::VoiceTyping,
                25 => Capability::PresentationRemote,
                26 => Capability::Deck,
                27 => Capability::PcFileBrowser,
                28 => Capability::PcLock,
                29 => Capability::PcSleep,
                30 => Capability::PcWake,
                31 => Capability::Webcam,
                32 => Capability::PhotoScan,
                33 => Capability::PhoneSpeaker,
                34 => Capability::PhoneMic,
                35 => Capability::PcAudioToPhone,
                36 => Capability::MediaControls,
                37 => Capability::Battery,
                38 => Capability::FindDevice,
                39 => Capability::Timeline,
                40 => Capability::CommandPalette,
                41 => Capability::Shelf,
                42 => Capability::ConnectionDoctor,
                _ => continue,
            };
            states.insert((device_id, capability), true);
        }
        Ok(())
    }

    async fn save_feature(&self, device_id: Uuid, capability: Capability, enabled: bool) -> Result<(), FeatureError> {
        let key = format!("feature:{}:{}", device_id, capability as u8).into_bytes();
        let data = serde_json::to_vec(&(device_id.as_bytes().to_vec(), capability as u8))?;
        if enabled {
            self.storage.set(&key, &data).await?;
        } else {
            self.storage.delete(&key).await?;
        }
        Ok(())
    }

    pub async fn set_feature(&self, device_id: Uuid, capability: Capability, enabled: bool) -> Result<(), FeatureError> {
        let allowed = self.trust_store.is_capability_allowed(device_id, capability).await?;
        if !allowed {
            return Err(FeatureError::NotAllowed(capability));
        }

        let mutual = self.capability_matrix.is_mutual(device_id, capability).await;
        if !mutual && capability != Capability::Pairing {
            return Err(FeatureError::NotFound(capability));
        }

        let mut states = self.feature_states.write().await;
        if enabled {
            states.insert((device_id, capability), true);
        } else {
            states.remove(&(device_id, capability));
        }
        self.save_feature(device_id, capability, enabled).await?;
        self.capability_matrix.set_feature_enabled(device_id, capability, enabled).await;
        Ok(())
    }

    /// Esquece os recursos ligados de um dispositivo removido.
    pub async fn clear_device(&self, device_id: Uuid) -> Result<(), FeatureError> {
        for capability in self.get_enabled_features(device_id).await {
            self.feature_states.write().await.remove(&(device_id, capability));
            self.save_feature(device_id, capability, false).await?;
            self.capability_matrix.set_feature_enabled(device_id, capability, false).await;
        }
        Ok(())
    }

    pub async fn is_enabled(&self, device_id: Uuid, capability: Capability) -> bool {
        self.feature_states.read().await
            .get(&(device_id, capability))
            .copied()
            .unwrap_or(false)
    }

    pub async fn get_enabled_features(&self, device_id: Uuid) -> Vec<Capability> {
        self.feature_states.read().await
            .iter()
            .filter(|((did, _), enabled)| *did == device_id && **enabled)
            .map(|((_, cap), _)| *cap)
            .collect()
    }

    pub async fn sync_features(&self, device_id: Uuid) -> Result<(), FeatureError> {
        let states = self.feature_states.read().await;
        for ((did, cap), enabled) in states.iter() {
            if *did == device_id && *enabled {
                self.capability_matrix.set_feature_enabled(device_id, *cap, true).await;
            }
        }
        Ok(())
    }

    pub async fn get_feature_status(&self, device_id: Uuid, capability: Capability) -> FeatureStatus {
        let allowed = self.trust_store.is_capability_allowed(device_id, capability).await.unwrap_or(false);
        let mutual = self.capability_matrix.is_mutual(device_id, capability).await;
        let enabled = self.is_enabled(device_id, capability).await;

        FeatureStatus {
            capability,
            allowed,
            mutual,
            enabled,
            requires_elevated: capability.requires_elevated(),
            requires_adb: capability.requires_adb(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FeatureStatus {
    pub capability: Capability,
    pub allowed: bool,
    pub mutual: bool,
    pub enabled: bool,
    pub requires_elevated: bool,
    pub requires_adb: bool,
}

impl FeatureStatus {
    pub fn can_toggle(&self) -> bool {
        self.allowed && self.mutual
    }

    pub fn is_available(&self) -> bool {
        self.allowed && self.mutual
    }
}