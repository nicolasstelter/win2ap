//! Shared helpers for table-driven integration tests under `tests/`.

use std::path::Path;
use std::sync::{Mutex, OnceLock};

use tempfile::TempDir;
use win2ap_core::profile::{
    EffectiveStreamProfile, OverrideSource, StreamProfileOverrides, StreamingProfileResolver,
};
use win2ap_core::AppSettings;

static ENV_TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

/// Hold while mutating process environment in tests (e.g. future `WIN2AP_DATA_DIR`).
pub fn env_test_lock() -> std::sync::MutexGuard<'static, ()> {
    ENV_TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .expect("env test lock poisoned")
}

/// Fresh temporary directory for isolated file I/O scenarios.
pub fn isolated_temp_dir() -> TempDir {
    tempfile::tempdir().expect("create tempdir")
}

/// Writes `contents` into `dir` / `name` and returns the file path.
pub fn write_temp_file(dir: &Path, name: &str, contents: &str) -> std::path::PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, contents).expect("write temp file");
    path
}

/// One row in a profile resolver table suite.
#[derive(Debug, Clone)]
pub struct ProfileResolveCase {
    pub label: &'static str,
    pub settings_delay_ms: i32,
    pub settings_preset: &'static str,
    pub cli_delay_ms: Option<i32>,
    pub cli_quality: Option<&'static str>,
    pub expected_delay_ms: i32,
    pub expected_delay_source: OverrideSource,
    pub expected_quality: &'static str,
    pub expected_quality_source: OverrideSource,
    pub expected_prebuffer_frames: i32,
    pub expected_stability_adapt: bool,
}

impl ProfileResolveCase {
    pub fn resolve(&self) -> EffectiveStreamProfile {
        let mut settings = AppSettings::default();
        settings.playback_delay_ms = self.settings_delay_ms;
        settings.streaming_quality_preset = self.settings_preset.to_string();

        let cli = match (self.cli_delay_ms, self.cli_quality) {
            (None, None) => None,
            _ => Some(StreamProfileOverrides {
                delay_ms: self.cli_delay_ms,
                quality_preset: self.cli_quality.map(String::from),
            }),
        };

        StreamingProfileResolver::resolve(&settings, cli.as_ref())
    }

    pub fn assert_matches(&self) {
        let profile = self.resolve();
        assert_eq!(
            profile.playback_delay_ms, self.expected_delay_ms,
            "{}: playback_delay_ms",
            self.label
        );
        assert_eq!(
            profile.delay_source, self.expected_delay_source,
            "{}: delay_source",
            self.label
        );
        assert_eq!(
            profile.quality_preset, self.expected_quality,
            "{}: quality_preset",
            self.label
        );
        assert_eq!(
            profile.quality_source, self.expected_quality_source,
            "{}: quality_source",
            self.label
        );
        assert_eq!(
            profile.prebuffer_frames, self.expected_prebuffer_frames,
            "{}: prebuffer_frames",
            self.label
        );
        assert_eq!(
            profile.stability_adapt, self.expected_stability_adapt,
            "{}: stability_adapt",
            self.label
        );
    }
}

/// Runs each case as its own sub-result so failures name the table row.
pub fn run_profile_resolve_table(cases: &[ProfileResolveCase]) {
    for case in cases {
        case.assert_matches();
    }
}

#[derive(Debug, Clone)]
pub struct DelayValidityCase {
    pub delay_ms: i32,
    pub valid: bool,
}

pub fn run_delay_validity_table(cases: &[DelayValidityCase]) {
    for case in cases {
        assert_eq!(
            StreamingProfileResolver::is_valid_delay(case.delay_ms),
            case.valid,
            "delay_ms={}",
            case.delay_ms
        );
    }
}

#[derive(Debug, Clone)]
pub struct CredentialParseCase {
    pub label: &'static str,
    pub raw: &'static str,
    pub should_parse: bool,
}

pub fn run_credential_parse_table(cases: &[CredentialParseCase]) {
    use win2ap_core::parse_stored_credentials;

    for case in cases {
        let result = parse_stored_credentials(case.raw);
        assert_eq!(
            result.is_ok(),
            case.should_parse,
            "{}: expected parse ok={}",
            case.label,
            case.should_parse
        );
    }
}