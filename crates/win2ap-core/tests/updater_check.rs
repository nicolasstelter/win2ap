use chrono::{Duration as ChronoDuration, Utc};
use std::sync::{Mutex, OnceLock};
use win2ap_core::settings::{AppSettings, UpdateCheckMode, UpdateCheckStatus};
use win2ap_core::updater::{
    check_for_update_from_error, check_for_update_from_manifest, running_version,
    should_run_automatic_check, update_check_result_display, UpdateManifest,
};

fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn lock_env() -> std::sync::MutexGuard<'static, ()> {
    env_lock()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn with_data_dir<F: FnOnce()>(f: F) {
    let _g = lock_env();
    let dir = tempfile::tempdir().unwrap();
    // SAFETY: serialized via env_lock.
    unsafe { std::env::set_var("WIN2AP_DATA_DIR", dir.path()) };
    f();
    unsafe { std::env::remove_var("WIN2AP_DATA_DIR") };
}

fn sample_manifest(version: &str) -> UpdateManifest {
    let tag = format!("v{version}");
    UpdateManifest {
        version: version.into(),
        tag,
        setup_file_name: format!("win2ap-{version}-x64-setup.exe"),
        setup_download_url: format!("https://example.com/win2ap-{version}-x64-setup.exe"),
        sha256_sums_url: "https://example.com/SHA256SUMS.txt".into(),
        release_notes_url: "https://example.com/release".into(),
        published_at: "2025-01-01T00:00:00Z".into(),
    }
}

#[test]
fn newer_manifest_marks_update_available() {
    with_data_dir(|| {
        let mut settings = AppSettings::default();
        let m = sample_manifest("99.0.0");
        let result = check_for_update_from_manifest(&mut settings, m);
        assert_eq!(result.status, UpdateCheckStatus::UpdateAvailable);
        assert_eq!(settings.update_offered_version.as_deref(), Some("99.0.0"));
        assert_eq!(settings.update_failure_streak, 0);
        assert_eq!(
            settings.update_last_status,
            Some(UpdateCheckStatus::UpdateAvailable)
        );
        assert!(update_check_result_display(&result).contains("99.0.0"));
    });
}

#[test]
fn current_manifest_clears_stale_offer() {
    with_data_dir(|| {
        let current = running_version().to_string();
        let mut settings = AppSettings {
            update_offered_version: Some("99.0.0".into()),
            ..Default::default()
        };
        let result = check_for_update_from_manifest(&mut settings, sample_manifest(&current));
        assert_eq!(result.status, UpdateCheckStatus::UpToDate);
        assert!(settings.update_offered_version.is_none());
        assert!(update_check_result_display(&result).contains("up to date"));
    });
}

#[test]
fn fetch_error_offline_increments_failure_streak() {
    with_data_dir(|| {
        let mut settings = AppSettings::default();
        let err = anyhow::anyhow!("connection refused");
        let result = check_for_update_from_error(&mut settings, err);
        assert_eq!(result.status, UpdateCheckStatus::Offline);
        assert_eq!(settings.update_failure_streak, 1);
        assert!(update_check_result_display(&result).contains("internet"));
    });
}

#[test]
fn fetch_error_json_is_parse_error() {
    with_data_dir(|| {
        let mut settings = AppSettings::default();
        let result = check_for_update_from_error(&mut settings, anyhow::anyhow!("parse JSON body"));
        assert_eq!(result.status, UpdateCheckStatus::ParseError);
        assert!(update_check_result_display(&result).contains("Could not read"));
    });
}

#[test]
fn manual_mode_skips_automatic_schedule() {
    let s = AppSettings {
        update_check_mode: UpdateCheckMode::Manual,
        ..Default::default()
    };
    assert!(!should_run_automatic_check(&s));
}

#[test]
fn automatic_requires_24h_between_checks() {
    let mut s = AppSettings::default();
    let recent = (Utc::now() - ChronoDuration::hours(1)).to_rfc3339();
    s.update_last_check_at = Some(recent);
    assert!(!should_run_automatic_check(&s));
}

#[test]
fn automatic_runs_after_24h_without_failures() {
    let mut s = AppSettings::default();
    let old = (Utc::now() - ChronoDuration::hours(25)).to_rfc3339();
    s.update_last_check_at = Some(old);
    assert!(should_run_automatic_check(&s));
}

#[test]
fn backoff_delays_after_three_failures() {
    let s = AppSettings {
        update_failure_streak: 3,
        update_last_check_at: Some(Utc::now().to_rfc3339()),
        ..Default::default()
    };
    assert!(!should_run_automatic_check(&s));
}
