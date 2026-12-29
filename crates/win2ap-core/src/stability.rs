use crate::calibration::StabilityCalibration;
use crate::health::HealthEpisode;
use crate::profile::EffectiveStreamProfile;
use crate::stream_metrics::StreamMetrics;
use iopp_ap::Backoff;
use std::time::{Duration, Instant};

const RECONNECT_BACKOFF: Backoff = Backoff::new(Duration::from_millis(750), Duration::from_secs(8));

const PCM_FRAME_BYTES: usize = 352 * 2 * 2;
const NOMINAL_FRAME_MS: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StressClass {
    PlayoutLocal,
    PlayoutUnderrun,
    Network,
    Ignore,
}

fn classify_stress(kind: &'static str) -> StressClass {
    match kind {
        "capture_starvation" | "pcm_drop" => StressClass::PlayoutLocal,
        "pcm_underrun" | "playout_low_stash" => StressClass::PlayoutUnderrun,
        "rtp_backpressure" | "disconnect" | "reconnecting" => StressClass::Network,
        "pcm_backpressure" => StressClass::PlayoutLocal,
        _ => StressClass::Ignore,
    }
}

pub struct StabilityController {
    base_prebuffer_frames: i32,
    machine_extra_prebuffer: i32,
    jitter_margin_frames: i32,
    max_prebuffer_frames: i32,
    adapt: bool,
    /// Virtual cable / extra capture jitter — promote tier sooner.
    aggressive_adapt: bool,
    tier: u8,
    stress: Vec<(Instant, &'static str)>,
    tier1_times: Vec<Instant>,
    reconnect_attempt: u32,
    calm_since: Option<Instant>,
}

impl StabilityController {
    pub fn new(
        profile: &EffectiveStreamProfile,
        machine_extra_prebuffer: i32,
        aggressive_adapt: bool,
    ) -> Self {
        let max_prebuffer = (profile.prebuffer_frames + 8).min(20);
        Self {
            base_prebuffer_frames: profile.prebuffer_frames,
            machine_extra_prebuffer: machine_extra_prebuffer.clamp(0, 6),
            jitter_margin_frames: 0,
            max_prebuffer_frames: max_prebuffer,
            adapt: profile.stability_adapt,
            aggressive_adapt,
            tier: 0,
            stress: Vec::new(),
            tier1_times: Vec::new(),
            reconnect_attempt: 0,
            calm_since: None,
        }
    }

    pub fn set_jitter_margin_frames(&mut self, margin: i32) {
        self.jitter_margin_frames = margin.clamp(0, 4);
    }

    /// Raise machine extra prebuffer during a stressed session (capped per preset).
    pub fn bump_machine_extra_prebuffer(&mut self, profile: &EffectiveStreamProfile, delta: i32) {
        let max_extra =
            StabilityCalibration::max_extra_prebuffer_for_preset(&profile.quality_preset);
        self.machine_extra_prebuffer = (self.machine_extra_prebuffer + delta).clamp(0, max_extra);
    }

    pub fn tier(&self) -> u8 {
        self.tier
    }

    pub fn machine_extra_prebuffer(&self) -> i32 {
        self.machine_extra_prebuffer
    }

    pub fn jitter_margin_frames(&self) -> i32 {
        self.jitter_margin_frames
    }

    /// Sender-side RTP latency stays 0 (TV adds playout delay); tier adjusts PCM depth only.
    pub fn prebuffer_frames(&self) -> i32 {
        let mut v =
            self.base_prebuffer_frames + self.machine_extra_prebuffer + self.jitter_margin_frames;
        if self.adapt {
            if self.tier >= 2 {
                v += 4;
            } else if self.tier >= 1 {
                v += 2;
            }
        }
        v.min(self.max_prebuffer_frames).max(1)
    }

    pub fn prebuffer_bytes(&self) -> usize {
        PCM_FRAME_BYTES * self.prebuffer_frames() as usize
    }

    /// Extra stash capacity above playout target (from jitter + tier).
    pub fn stash_margin_frames(&self, metrics: &StreamMetrics) -> usize {
        let from_capture = metrics
            .capture_interval_p95_ms()
            .map(|p95| {
                if p95 <= NOMINAL_FRAME_MS + 1.5 {
                    0
                } else {
                    ((p95 / NOMINAL_FRAME_MS).ceil() as usize).min(6)
                }
            })
            .unwrap_or(0);
        let tier_pad = if self.tier >= 2 { 6 } else { 4 };
        tier_pad.max(from_capture)
    }

    pub fn record_stress(&mut self, kind: &'static str) -> Option<String> {
        if !self.adapt || classify_stress(kind) == StressClass::Ignore {
            return None;
        }
        let now = Instant::now();
        self.stress.push((now, kind));
        let cutoff = now - Duration::from_secs(60);
        self.stress.retain(|e| e.0 >= cutoff);
        self.calm_since = None;
        self.evaluate_tier_up(now)
    }

    fn playout_local_count(&self, since: Instant) -> usize {
        self.stress
            .iter()
            .filter(|e| e.0 >= since && classify_stress(e.1) == StressClass::PlayoutLocal)
            .count()
    }

    fn playout_underrun_count(&self, since: Instant) -> usize {
        self.stress
            .iter()
            .filter(|e| e.0 >= since && classify_stress(e.1) == StressClass::PlayoutUnderrun)
            .count()
    }

    fn network_count(&self, since: Instant) -> usize {
        self.stress
            .iter()
            .filter(|e| e.0 >= since && classify_stress(e.1) == StressClass::Network)
            .count()
    }

    fn evaluate_tier_up(&mut self, now: Instant) -> Option<String> {
        let window = now - Duration::from_secs(60);
        let local = self.playout_local_count(window);
        let underruns = self.playout_underrun_count(window);
        let network = self.network_count(window);
        let reconnects = self
            .stress
            .iter()
            .filter(|e| e.1 == "reconnecting" && e.0 >= window)
            .count();

        self.tier1_times
            .retain(|t| now.duration_since(*t) < Duration::from_secs(600));
        let promotions = self.tier1_times.len();

        if self.tier < 2 && (reconnects >= 3 || promotions >= 2 || (network >= 2 && underruns >= 2))
        {
            return self.apply_tier(2);
        }
        let low_stash_stress = self
            .stress
            .iter()
            .filter(|e| e.0 >= window && e.1 == "playout_low_stash")
            .count();
        let low_stash_tier_gate = if self.aggressive_adapt { 2 } else { 3 };
        if self.tier < 1
            && (local >= 4 || underruns >= 2 || low_stash_stress >= low_stash_tier_gate)
        {
            self.tier1_times.push(now);
            return self.apply_tier(1);
        }
        if self.tier < 1 && network >= 3 && underruns >= 1 {
            self.tier1_times.push(now);
            return self.apply_tier(1);
        }
        None
    }

    pub fn evaluate_tier_down(
        &mut self,
        metrics: &StreamMetrics,
        stash_frames: u32,
    ) -> Option<String> {
        if !self.adapt || self.tier == 0 {
            return None;
        }
        let now = Instant::now();
        let recent_stress = self
            .stress
            .iter()
            .any(|e| now.duration_since(e.0) < Duration::from_secs(120));
        if recent_stress {
            self.calm_since = None;
            return None;
        }

        let target = self.prebuffer_frames() as u32;
        let stash_ok = stash_frames >= target.saturating_sub(1);
        let underruns_ok = metrics.underrun_full_count() == 0;
        if stash_ok && underruns_ok {
            if self.calm_since.is_none() {
                self.calm_since = Some(now);
            }
            if self
                .calm_since
                .is_some_and(|s| now.duration_since(s) >= Duration::from_secs(180))
            {
                self.calm_since = None;
                return self.apply_tier(self.tier - 1);
            }
        } else {
            self.calm_since = None;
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
        RECONNECT_BACKOFF
            .delay(self.reconnect_attempt.saturating_add(1), None)
            .as_millis() as u64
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
            self.calm_since = None;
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

    #[cfg(test)]
    pub(crate) fn test_force_calm_for(&mut self, elapsed: Duration) {
        self.calm_since = Some(Instant::now() - elapsed);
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
    fn tier_one_after_sustained_local_stress() {
        let mut c = StabilityController::new(&balanced_profile(), 0, false);
        for _ in 0..4 {
            c.record_stress("capture_starvation");
        }
        assert_eq!(c.tier(), 1);
    }

    #[test]
    fn lone_disconnect_does_not_promote_tier() {
        let mut c = StabilityController::new(&balanced_profile(), 0, false);
        c.record_stress("disconnect");
        assert_eq!(c.tier(), 0);
    }

    #[test]
    fn underrun_promotes_tier() {
        let mut c = StabilityController::new(&balanced_profile(), 0, false);
        c.record_stress("pcm_underrun");
        c.record_stress("pcm_underrun");
        assert_eq!(c.tier(), 1);
    }

    #[test]
    fn playout_low_stash_promotes_tier() {
        let mut c = StabilityController::new(&balanced_profile(), 0, false);
        for _ in 0..3 {
            c.record_stress("playout_low_stash");
        }
        assert_eq!(c.tier(), 1);
    }

    #[test]
    fn playout_low_stash_aggressive_promotes_at_two() {
        let mut c = StabilityController::new(&balanced_profile(), 0, true);
        c.record_stress("playout_low_stash");
        c.record_stress("playout_low_stash");
        assert_eq!(c.tier(), 1);
    }

    #[test]
    fn machine_extra_in_prebuffer() {
        let c = StabilityController::new(&balanced_profile(), 2, false);
        assert_eq!(c.prebuffer_frames(), 9);
    }

    #[test]
    fn reconnect_backoff_caps() {
        let mut c = StabilityController::new(&balanced_profile(), 0, false);
        c.reconnect_attempt = 10;
        assert!(c.reconnect_delay_ms() <= 8000);
    }

    #[test]
    fn fidelity_disables_adapt() {
        let mut profile = balanced_profile();
        profile.stability_adapt = false;
        let mut c = StabilityController::new(&profile, 0, false);
        assert!(c.record_stress("pcm_underrun").is_none());
        assert_eq!(c.tier(), 0);
    }

    #[test]
    fn tier_two_after_three_reconnecting() {
        let mut c = StabilityController::new(&balanced_profile(), 0, false);
        for _ in 0..3 {
            c.record_stress("reconnecting");
        }
        assert_eq!(c.tier(), 2);
    }

    #[test]
    fn prebuffer_frames_by_tier() {
        let mut c = StabilityController::new(&balanced_profile(), 0, false);
        assert_eq!(c.prebuffer_frames(), 7);
        c.test_set_tier(1);
        assert_eq!(c.prebuffer_frames(), 9);
        c.test_set_tier(2);
        assert_eq!(c.prebuffer_frames(), 11);
    }

    #[test]
    fn reconnect_delay_ms_progression() {
        let delays = |attempt: u32| {
            let mut c = StabilityController::new(&balanced_profile(), 0, false);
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
    fn adapt_disabled_keeps_base_prebuffer() {
        let mut profile = balanced_profile();
        profile.stability_adapt = false;
        let mut c = StabilityController::new(&profile, 0, false);
        c.test_set_tier(2);
        assert_eq!(c.prebuffer_frames(), 7);
    }

    #[test]
    fn evaluate_tier_down_skips_while_recent_stress() {
        let mut c = StabilityController::new(&balanced_profile(), 0, false);
        for _ in 0..4 {
            c.record_stress("capture_starvation");
        }
        assert_eq!(c.tier(), 1);
        let m = StreamMetrics::default();
        assert!(c.evaluate_tier_down(&m, 8).is_none());
        assert_eq!(c.tier(), 1);
    }

    #[test]
    fn tier_down_requires_calm_metrics() {
        let mut c = StabilityController::new(&balanced_profile(), 0, false);
        for _ in 0..4 {
            c.record_stress("capture_starvation");
        }
        assert_eq!(c.tier(), 1);
        c.test_clear_stress();
        let mut m = StreamMetrics::default();
        m.record_stash_frames(8);
        c.test_force_calm_for(Duration::from_secs(200));
        assert!(c.evaluate_tier_down(&m, 8).is_some());
    }
}
