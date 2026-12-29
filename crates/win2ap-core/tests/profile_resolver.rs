//! Table-driven integration coverage for streaming profile resolution.

#[path = "fixtures/profile.rs"]
mod profile_fixtures;

use profile_fixtures::{
    run_delay_validity_table, run_profile_resolve_table, DelayValidityCase, ProfileResolveCase,
};
use win2ap_core::profile::{OverrideSource, StreamingProfileResolver};
use win2ap_core::AppSettings;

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
            expected_prebuffer_frames: 7,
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
            expected_prebuffer_frames: 7,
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
            expected_prebuffer_frames: 7,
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
            expected_prebuffer_frames: 11,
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
            expected_prebuffer_frames: 11,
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
            expected_prebuffer_frames: 7,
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
    assert_eq!(
        StreamingProfileResolver::delay_ms_to_latency_frames(80),
        4410
    );
    assert_eq!(
        StreamingProfileResolver::delay_ms_to_latency_frames(200),
        11025
    );
}

#[test]
fn stable_preset_rtp_uses_quadruple_packet_floor() {
    let settings = AppSettings {
        playback_delay_ms: 80,
        streaming_quality_preset: "stable".into(),
        ..Default::default()
    };
    let stable = StreamingProfileResolver::resolve(&settings, None);
    // ms_to_packets(80) = 11 → stable rtp = max(44, 64) = 64
    assert_eq!(stable.rtp_buffer_packets, 64);

    let balanced_settings = AppSettings {
        streaming_quality_preset: "balanced".into(),
        ..settings
    };
    let balanced = StreamingProfileResolver::resolve(&balanced_settings, None);
    assert_eq!(balanced.rtp_buffer_packets, 120);
    assert_eq!(stable.prebuffer_frames, 11);
    assert_eq!(balanced.prebuffer_frames, 7);
}

#[test]
fn fidelity_rtp_matches_packet_count_for_delay() {
    let settings = AppSettings {
        streaming_quality_preset: "fidelity".into(),
        playback_delay_ms: 200,
        ..Default::default()
    };
    let p = StreamingProfileResolver::resolve(&settings, None);
    // ms_to_packets(200) = ceil(200/1000 * 44100/352) = 26
    assert_eq!(p.rtp_buffer_packets, 26);
    assert_eq!(p.prebuffer_frames, 1);
}

#[test]
fn summary_line_includes_sources() {
    let settings = AppSettings {
        playback_delay_ms: 80,
        streaming_quality_preset: "balanced".into(),
        ..Default::default()
    };
    let p = StreamingProfileResolver::resolve(&settings, None);
    let line = p.summary_line();
    assert!(line.contains("balanced"));
    assert!(line.contains("80"));
    assert!(line.contains("settings"));
}
