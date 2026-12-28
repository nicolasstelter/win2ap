use std::sync::{Mutex, OnceLock};
use win2ap_core::paths::AppPaths;
use win2ap_core::{load_credentials, parse_stored_credentials, save_credentials};

fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[test]
fn credentials_save_load_roundtrip() {
    let _g = env_lock().lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("WIN2AP_DATA_DIR", dir.path()) };

    let hex64 = "11".repeat(32);
    let hap = format!("{hex64}:{hex64}:{hex64}:{hex64}");
    let cred = parse_stored_credentials(&hap).unwrap();
    save_credentials("192.168.1.10", 7000, &cred).unwrap();

    let path = AppPaths::pairing_file("192.168.1.10", 7000);
    assert!(path.is_file());

    let loaded = load_credentials("192.168.1.10", 7000).expect("load");
    assert_eq!(loaded.to_storage_string(), cred.to_storage_string());

    unsafe { std::env::remove_var("WIN2AP_DATA_DIR") };
}
