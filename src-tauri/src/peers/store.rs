use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::auth::random_hex;
use crate::error::AppResult;
use crate::library;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrustedDevice {
    pub id: String,
    pub name: String,
    pub secret: String,
    #[serde(default = "enabled")]
    pub sync: bool,
    #[serde(default)]
    pub added: u64,
    #[serde(default)]
    pub last_seen: u64,
    #[serde(default)]
    pub last_sync: u64,
    #[serde(default)]
    pub addr: Option<String>,
}

fn enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PeerStore {
    pub id: String,
    #[serde(default)]
    pub devices: Vec<TrustedDevice>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    pub sync: bool,
    pub added: u64,
    pub last_seen: u64,
    pub last_sync: u64,
    pub online: bool,
}

impl PeerStore {
    pub fn load(path: &Path) -> Self {
        let mut store: PeerStore = fs::read(path)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        if store.id.len() != 32 || !store.id.chars().all(|ch| ch.is_ascii_hexdigit()) {
            store.id = random_hex(16);
        }
        store.devices.retain(|device| {
            device.id.len() == 32 && device.secret.len() == 64 && device.id != store.id
        });
        store
    }

    pub fn save(&self, path: &Path) -> AppResult<()> {
        let data = serde_json::to_vec_pretty(self).unwrap_or_default();
        library::write_atomic(path, &data)
    }

    pub fn device(&self, id: &str) -> Option<&TrustedDevice> {
        self.devices.iter().find(|device| device.id == id)
    }

    pub fn device_mut(&mut self, id: &str) -> Option<&mut TrustedDevice> {
        self.devices.iter_mut().find(|device| device.id == id)
    }

    pub fn upsert(&mut self, device: TrustedDevice) {
        match self.device_mut(&device.id) {
            Some(existing) => {
                existing.name = device.name;
                existing.secret = device.secret;
                existing.addr = device.addr.or(existing.addr.take());
                existing.last_seen = device.last_seen.max(existing.last_seen);
            }
            None => self.devices.push(device),
        }
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|device| device.id != id);
        before != self.devices.len()
    }
}

pub fn store_path(dir: PathBuf) -> PathBuf {
    dir.join("peers.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::temp_root;

    #[test]
    fn persists_devices() {
        let root = temp_root("peers-store");
        let path = store_path(root.clone());
        let mut store = PeerStore::load(&path);
        assert_eq!(store.id.len(), 32);
        store.upsert(TrustedDevice {
            id: "a".repeat(32),
            name: "Laptop".into(),
            secret: "b".repeat(64),
            sync: true,
            added: 1,
            last_seen: 0,
            last_sync: 0,
            addr: Some("192.168.1.2:47232".into()),
        });
        store.upsert(TrustedDevice {
            id: "a".repeat(32),
            name: "Laptop Baru".into(),
            secret: "c".repeat(64),
            sync: false,
            added: 2,
            last_seen: 5,
            last_sync: 0,
            addr: None,
        });
        store.save(&path).unwrap();
        let loaded = PeerStore::load(&path);
        assert_eq!(loaded.id, store.id);
        assert_eq!(loaded.devices.len(), 1);
        let device = &loaded.devices[0];
        assert_eq!(device.name, "Laptop Baru");
        assert_eq!(device.secret, "c".repeat(64));
        assert!(device.sync);
        assert_eq!(device.addr.as_deref(), Some("192.168.1.2:47232"));
        let mut loaded = loaded;
        assert!(loaded.remove(&"a".repeat(32)));
        assert!(!loaded.remove("x"));
        let _ = fs::remove_dir_all(&root);
    }
}
