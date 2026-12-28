use crate::health::HealthEpisode;
use crate::profile::EffectiveStreamProfile;
use std::time::{Duration, Instant};

const PCM_FRAME_BYTES: usize = 352 * 2 * 2;

pub struct StabilityController {
    base_latency_frames: i32,
    base_prebuffer_frames: i32,
    base_stream_flush_ms: i32,
    max_latency_frames: i32,
    adapt: bool,
    tier: u8,
    stress: Vec<(Instant, &'static str)>,
    tier1_times: Vec<Instant>,
    reconnect_attempt: u32,
}

impl StabilityController {
    pub fn new(profile: &EffectiveStreamProfile) -> Self {
        let max = profile.latency_frames * 6;
        Self {
            base_latency_frames: profile.latency_frames,
            base_prebuffer_frames: profile.prebuffer_frames,
            base_stream_flush_ms: 20,
            max_latency_frames: max,
            adapt: profile.stability_adapt,
            tier: 0,
            stress: Vec::new(),
            tier1_times: Vec::new(),
            reconnect_attempt: 0,
        }
    }

    pub fn tier(&self) -> u8 {
        self.tier
    }

    pub fn effective_latency_frames(&self) -> i32 {
        if !self.adapt || self.tier == 0 {
            return self.base_latency_frames;
        }
        let mult = if self.tier >= 2 { 1.5 } else { 1.25 };
        let v = (self.base_latency_frames as f64 * mult).round() as i32;
        v.min(self.max_latency_frames)
    }

    pub fn prebuffer_frames(&self) -> i32 {
        let base = self.base_prebuffer_frames;
        if !self.adapt {
            return base;
        }
        if self.tier >= 2 {
            return (base + 4).min(12);
        }
        if self.tier >= 1 {
            return (base + 2).min(12);
        }
        base
    }

    pub fn prebuffer_bytes(&self) -> usize {
        PCM_FRAME_BYTES * self.prebuffer_frames() as usize
    }

    pub fn stream_flush_ms(&self) -> i32 {
        if self.adapt && self.tier >= 2 {
            30
        } else {
            self.base_stream_flush_ms
        }
    }

    pub fn record_stress(&mut self, kind: &'static str) -> Option<String> {
        if !self.adapt {
            return None;
        }
        let now = Instant::now();
        self.stress.push((now, kind));
        let cutoff = now - Duration::from_secs(60);
        self.stress.retain(|e| e.0 >= cutoff);
        self.evaluate_tier_up(now)
    }

    fn evaluate_tier_up(&mut self, now: Instant) -> Option<String> {
        let pressure = self
            .stress
            .iter()
            .filter(|e| {
                matches!(
                    e.1,
                    "rtp_backpressure" | "pcm_backpressure" | "pcm_underrun" | "pcm_drop"
                )
            })
            .count();
        let disconnects = self.stress.iter().filter(|e| e.1 == "disconnect").count();
        let reconnects = self.stress.iter().filter(|e| e.1 == "reconnecting").count();
        self.tier1_times.retain(|t| now.duration_since(*t) < Duration::from_secs(600));
        let promotions = self.tier1_times.len();

        if self.tier < 2 && (reconnects >= 3 || promotions >= 2) {
            return self.apply_tier(2);
        }
        if self.tier < 1 && (pressure >= 3 || disconnects >= 1) {
            self.tier1_times.push(now);
            return self.apply_tier(1);
        }
        None
    }

    pub fn evaluate_tier_down(&mut self) -> Option<String> {
        if !self.adapt || self.tier == 0 {
            return None;
        }
        let now = Instant::now();
        let recent = self
            .stress
            .iter()
            .any(|e| now.duration_since(e.0) < Duration::from_secs(600));
        if !recent {
            return self.apply_tier(self.tier - 1);
        }
        None
    }

    fn apply_tier(&mut self, tier: u8) -> Option<String> {
        if self.tier == tier {
            return None;
        }
        self.tier = tier;
        Some(HealthEpisode::StabilityTier.format_line(&format!("tier={tier} reason=adaptive")))
    }

    pub fn reconnect_delay_ms(&self) -> u64 {
        let exp = self.reconnect_attempt.min(4);
        let delay = 750.0 * 2f64.powi(exp as i32);
        delay.min(8000.0) as u64
    }

    pub fn next_reconnect_attempt(&mut self) -> u32 {
        self.reconnect_attempt += 1;
        self.reconnect_attempt
    }

    pub fn reset_reconnect(&mut self) {
        self.reconnect_attempt = 0;
    }

    pub fn set_adapt_enabled(&mut self, enabled: bool) {
        self.adapt = enabled;
        if !enabled {
            self.tier = 0;
        }
    }

    pub const MAX_RECONNECT: u32 = 40;

    /// Test-only helpers (compiled only for unit tests in this crate).
    #[cfg(test)]
    pub(crate) fn test_set_tier(&mut self, tier: u8) {
        self.tier = tier;
    }

    #[cfg(test)]
    pub(crate) fn test_clear_stress(&mut self) {
        self.stress.clear();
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
            prebuffer_frames: 2,
            rtp_buffer_packets: 4,
            stability_adapt: true,
            delay_source: OverrideSource::Default,
            quality_source: OverrideSource::Default,
        }
    }

    #[test]
    fn tier_one_after_backpressure() {
        let mut c = StabilityController::new(&balanced_profile());
        for _ in 0..3 {
            c.record_stress("pcm_backpressure");
        }
        assert_eq!(c.tier(), 1);
    }

    #[test]
    fn reconnect_backoff_caps() {
        let mut c = StabilityController::new(&balanced_profile());
        c.reconnect_attempt = 10;
        assert!(c.reconnect_delay_ms() <= 8000);
    }

    #[test]
    fn fidelity_disables_adapt() {
        let mut profile = balanced_profile();
        profile.stability_adapt = false;
        let mut c = StabilityController::new(&profile);
        assert!(c.record_stress("disconnect").is_none());
        assert_eq!(c.tier(), 0);
    }

    #[test]
    fn tier_two_after_three_reconnecting() {
        let mut c = StabilityController::new(&balanced_profile());
        for _ in 0..3 {
            c.record_stress("reconnecting");
        }
        assert_eq!(c.tier(), 2);
    }

    #[test]
    fn tier_two_after_two_tier_one_promotion_events() {
        let mut c = StabilityController::new(&balanced_profile());
        c.record_stress("disconnect");
        assert_eq!(c.tier(), 1);
        c.test_set_tier(0);
        c.record_stress("disconnect");
        assert_eq!(c.tier(), 1);
        c.record_stress("pcm_backpressure");
        assert_eq!(c.tier(), 2);
    }

    #[test]
    fn evaluate_tier_down_when_stress_window_clear() {
        let mut c = StabilityController::new(&balanced_profile());
        c.test_set_tier(2);
        c.test_clear_stress();
        assert!(c.evaluate_tier_down().is_some());
        assert_eq!(c.tier(), 1);
        c.test_set_tier(1);
        c.test_clear_stress();
        assert!(c.evaluate_tier_down().is_some());
        assert_eq!(c.tier(), 0);
    }

    #[test]
    fn evaluate_tier_down_skips_while_recent_stress() {
        let mut c = StabilityController::new(&balanced_profile());
        c.record_stress("disconnect");
        assert_eq!(c.tier(), 1);
        assert!(c.evaluate_tier_down().is_none());
        assert_eq!(c.tier(), 1);
    }

    #[test]
    fn effective_latency_frames_by_tier() {
        let mut c = StabilityController::new(&balanced_profile());
        assert_eq!(c.effective_latency_frames(), 4410);
        c.test_set_tier(1);
        assert_eq!(c.effective_latency_frames(), 5513);
        c.test_set_tier(2);
        assert_eq!(c.effective_latency_frames(), 6615);
    }

    #[test]
    fn prebuffer_frames_by_tier() {
        let mut c = StabilityController::new(&balanced_profile());
        assert_eq!(c.prebuffer_frames(), 2);
        c.test_set_tier(1);
        assert_eq!(c.prebuffer_frames(), 4);
        c.test_set_tier(2);
        assert_eq!(c.prebuffer_frames(), 6);
    }

    #[test]
    fn reconnect_delay_ms_progression() {
        let delays = |attempt: u32| {
            let mut c = StabilityController::new(&balanced_profile());
            c.reconnect_attempt = attempt;
            c.reconnect_delay_ms()
        };
        assert_eq!(delays(0), 750);
        assert_eq!(delays(1), 1500);
        assert_eq!(delays(2), 3000);
        assert_eq!(delays(3), 6000);
        assert_eq!(delays(4), 8000);
        assert_eq!(delays(10), 8000);
    }

    #[test]
    fn adapt_disabled_keeps_base_latency_and_prebuffer() {
        let mut profile = balanced_profile();
        profile.stability_adapt = false;
        let mut c = StabilityController::new(&profile);
        c.test_set_tier(2);
        assert_eq!(c.effective_latency_frames(), 4410);
        assert_eq!(c.prebuffer_frames(), 2);
        assert_eq!(c.stream_flush_ms(), 20);
    }

    #[test]
    fn tier_two_increases_stream_flush_ms() {
        let mut c = StabilityController::new(&balanced_profile());
        c.test_set_tier(2);
        assert_eq!(c.stream_flush_ms(), 30);
    }
}