//! Pairing JSON roundtrip via `WIN2AP_DATA_DIR` (isolated from `%LOCALAPPDATA%`).

use cidermill_airplay::pairing::HapCredentials;
use std::env;
use std::sync::{Mutex, OnceLock};
use win2ap_core::{load_credentials, parse_stored_credentials, save_credentials};

fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn sample_cred() -> HapCredentials {
    let hex64 = "ab".repeat(32);
    let raw = format!("{hex64}:{hex64}:{hex64}:{hex64}");
    parse_stored_credentials(&raw).expect("sample credentials")
}

struct DataDirGuard {
    previous: Option<String>,
}

impl DataDirGuard {
    fn set(dir: &std::path::Path) -> Self {
        let previous = env::var("WIN2AP_DATA_DIR").ok();
        // SAFETY: test binary runs serially per process; no concurrent env mutation.
        unsafe {
            env::set_var("WIN2AP_DATA_DIR", dir);
        }
        Self { previous }
    }
}

impl Drop for DataDirGuard {
    fn drop(&mut self) {
        // SAFETY: paired with `set` in this test only.
        unsafe {
            if let Some(prev) = self.previous.take() {
                env::set_var("WIN2AP_DATA_DIR", prev);
            } else {
                env::remove_var("WIN2AP_DATA_DIR");
            }
        }
    }
}

#[test]
fn save_and_load_credentials_roundtrip() {
    let _env = env_lock().lock().expect("env lock");
    let tmp = tempfile::TempDir::new().expect("temp data dir");
    let _guard = DataDirGuard::set(tmp.path());

    let host = "192.168.1.50";
    let port = 7000_u16;
    let cred = sample_cred();

    save_credentials(host, port, &cred).expect("save");
    let loaded = load_credentials(host, port).expect("load after save");
    assert_eq!(loaded, cred);
}

#[test]
fn load_missing_pairing_returns_none() {
    let _env = env_lock().lock().expect("env lock");
    let tmp = tempfile::TempDir::new().expect("temp data dir");
    let _guard = DataDirGuard::set(tmp.path());

    assert!(load_credentials("10.0.0.1", 7000).is_none());
}