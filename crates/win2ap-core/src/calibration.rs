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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_diagnosis: Option<String>,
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
            last_diagnosis: None,
            updated_at: None,
        }
    }
}

/// Playout target (frames) matching [`StabilityController::prebuffer_frames`] at session end.
pub fn effective_target_stash_frames(
    profile: &EffectiveStreamProfile,
    persisted_extra_prebuffer: i32,
    metrics: &StreamMetrics,
    final_tier: u8,
) -> u32 {
    let max_prebuffer = (profile.prebuffer_frames + 6).min(16);
    let jitter = metrics.jitter_margin_frames_from_capture();
    let mut v = profile.prebuffer_frames + persisted_extra_prebuffer.clamp(0, 6) + jitter;
    if profile.stability_adapt {
        if final_tier >= 2 {
            v += 4;
        } else if final_tier >= 1 {
            v += 2;
        }
    }
    v.min(max_prebuffer).max(1) as u32
}

pub fn session_was_stressed(
    metrics: &StreamMetrics,
    effective_target: u32,
    final_tier: u8,
) -> bool {
    if final_tier >= 1 {
        return true;
    }
    if metrics.underrun_full_count() > 0 {
        return true;
    }
    if metrics.capture_idle_count() >= 3 {
        return true;
    }
    if metrics.underrun_low_count() >= 12 {
        return true;
    }
    if let Some(min) = metrics.stash_min_frames() {
        if min + 3 < effective_target {
            return true;
        }
    }
    false
}

fn diagnosis_allows_prebuffer_learn(diagnosis: &str) -> bool {
    matches!(
        diagnosis,
        "healthy" | "playout_underrun" | "clock_drift" | ""
    )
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
        self.recommended_extra_prebuffer_frames =
            self.recommended_extra_prebuffer_frames.clamp(0, max);
    }

    /// End-of-session learning from metrics and final tier.
    pub fn apply_session_result(
        &mut self,
        profile: &EffectiveStreamProfile,
        metrics: &StreamMetrics,
        final_tier: u8,
        effective_target_stash_frames: u32,
    ) {
        self.last_tier = final_tier;
        self.capture_interval_p95_ms = metrics.capture_interval_p95_stable_ms();
        let diagnosis = metrics.last_diagnosis().to_string();
        self.last_diagnosis = Some(diagnosis.clone());
        let healthy =
            metrics.session_healthy_for_calibration(effective_target_stash_frames, final_tier);
        self.last_session_healthy = healthy;
        let learn_prebuffer = diagnosis_allows_prebuffer_learn(&diagnosis);

        if healthy {
            if self.recommended_extra_prebuffer_frames > 0 {
                self.recommended_extra_prebuffer_frames -= 1;
            }
        } else if learn_prebuffer
            && session_was_stressed(metrics, effective_target_stash_frames, final_tier)
        {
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
        for _ in 0..5 {
            m.record_stash_frames(9);
        }
        let effective = effective_target_stash_frames(&balanced_profile(), 3, &m, 0);
        cal.apply_session_result(&balanced_profile(), &m, 0, effective);
        assert_eq!(cal.recommended_extra_prebuffer_frames, 2);
    }

    #[test]
    fn underrun_increases_extra_capped() {
        let mut cal = StabilityCalibration::default();
        let mut m = StreamMetrics::default();
        m.record_underrun_full();
        for _ in 0..4 {
            let effective = effective_target_stash_frames(
                &balanced_profile(),
                cal.recommended_extra_prebuffer_frames,
                &m,
                1,
            );
            cal.apply_session_result(&balanced_profile(), &m, 1, effective);
        }
        assert!(cal.recommended_extra_prebuffer_frames <= 4);
    }

    #[test]
    fn low_stash_only_increases_extra() {
        let mut cal = StabilityCalibration::default();
        let mut m = StreamMetrics::default();
        for _ in 0..15 {
            m.record_underrun_low();
        }
        m.record_stash_frames(3);
        let effective = effective_target_stash_frames(&balanced_profile(), 0, &m, 1);
        assert!(effective >= 9);
        cal.apply_session_result(&balanced_profile(), &m, 1, effective);
        assert_eq!(cal.recommended_extra_prebuffer_frames, 1);
        assert!(!cal.last_session_healthy);
    }

    #[test]
    fn stash_min_13_not_healthy_against_effective_9() {
        let mut m = StreamMetrics::default();
        m.record_stash_frames(13);
        assert!(m.session_healthy_for_calibration(7, 0));
        assert!(m.session_healthy_for_calibration(9, 0));
        m.record_stash_frames(2);
        assert!(!m.session_healthy_for_calibration(9, 0));
    }

    #[test]
    fn effective_target_includes_tier_and_jitter() {
        let mut m = StreamMetrics::default();
        m.record_capture_frame_emitted();
        std::thread::sleep(std::time::Duration::from_millis(15));
        m.record_capture_frame_emitted();
        std::thread::sleep(std::time::Duration::from_millis(15));
        m.record_capture_frame_emitted();
        let t = effective_target_stash_frames(&balanced_profile(), 1, &m, 1);
        assert!(t >= 10);
    }

    #[test]
    fn persist_p95_on_apply() {
        let mut cal = StabilityCalibration::default();
        let mut m = StreamMetrics::default();
        m.record_capture_frame_emitted();
        std::thread::sleep(std::time::Duration::from_millis(12));
        m.record_capture_frame_emitted();
        cal.apply_session_result(&balanced_profile(), &m, 0, 7);
        assert!(cal.capture_interval_p95_ms.is_some());
    }

    #[test]
    fn stall_does_not_raise_extra_prebuffer() {
        let mut cal = StabilityCalibration::default();
        let mut m = StreamMetrics::default();
        m.record_underrun_full();
        m.record_capture_idle();
        m.record_capture_idle();
        m.record_capture_idle();
        m.set_last_diagnosis("capture_stall");
        m.set_capture_thread_alive(false);
        let effective = effective_target_stash_frames(&balanced_profile(), 0, &m, 1);
        cal.apply_session_result(&balanced_profile(), &m, 1, effective);
        assert_eq!(cal.recommended_extra_prebuffer_frames, 0);
        assert_eq!(cal.last_diagnosis.as_deref(), Some("capture_stall"));
        assert!(!cal.last_session_healthy);
    }
}
