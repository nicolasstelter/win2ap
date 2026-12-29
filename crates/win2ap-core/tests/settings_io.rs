use std::sync::{Mutex, OnceLock};
use win2ap_core::paths::AppPaths;
use win2ap_core::settings::{AppSettings, UpdateCheckMode, UpdateCheckStatus};

fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[test]
fn settings_save_load_roundtrip() {
    let _g = env_lock().lock().unwrap_or_else(|p| p.into_inner());
    let dir = tempfile::tempdir().unwrap();
    // SAFETY: serialized via env_lock; no concurrent env mutation in other tests.
    unsafe { std::env::set_var("WIN2AP_DATA_DIR", dir.path()) };

    let s = AppSettings {
        playback_delay_ms: 200,
        streaming_quality_preset: "stable".into(),
        ..Default::default()
    };
    s.save().unwrap();

    let loaded = AppSettings::load();
    assert_eq!(loaded.playback_delay_ms, 200);
    assert_eq!(loaded.streaming_quality_preset, "stable");
    assert!(AppPaths::settings_file().is_file());

    unsafe { std::env::remove_var("WIN2AP_DATA_DIR") };
}

#[test]
fn update_settings_json_roundtrip_camel_case() {
    let _g = env_lock().lock().unwrap_or_else(|p| p.into_inner());
    let dir = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("WIN2AP_DATA_DIR", dir.path()) };

    let s = AppSettings {
        update_check_mode: UpdateCheckMode::Manual,
        update_last_check_at: Some("2025-06-01T12:00:00+00:00".into()),
        update_last_status: Some(UpdateCheckStatus::UpdateAvailable),
        update_offered_version: Some("0.3.0".into()),
        update_failure_streak: 2,
        ..Default::default()
    };
    s.save().unwrap();

    let text = std::fs::read_to_string(AppPaths::settings_file()).unwrap();
    assert!(text.contains("\"updateCheckMode\": \"manual\""));
    assert!(text.contains("\"updateOfferedVersion\": \"0.3.0\""));
    assert!(text.contains("\"updateFailureStreak\": 2"));

    let loaded = AppSettings::load();
    assert_eq!(loaded.update_check_mode, UpdateCheckMode::Manual);
    assert_eq!(loaded.update_offered_version.as_deref(), Some("0.3.0"));
    assert_eq!(loaded.update_failure_streak, 2);
    assert_eq!(
        loaded.update_last_status,
        Some(UpdateCheckStatus::UpdateAvailable)
    );

    unsafe { std::env::remove_var("WIN2AP_DATA_DIR") };
}
