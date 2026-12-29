use cidermill_airplay::receiver::{ControllerStore, PairedController};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;

use crate::paths::AppPaths;
use super::hex::{decode_hex, encode_hex};

#[derive(Debug, Default, Serialize, Deserialize)]
struct ControllerFile {
    #[serde(default)]
    controllers: Vec<ControllerRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ControllerRecord {
    id_hex: String,
    public_key_hex: String,
}

pub struct FileControllerStore {
    path: std::path::PathBuf,
    inner: Mutex<BTreeMap<Vec<u8>, [u8; 32]>>,
}

impl FileControllerStore {
    pub fn load() -> Self {
        let path = AppPaths::receive_controllers_file();
        let map = if path.is_file() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|t| serde_json::from_str::<ControllerFile>(&t).ok())
                .map(|f| {
                    f.controllers
                        .into_iter()
                        .filter_map(|c| {
                            let id = decode_hex(&c.id_hex).ok()?;
                            let pk: [u8; 32] =
                                decode_hex(&c.public_key_hex).ok()?.try_into().ok()?;
                            Some((id, pk))
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        Self {
            path,
            inner: Mutex::new(map),
        }
    }

    fn persist(&self) -> cidermill_airplay::Result<()> {
        let list: Vec<ControllerRecord> = self
            .inner
            .lock()
            .iter()
            .map(|(id, pk)| ControllerRecord {
                id_hex: encode_hex(id),
                public_key_hex: encode_hex(pk),
            })
            .collect();
        let body = ControllerFile { controllers: list };
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let text = serde_json::to_string_pretty(&body)
            .map_err(|e| cidermill_airplay::AirPlayError::InvalidState(e.to_string()))?;
        fs::write(&self.path, text)
            .map_err(|e| cidermill_airplay::AirPlayError::InvalidState(e.to_string()))?;
        Ok(())
    }

    pub fn clear_all(&self) -> cidermill_airplay::Result<()> {
        self.inner.lock().clear();
        self.persist()
    }
}

impl ControllerStore for FileControllerStore {
    fn get(&self, id: &[u8]) -> Option<[u8; 32]> {
        self.inner.lock().get(id).copied()
    }

    fn add(&self, controller: PairedController) -> cidermill_airplay::Result<()> {
        self.inner
            .lock()
            .insert(controller.id, controller.public_key);
        self.persist()
    }

    fn remove(&self, id: &[u8]) -> cidermill_airplay::Result<bool> {
        let removed = self.inner.lock().remove(id).is_some();
        if removed {
            self.persist()?;
        }
        Ok(removed)
    }

    fn list(&self) -> Vec<PairedController> {
        self.inner
            .lock()
            .iter()
            .map(|(id, key)| PairedController::new(id.clone(), *key))
            .collect()
    }
}
