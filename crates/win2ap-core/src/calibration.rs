use crate::profile::EffectiveStreamProfile;
use crate::stream_metrics::StreamMetrics;
use std::time::{SystemTime, UNIX_EPOCH};

/// Persisted per-machine stability hints (local settings only).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StabilityCalibration {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub recommended_extra_prebuffer_frames: i32,
    #[serde(default)]
    pub last_tier: u8,
    #[serde(default)]
    pub last_session_healthy: bool,
    #[serde(default)]
    pub capture_interval_p95_ms: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

fn schema_version() -> u32 {
    1
}

impl Default for StabilityCalibration {
    fn default() -> Self {
        Self {
            schema_version: 1,
            recommended_extra_prebuffer_frames: 0,
            last_tier: 0,
            last_session_healthy: true,
            capture_interval_p95_ms: None,
            updated_at: None,
        }
    }
}

impl StabilityCalibration {
    pub fn max_extra_prebuffer_for_preset(preset: &str) -> i32 {
        match preset {
            "stable" => 6,
            "fidelity" => 2,
            _ => 4,
        }
    }

    pub fn clamp_extra_for_profile(&mut self, profile: &EffectiveStreamProfile) {
        let max = Self::max_extra_prebuffer_for_preset(&profile.quality_preset);
        self.recommended_extra_prebuffer_frames = self
            .recommended_extra_prebuffer_frames
            .clamp(0, max);
    }

    /// End-of-session learning from metrics and final tier.
    pub fn apply_session_result(
        &mut self,
        profile: &EffectiveStreamProfile,
        metrics: &StreamMetrics,
        final_tier: u8,
        target_stash_frames: u32,
    ) {
        self.last_tier = final_tier;
        self.capture_interval_p95_ms = metrics.capture_interval_p95_ms();
        let healthy = metrics.session_healthy_for_calibration(target_stash_frames);
        self.last_session_healthy = healthy;

        if healthy {
            if self.recommended_extra_prebuffer_frames > 0 {
                self.recommended_extra_prebuffer_frames -= 1;
            }
        } else if metrics.underrun_full_count() > 0 || metrics.capture_idle_count() >= 3 {
            self.recommended_extra_prebuffer_frames += 1;
        }

        self.clamp_extra_for_profile(profile);
        self.updated_at = Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs().to_string())
                .unwrap_or_else(|_| "0".into()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{EffectiveStreamProfile, OverrideSource};

    fn balanced_profile() -> EffectiveStreamProfile {
        EffectiveStreamProfile {
            quality_preset: "balanced".into(),
            playback_delay_ms: 80,
            latency_frames: 4410,
            prebuffer_frames: 7,
            rtp_buffer_packets: 120,
            stability_adapt: true,
            delay_source: OverrideSource::Default,
            quality_source: OverrideSource::Default,
        }
    }

    #[test]
    fn healthy_session_decays_extra() {
        let mut cal = StabilityCalibration {
            recommended_extra_prebuffer_frames: 3,
            ..Default::default()
        };
        let mut m = StreamMetrics::default();
        m.record_stash_frames(7);
        cal.apply_session_result(&balanced_profile(), &m, 0, 7);
        assert_eq!(cal.recommended_extra_prebuffer_frames, 2);
    }

    #[test]
    fn underrun_increases_extra_capped() {
        let mut cal = StabilityCalibration::default();
        let mut m = StreamMetrics::default();
        m.record_underrun_full();
        for _ in 0..4 {
            cal.apply_session_result(&balanced_profile(), &m, 1, 7);
        }
        assert!(cal.recommended_extra_prebuffer_frames <= 4);
    }
}