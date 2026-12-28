use std::sync::{Mutex, OnceLock};
use win2ap_core::paths::AppPaths;
use win2ap_core::settings::AppSettings;

fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[test]
fn settings_save_load_roundtrip() {
    let _g = env_lock().lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    // SAFETY: serialized via env_lock; no concurrent env mutation in other tests.
    unsafe { std::env::set_var("WIN2AP_DATA_DIR", dir.path()) };

    let mut s = AppSettings::default();
    s.playback_delay_ms = 200;
    s.streaming_quality_preset = "stable".into();
    s.save().unwrap();

    let loaded = AppSettings::load();
    assert_eq!(loaded.playback_delay_ms, 200);
    assert_eq!(loaded.streaming_quality_preset, "stable");
    assert!(AppPaths::settings_file().is_file());

    unsafe { std::env::remove_var("WIN2AP_DATA_DIR") };
}
