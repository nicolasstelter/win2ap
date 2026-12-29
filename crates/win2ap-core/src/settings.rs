use crate::calibration::StabilityCalibration;
use crate::firewall;
use crate::paths::AppPaths;
use crate::profile::StreamingProfileResolver;
use serde::{Deserialize, Serialize};
use std::fs;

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
        self.stability_calibration.recommended_extra_prebuffer_frames = self
            .stability_calibration
            .recommended_extra_prebuffer_frames
            .clamp(0, 6);
        // Tray-only app; legacy C# optional taskbar window is not used in Rust.
        self.show_in_taskbar = false;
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
            back.stability_calibration.recommended_extra_prebuffer_frames,
            3
        );
    }

    #[test]
    fn normalize_clamps_calibration_extra_to_schema_max() {
        let mut s = AppSettings::default();
        s.stability_calibration.recommended_extra_prebuffer_frames = 99;
        s.normalize();
        assert_eq!(s.stability_calibration.recommended_extra_prebuffer_frames, 6);
    }
}