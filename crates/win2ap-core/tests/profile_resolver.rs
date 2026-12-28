//! Table-driven integration coverage for streaming profile resolution.

mod fixtures;

use fixtures::{
    run_delay_validity_table, run_profile_resolve_table, DelayValidityCase, ProfileResolveCase,
};
use win2ap_core::profile::{OverrideSource, StreamingProfileResolver};

#[test]
fn profile_resolver_precedence_and_presets_table() {
    run_profile_resolve_table(&[
        ProfileResolveCase {
            label: "defaults_balanced",
            settings_delay_ms: 80,
            settings_preset: "balanced",
            cli_delay_ms: None,
            cli_quality: None,
            expected_delay_ms: 80,
            expected_delay_source: OverrideSource::Settings,
            expected_quality: "balanced",
            expected_quality_source: OverrideSource::Settings,
            expected_prebuffer_frames: 6,
            expected_stability_adapt: true,
        },
        ProfileResolveCase {
            label: "cli_delay_overrides_settings",
            settings_delay_ms: 100,
            settings_preset: "balanced",
            cli_delay_ms: Some(120),
            cli_quality: None,
            expected_delay_ms: 120,
            expected_delay_source: OverrideSource::Cli,
            expected_quality: "balanced",
            expected_quality_source: OverrideSource::Settings,
            expected_prebuffer_frames: 6,
            expected_stability_adapt: true,
        },
        ProfileResolveCase {
            label: "invalid_cli_delay_uses_settings",
            settings_delay_ms: 200,
            settings_preset: "balanced",
            cli_delay_ms: Some(10),
            cli_quality: None,
            expected_delay_ms: 200,
            expected_delay_source: OverrideSource::Settings,
            expected_quality: "balanced",
            expected_quality_source: OverrideSource::Settings,
            expected_prebuffer_frames: 6,
            expected_stability_adapt: true,
        },
        ProfileResolveCase {
            label: "cli_quality_overrides_settings",
            settings_delay_ms: 80,
            settings_preset: "balanced",
            cli_delay_ms: None,
            cli_quality: Some("stable"),
            expected_delay_ms: 80,
            expected_delay_source: OverrideSource::Settings,
            expected_quality: "stable",
            expected_quality_source: OverrideSource::Cli,
            expected_prebuffer_frames: 6,
            expected_stability_adapt: true,
        },
        ProfileResolveCase {
            label: "invalid_cli_quality_uses_settings",
            settings_delay_ms: 80,
            settings_preset: "stable",
            cli_delay_ms: None,
            cli_quality: Some("ultra"),
            expected_delay_ms: 80,
            expected_delay_source: OverrideSource::Settings,
            expected_quality: "stable",
            expected_quality_source: OverrideSource::Settings,
            expected_prebuffer_frames: 6,
            expected_stability_adapt: true,
        },
        ProfileResolveCase {
            label: "invalid_settings_delay_falls_back_to_default",
            settings_delay_ms: 600,
            settings_preset: "balanced",
            cli_delay_ms: None,
            cli_quality: None,
            expected_delay_ms: StreamingProfileResolver::DEFAULT_DELAY_MS,
            expected_delay_source: OverrideSource::Default,
            expected_quality: "balanced",
            expected_quality_source: OverrideSource::Settings,
            expected_prebuffer_frames: 6,
            expected_stability_adapt: true,
        },
        ProfileResolveCase {
            label: "fidelity_preset",
            settings_delay_ms: 80,
            settings_preset: "fidelity",
            cli_delay_ms: None,
            cli_quality: None,
            expected_delay_ms: 80,
            expected_delay_source: OverrideSource::Settings,
            expected_quality: "fidelity",
            expected_quality_source: OverrideSource::Settings,
            expected_prebuffer_frames: 1,
            expected_stability_adapt: false,
        },
    ]);
}

#[test]
fn is_valid_delay_boundary_table() {
    run_delay_validity_table(&[
        DelayValidityCase {
            delay_ms: StreamingProfileResolver::MIN_DELAY_MS - 1,
            valid: false,
        },
        DelayValidityCase {
            delay_ms: StreamingProfileResolver::MIN_DELAY_MS,
            valid: true,
        },
        DelayValidityCase {
            delay_ms: StreamingProfileResolver::MAX_DELAY_MS,
            valid: true,
        },
        DelayValidityCase {
            delay_ms: StreamingProfileResolver::MAX_DELAY_MS + 1,
            valid: false,
        },
    ]);
}

#[test]
fn delay_ms_to_latency_frames_spot_values() {
    assert_eq!(StreamingProfileResolver::delay_ms_to_latency_frames(80), 4410);
    assert_eq!(StreamingProfileResolver::delay_ms_to_latency_frames(200), 11025);
}