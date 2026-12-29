use crate::calibration::StabilityCalibration;
use crate::discovery::RaopReceiver;
use crate::firewall;
use crate::paths::AppPaths;
use crate::profile::{EffectiveStreamProfile, StreamingProfileResolver};
use crate::speaker::{speaker_id, SpeakerPrefs, DEFAULT_MAX_CONCURRENT_SPEAKERS};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_device_id: Option<String>,
    #[serde(default = "default_receive_port")]
    pub listen_port: u16,
}

fn default_receive_port() -> u16 {
    7000
}

/// Apple TV MRP output routing (AirPods over TV Bluetooth). See specs/013-atv-headphone-route.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtvHeadphoneRouteSettings {
    #[serde(default)]
    pub enabled: bool,
    /// When set, only this `host:port` speaker row is routed (e.g. Heimkino).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple_tv_speaker_id: Option<String>,
    /// MRP `set_output_devices` identifiers (from `atv_route_spike outputs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output_device_uids: Vec<String>,
    /// If true, MRP failure blocks stream start; default soft-fail.
    #[serde(default)]
    pub strict: bool,
}

impl Default for AtvHeadphoneRouteSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            apple_tv_speaker_id: None,
            output_device_uids: Vec::new(),
            strict: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum UpdateCheckMode {
    #[default]
    Automatic,
    Manual,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub enum UpdateCheckStatus {
    UpToDate,
    UpdateAvailable,
    Offline,
    ChannelError,
    ParseError,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_receiver_host: Option<String>,
    #[serde(default = "default_port")]
    pub last_receiver_port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_receiver_name: Option<String>,
    #[serde(default)]
    pub mute_local_speakers: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render_device_id: Option<String>,
    #[serde(default = "default_virtual")]
    pub use_virtual_output: bool,
    #[serde(default = "default_preset")]
    pub streaming_quality_preset: String,
    #[serde(default = "default_delay")]
    pub playback_delay_ms: i32,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default)]
    pub show_in_taskbar: bool,
    #[serde(default)]
    pub audio_routing_onboarding_dismissed: bool,
    #[serde(default)]
    pub update_check_mode: UpdateCheckMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_last_check_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_last_status: Option<UpdateCheckStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_offered_version: Option<String>,
    #[serde(default)]
    pub update_failure_streak: u32,
    #[serde(default)]
    pub stability_calibration: StabilityCalibration,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub firewall_declined_hosts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub firewall_allowed_hosts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty", alias = "rooms")]
    pub speakers: Vec<SpeakerPrefs>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        alias = "defaultRoomIds"
    )]
    pub default_speaker_ids: Vec<String>,
    #[serde(default = "default_max_speakers", alias = "maxConcurrentRooms")]
    pub max_concurrent_speakers: u32,
    #[serde(default)]
    pub receive: ReceiveSettings,
    #[serde(default)]
    pub atv_headphone_route: AtvHeadphoneRouteSettings,
}

fn default_max_speakers() -> u32 {
    DEFAULT_MAX_CONCURRENT_SPEAKERS as u32
}

fn default_port() -> u16 {
    7000
}
fn default_virtual() -> bool {
    true
}
fn default_preset() -> String {
    "balanced".into()
}
fn default_delay() -> i32 {
    StreamingProfileResolver::DEFAULT_DELAY_MS
}

impl AppSettings {
    pub fn load() -> Self {
        let path = AppPaths::settings_file();
        let mut s = if path.is_file() {
            match fs::read_to_string(&path) {
                Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
                Err(_) => Self::default(),
            }
        } else {
            Self::default()
        };
        s.migrate_speakers_from_last_receiver();
        s.normalize();
        s
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = AppPaths::settings_file();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)?;
        fs::write(path, text)
    }

    pub fn normalize(&mut self) {
        if !StreamingProfileResolver::is_valid_preset(&self.streaming_quality_preset) {
            self.streaming_quality_preset = "balanced".into();
        }
        if !StreamingProfileResolver::is_valid_delay(self.playback_delay_ms) {
            self.playback_delay_ms = StreamingProfileResolver::DEFAULT_DELAY_MS;
        }
        self.stability_calibration
            .recommended_extra_prebuffer_frames = self
            .stability_calibration
            .recommended_extra_prebuffer_frames
            .clamp(0, 6);
        // Tray-only app; legacy C# optional taskbar window is not used in Rust.
        self.show_in_taskbar = false;
        self.max_concurrent_speakers = self
            .max_concurrent_speakers
            .clamp(1, DEFAULT_MAX_CONCURRENT_SPEAKERS as u32);
        for speaker in &mut self.speakers {
            speaker.volume_percent = speaker.volume_percent.min(100);
            if let Some(ref q) = speaker.quality_preset {
                if !StreamingProfileResolver::is_valid_preset(q) {
                    speaker.quality_preset = None;
                }
            }
            if let Some(d) = speaker.playback_delay_ms {
                if !StreamingProfileResolver::is_valid_delay(d) {
                    speaker.playback_delay_ms = None;
                }
            }
        }
    }

    fn migrate_speakers_from_last_receiver(&mut self) {
        if !self.speakers.is_empty() {
            return;
        }
        if let Some(host) = self.last_receiver_host.clone() {
            let id = speaker_id(&host, self.last_receiver_port);
            let name = self
                .last_receiver_name
                .clone()
                .unwrap_or_else(|| host.clone());
            let mut speaker = SpeakerPrefs::new(id, name);
            speaker.selected = true;
            self.speakers.push(speaker);
        }
    }

    pub fn max_concurrent_speakers_usize(&self) -> usize {
        self.max_concurrent_speakers as usize
    }

    pub fn profile_for_speaker(&self, speaker: &SpeakerPrefs) -> EffectiveStreamProfile {
        let mut view = self.clone();
        if let Some(ref q) = speaker.quality_preset {
            view.streaming_quality_preset = q.clone();
        }
        if let Some(d) = speaker.playback_delay_ms {
            view.playback_delay_ms = d;
        }
        StreamingProfileResolver::resolve(&view, None)
    }

    pub fn merge_discovered_receivers(&mut self, discovered: &[RaopReceiver]) {
        for r in discovered {
            let id = speaker_id(&r.host, r.port);
            if let Some(existing) = self.speakers.iter_mut().find(|x| x.id == id) {
                existing.display_name = r.name.clone();
            } else {
                self.speakers.push(SpeakerPrefs::new(id, &r.name));
            }
        }
    }

    pub fn duplicate_display_names(&self) -> Vec<String> {
        let mut counts = std::collections::HashMap::<String, usize>::new();
        for r in &self.speakers {
            *counts.entry(r.display_name.clone()).or_insert(0) += 1;
        }
        counts
            .into_iter()
            .filter(|(_, c)| *c > 1)
            .map(|(n, _)| n)
            .collect()
    }

    pub fn selected_stream_targets(
        &self,
        discovered: &[RaopReceiver],
    ) -> Vec<(SpeakerPrefs, String, u16)> {
        let mut out = Vec::new();
        for speaker in self.speakers.iter().filter(|r| r.selected && !r.hidden) {
            if let Some(r) = discovered
                .iter()
                .find(|d| speaker_id(&d.host, d.port) == speaker.id)
            {
                out.push((speaker.clone(), r.host.clone(), r.port));
            }
        }
        out
    }

    pub fn copy_from(&mut self, other: &AppSettings) {
        *self = other.clone();
    }

    pub fn should_offer_firewall(&self, host: &str) -> bool {
        if self.firewall_declined_hosts.iter().any(|h| h == host) {
            return false;
        }
        if self.firewall_allowed_hosts.iter().any(|h| h == host) {
            return false;
        }
        !firewall::receiver_has_inbound_rule(host)
    }

    pub fn decline_firewall_for(&mut self, host: &str) {
        if !self.firewall_declined_hosts.iter().any(|h| h == host) {
            self.firewall_declined_hosts.push(host.to_string());
        }
    }

    pub fn note_firewall_allowed(&mut self, host: &str) {
        if !self.firewall_allowed_hosts.iter().any(|h| h == host) {
            self.firewall_allowed_hosts.push(host.to_string());
        }
        self.firewall_declined_hosts.retain(|h| h != host);
    }

    pub fn firewall_status_for_host(&self, host: &str) -> FirewallHostStatus {
        if self.firewall_allowed_hosts.iter().any(|h| h == host)
            || firewall::receiver_has_inbound_rule(host)
        {
            FirewallHostStatus::Allowed
        } else if self.firewall_declined_hosts.iter().any(|h| h == host) {
            FirewallHostStatus::Declined
        } else {
            FirewallHostStatus::NotSet
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirewallHostStatus {
    Allowed,
    Declined,
    NotSet,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_json_camel_case() {
        let s = AppSettings {
            last_receiver_host: Some("192.168.1.1".into()),
            playback_delay_ms: 80,
            use_virtual_output: true,
            ..Default::default()
        };
        let j = serde_json::to_string(&s).unwrap();
        assert!(j.contains("useVirtualOutput"));
        let back: AppSettings = serde_json::from_str(&j).unwrap();
        assert_eq!(back.playback_delay_ms, 80);
    }

    fn sample_valid() -> AppSettings {
        AppSettings {
            streaming_quality_preset: "fidelity".into(),
            playback_delay_ms: 200,
            show_in_taskbar: true,
            ..Default::default()
        }
    }

    #[test]
    fn normalize_resets_invalid_preset() {
        let mut s = sample_valid();
        s.streaming_quality_preset = "ultra".into();
        s.normalize();
        assert_eq!(s.streaming_quality_preset, "balanced");
    }

    #[test]
    fn normalize_resets_invalid_delay_too_low() {
        let mut s = sample_valid();
        s.playback_delay_ms = 29;
        s.normalize();
        assert_eq!(
            s.playback_delay_ms,
            StreamingProfileResolver::DEFAULT_DELAY_MS
        );
    }

    #[test]
    fn normalize_resets_invalid_delay_too_high() {
        let mut s = sample_valid();
        s.playback_delay_ms = 501;
        s.normalize();
        assert_eq!(
            s.playback_delay_ms,
            StreamingProfileResolver::DEFAULT_DELAY_MS
        );
    }

    #[test]
    fn normalize_keeps_valid_preset_and_delay() {
        let mut s = sample_valid();
        s.normalize();
        assert_eq!(s.streaming_quality_preset, "fidelity");
        assert_eq!(s.playback_delay_ms, 200);
    }

    #[test]
    fn normalize_forces_show_in_taskbar_false() {
        let mut s = sample_valid();
        assert!(s.show_in_taskbar);
        s.normalize();
        assert!(!s.show_in_taskbar);
    }

    #[test]
    fn normalize_preset_case_insensitive_valid() {
        let mut s = sample_valid();
        s.streaming_quality_preset = "STABLE".into();
        s.normalize();
        assert_eq!(s.streaming_quality_preset, "STABLE");
    }

    #[test]
    fn stability_calibration_json_roundtrip_camel_case() {
        let s = AppSettings {
            stability_calibration: crate::calibration::StabilityCalibration {
                recommended_extra_prebuffer_frames: 3,
                capture_interval_p95_ms: Some(9.5),
                ..Default::default()
            },
            ..Default::default()
        };
        let j = serde_json::to_string(&s).unwrap();
        assert!(j.contains("stabilityCalibration"));
        assert!(j.contains("recommendedExtraPrebufferFrames"));
        assert!(j.contains("captureIntervalP95Ms"));
        let back: AppSettings = serde_json::from_str(&j).unwrap();
        assert_eq!(
            back.stability_calibration
                .recommended_extra_prebuffer_frames,
            3
        );
    }

    #[test]
    fn migrate_last_receiver_into_speakers() {
        let mut s = AppSettings {
            last_receiver_host: Some("192.168.1.5".into()),
            last_receiver_port: 7000,
            last_receiver_name: Some("Kitchen".into()),
            ..Default::default()
        };
        s.migrate_speakers_from_last_receiver();
        assert_eq!(s.speakers.len(), 1);
        assert_eq!(s.speakers[0].id, "192.168.1.5:7000");
        assert!(s.speakers[0].selected);
    }

    #[test]
    fn deserialize_legacy_rooms_key() {
        let json = r#"{"rooms":[{"id":"10.0.0.1:7000","displayName":"TV","selected":true}]}"#;
        let s: AppSettings = serde_json::from_str(json).unwrap();
        assert_eq!(s.speakers.len(), 1);
        assert_eq!(s.speakers[0].display_name, "TV");
    }

    #[test]
    fn normalize_clamps_calibration_extra_to_schema_max() {
        let mut s = AppSettings::default();
        s.stability_calibration.recommended_extra_prebuffer_frames = 99;
        s.normalize();
        assert_eq!(
            s.stability_calibration.recommended_extra_prebuffer_frames,
            6
        );
    }
}
