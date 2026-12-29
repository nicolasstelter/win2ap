mod manifest;
mod semver_cmp;
mod sha256_sums;

pub use manifest::UpdateManifest;
pub use semver_cmp::{is_newer_version, parse_version, running_version, tag_to_version};

use anyhow::{Context, Result};
use chrono::Utc;
use manifest::{download_to_path, fetch_manifest, fetch_text_url, http_client};
use sha256_sums::{expected_hash_for, parse_sums, verify_file_sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::paths::AppPaths;
use crate::settings::{AppSettings, UpdateCheckMode, UpdateCheckStatus};

pub fn updater_available() -> bool {
    if std::env::var("WIN2AP_UPDATER")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        return true;
    }
    std::env::current_exe()
        .ok()
        .map(|p| {
            p.to_string_lossy()
                .to_lowercase()
                .contains(r"\programs\win2ap\")
        })
        .unwrap_or(false)
}

pub fn update_check_result_display(result: &UpdateCheckResult) -> String {
    match result.status {
        UpdateCheckStatus::UpToDate => {
            format!("You're up to date (version {}).", result.current_version)
        }
        UpdateCheckStatus::UpdateAvailable => format!(
            "Update available: version {}.",
            result
                .latest_version
                .as_deref()
                .unwrap_or("unknown")
        ),
        UpdateCheckStatus::Offline => result
            .detail
            .clone()
            .unwrap_or_else(|| "No internet connection.".into()),
        UpdateCheckStatus::ChannelError | UpdateCheckStatus::ParseError => result
            .detail
            .clone()
            .unwrap_or_else(|| "Could not check for updates.".into()),
    }
}

pub fn installed_win2ap_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("win2ap.exe"))
}

#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub status: UpdateCheckStatus,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub manifest: Option<UpdateManifest>,
    pub detail: Option<String>,
}

pub fn should_run_automatic_check(settings: &AppSettings) -> bool {
    if settings.update_check_mode == UpdateCheckMode::Manual {
        return false;
    }
    let Some(last) = settings.update_last_check_at.as_deref() else {
        return true;
    };
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(last) else {
        return true;
    };
    let elapsed = Utc::now().signed_duration_since(parsed.with_timezone(&Utc));
    let min_hours = if settings.update_failure_streak >= 3 {
        backoff_hours(settings.update_failure_streak)
    } else {
        24.0
    };
    let required = Duration::from_secs_f64(min_hours * 3600.0);
    elapsed.to_std().map(|e| e >= required).unwrap_or(true)
}

pub(crate) fn backoff_hours(streak: u32) -> f64 {
    if streak < 3 {
        return 0.0;
    }
    let exp = streak.saturating_sub(3);
    let hours = 2f64.powi(exp as i32);
    hours.min(168.0)
}

pub fn check_for_update(settings: &mut AppSettings) -> UpdateCheckResult {
    complete_update_check(settings, fetch_manifest())
}

/// Integration-test hook: run the same check logic without network I/O.
pub fn check_for_update_from_manifest(
    settings: &mut AppSettings,
    manifest: UpdateManifest,
) -> UpdateCheckResult {
    complete_update_check(settings, Ok(manifest))
}

/// Integration-test hook: simulate fetch failures (offline, parse, channel).
pub fn check_for_update_from_error(
    settings: &mut AppSettings,
    err: impl Into<anyhow::Error>,
) -> UpdateCheckResult {
    complete_update_check(settings, Err(err.into()))
}

fn complete_update_check(
    settings: &mut AppSettings,
    manifest_result: Result<UpdateManifest, anyhow::Error>,
) -> UpdateCheckResult {
    let current = running_version();
    let current_s = current.to_string();
    let now = Utc::now().to_rfc3339();

    let result = match manifest_result {
        Ok(manifest) => result_from_manifest(settings, &current, current_s.clone(), manifest),
        Err(e) => result_from_fetch_error(settings, current_s, e),
    };

    settings.update_last_check_at = Some(now);
    settings.update_last_status = Some(result.status);
    let _ = settings.save();

    log_update(&format!(
        "check status={:?} current={} latest={:?}",
        result.status, result.current_version, result.latest_version
    ));

    result
}

fn result_from_manifest(
    settings: &mut AppSettings,
    current: &semver::Version,
    current_s: String,
    manifest: UpdateManifest,
) -> UpdateCheckResult {
    settings.update_failure_streak = 0;
    if is_newer_version(&manifest.version, current) {
        settings.update_offered_version = Some(manifest.version.clone());
        UpdateCheckResult {
            status: UpdateCheckStatus::UpdateAvailable,
            current_version: current_s,
            latest_version: Some(manifest.version.clone()),
            manifest: Some(manifest),
            detail: None,
        }
    } else {
        settings.update_offered_version = None;
        let latest = manifest.version.clone();
        UpdateCheckResult {
            status: UpdateCheckStatus::UpToDate,
            current_version: current_s,
            latest_version: Some(latest),
            manifest: Some(manifest),
            detail: None,
        }
    }
}

fn result_from_fetch_error(
    settings: &mut AppSettings,
    current_s: String,
    e: anyhow::Error,
) -> UpdateCheckResult {
    let msg = e.to_string();
    let status = classify_fetch_error_message(&msg);
    settings.update_failure_streak = settings.update_failure_streak.saturating_add(1);
    UpdateCheckResult {
        status,
        current_version: current_s,
        latest_version: None,
        manifest: None,
        detail: Some(user_safe_detail(&status, &msg)),
    }
}

fn classify_fetch_error_message(msg: &str) -> UpdateCheckStatus {
    let offline = msg.contains("connection")
        || msg.contains("dns")
        || msg.contains("timed out")
        || msg.contains("No such host");
    if offline {
        UpdateCheckStatus::Offline
    } else if msg.contains("parse") || msg.contains("JSON") {
        UpdateCheckStatus::ParseError
    } else {
        UpdateCheckStatus::ChannelError
    }
}

fn user_safe_detail(status: &UpdateCheckStatus, raw: &str) -> String {
    match status {
        UpdateCheckStatus::Offline => "No internet connection. Try again when you're online.".into(),
        UpdateCheckStatus::ParseError => {
            format!("Could not read update information. ({raw})")
        }
        UpdateCheckStatus::ChannelError => {
            format!("Could not reach the update server. Try again later. ({raw})")
        }
        _ => raw.into(),
    }
}

pub fn download_and_verify(manifest: &UpdateManifest) -> Result<PathBuf> {
    let client = http_client()?;
    let dir = std::env::temp_dir()
        .join("win2ap-updates")
        .join(&manifest.version);
    fs::create_dir_all(&dir).context("create update temp dir")?;

    let sums_path = dir.join("SHA256SUMS.txt");
    let sums_text = fetch_text_url(&client, &manifest.sha256_sums_url)?;
    fs::write(&sums_path, &sums_text).context("write SHA256SUMS.txt")?;
    let sums = parse_sums(&sums_text)?;

    let setup_path = dir.join(&manifest.setup_file_name);
    download_to_path(
        &client,
        &manifest.setup_download_url,
        &setup_path,
    )
    .context("download setup exe")?;

    let expected = expected_hash_for(&sums, &manifest.setup_file_name)?;
    verify_file_sha256(&setup_path, expected)?;
    log_update(&format!(
        "verified setup {} for version {}",
        manifest.setup_file_name, manifest.version
    ));
    Ok(setup_path)
}

/// Schedules silent install and terminates the current process.
pub fn launch_upgrade_and_exit(setup_exe: &Path) -> Result<()> {
    let win2ap = installed_win2ap_exe();
    let batch = std::env::temp_dir().join("win2ap-apply-update.cmd");
    let mut file = fs::File::create(&batch).context("create update batch")?;
    writeln!(
        file,
        "@echo off\r\n\
         timeout /t 2 /nobreak >nul\r\n\
         \"{setup}\" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART\r\n\
         start \"\" \"{win2ap}\"\r\n",
        setup = setup_exe.display(),
        win2ap = win2ap.display()
    )?;
    drop(file);

    Command::new("cmd")
        .args(["/c", "start", "", "/min", &batch.to_string_lossy()])
        .spawn()
        .context("spawn update batch")?;

    log_update(&format!("scheduled install via {}", batch.display()));
    Ok(())
}

pub fn apply_update(manifest: &UpdateManifest) -> Result<()> {
    let setup = download_and_verify(manifest)?;
    launch_upgrade_and_exit(&setup)?;
    std::process::exit(0);
}

fn log_update(line: &str) {
    let path = AppPaths::log_file();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[update] {line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{AppSettings, UpdateCheckStatus};

    #[test]
    fn backoff_after_three_failures() {
        let mut s = AppSettings::default();
        s.update_failure_streak = 3;
        assert!(backoff_hours(3) >= 1.0);
        s.update_last_check_at = Some(Utc::now().to_rfc3339());
        assert!(!should_run_automatic_check(&s));
    }

    #[test]
    fn backoff_caps_at_one_week() {
        assert_eq!(backoff_hours(20), 168.0);
    }

    #[test]
    fn classify_offline_vs_channel() {
        assert_eq!(
            classify_fetch_error_message("dns error: No such host"),
            UpdateCheckStatus::Offline
        );
        assert_eq!(
            classify_fetch_error_message("latest release is a draft"),
            UpdateCheckStatus::ChannelError
        );
        assert_eq!(
            classify_fetch_error_message("parse JSON body"),
            UpdateCheckStatus::ParseError
        );
    }
}