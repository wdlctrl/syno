use syno_protocol::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug)]
pub struct CapabilityMatrix {
    local_capabilities: RwLock<HashSet<Capability>>,
    remote_capabilities: RwLock<HashMap<uuid::Uuid, HashSet<Capability>>>,
    feature_states: RwLock<HashMap<(uuid::Uuid, Capability), bool>>,
}

impl CapabilityMatrix {
    pub fn new() -> Self {
        Self {
            local_capabilities: RwLock::new(HashSet::new()),
            remote_capabilities: RwLock::new(HashMap::new()),
            feature_states: RwLock::new(HashMap::new()),
        }
    }

    pub async fn set_local_capabilities(&self, capabilities: Vec<Capability>) {
        let mut local = self.local_capabilities.write().await;
        *local = capabilities.into_iter().collect();
    }

    pub async fn get_local_capabilities(&self) -> Vec<Capability> {
        self.local_capabilities.read().await.iter().copied().collect()
    }

    pub async fn has_local_capability(&self, capability: Capability) -> bool {
        self.local_capabilities.read().await.contains(&capability)
    }

    pub async fn set_remote_capabilities(&self, device_id: uuid::Uuid, capabilities: Vec<Capability>) {
        let mut remote = self.remote_capabilities.write().await;
        remote.insert(device_id, capabilities.into_iter().collect());
    }

    pub async fn get_remote_capabilities(&self, device_id: uuid::Uuid) -> Vec<Capability> {
        self.remote_capabilities.read().await
            .get(&device_id)
            .map(|c| c.iter().copied().collect())
            .unwrap_or_default()
    }

    pub async fn has_remote_capability(&self, device_id: uuid::Uuid, capability: Capability) -> bool {
        self.remote_capabilities.read().await
            .get(&device_id)
            .map(|c| c.contains(&capability))
            .unwrap_or(false)
    }

    pub async fn get_mutual_capabilities(&self, device_id: uuid::Uuid) -> Vec<Capability> {
        let local = self.local_capabilities.read().await;
        let remote = self.remote_capabilities.read().await;
        remote.get(&device_id)
            .map(|r| local.intersection(r).copied().collect())
            .unwrap_or_default()
    }

    pub async fn is_mutual(&self, device_id: uuid::Uuid, capability: Capability) -> bool {
        let local = self.local_capabilities.read().await;
        let remote = self.remote_capabilities.read().await;
        local.contains(&capability) && remote.get(&device_id).map(|r| r.contains(&capability)).unwrap_or(false)
    }

    pub async fn set_feature_enabled(&self, device_id: uuid::Uuid, capability: Capability, enabled: bool) {
        let mut features = self.feature_states.write().await;
        features.insert((device_id, capability), enabled);
    }

    pub async fn is_feature_enabled(&self, device_id: uuid::Uuid, capability: Capability) -> bool {
        self.feature_states.read().await
            .get(&(device_id, capability))
            .copied()
            .unwrap_or(false)
    }

    pub async fn get_enabled_features(&self, device_id: uuid::Uuid) -> Vec<Capability> {
        let features = self.feature_states.read().await;
        features.iter()
            .filter(|((did, _), enabled)| *did == device_id && **enabled)
            .map(|((_, cap), _)| *cap)
            .collect()
    }

    pub async fn get_capability_status(&self, device_id: uuid::Uuid) -> CapabilityStatus {
        let local = self.local_capabilities.read().await;
        let remote = self.remote_capabilities.read().await;
        let features = self.feature_states.read().await;

        let remote_caps = remote.get(&device_id).cloned().unwrap_or_default();
        let _mutual: HashSet<_> = local.intersection(&remote_caps).copied().collect();

        let mut available = Vec::new();
        let mut enabled = Vec::new();
        let mut missing_local = Vec::new();
        let mut missing_remote = Vec::new();
        let mut disabled = Vec::new();

        for cap in Capability::all() {
            let local_has = local.contains(&cap);
            let remote_has = remote_caps.contains(&cap);
            let is_enabled = features.get(&(device_id, cap)).copied().unwrap_or(false);

            if local_has && remote_has {
                available.push(cap);
                if is_enabled {
                    enabled.push(cap);
                } else {
                    disabled.push(cap);
                }
            } else if !local_has && remote_has {
                missing_local.push(cap);
            } else if local_has && !remote_has {
                missing_remote.push(cap);
            }
        }

        CapabilityStatus {
            available,
            enabled,
            disabled,
            missing_local,
            missing_remote,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CapabilityStatus {
    pub available: Vec<Capability>,
    pub enabled: Vec<Capability>,
    pub disabled: Vec<Capability>,
    pub missing_local: Vec<Capability>,
    pub missing_remote: Vec<Capability>,
}

impl CapabilityStatus {
    pub fn can_enable(&self, capability: Capability) -> bool {
        self.available.contains(&capability) && !self.enabled.contains(&capability)
    }

    pub fn is_enabled(&self, capability: Capability) -> bool {
        self.enabled.contains(&capability)
    }
}