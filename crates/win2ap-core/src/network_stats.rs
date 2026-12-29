use iopp_ap::rtp::{
    format_push_carriage_detail, format_push_carriage_diagnostic_detail, CarriageStress,
    PushCarriageRates, PushCarriageSampler, ReplayCounters, DEFAULT_SAMPLE_INTERVAL,
};
use std::time::{Duration, Instant};

const TRAY_COOLDOWN: Duration = Duration::from_secs(300);

pub use iopp_ap::rtp::{
    BUSY_REPLAY_REQ_PER_MIN as BUSY_RT_REQ_PER_MIN,
    LOSSY_REPLAY_REQ_PER_MIN as LOSSY_RT_REQ_PER_MIN,
};

pub type NetworkStress = CarriageStress;

#[derive(Debug, Clone)]
pub struct NetworkSample {
    pub rt_req_per_min: f64,
    pub unavailable_per_min: f64,
    pub retransmitted_per_min: f64,
    pub over_budget_per_min: f64,
    pub stress: NetworkStress,
    /// Extra RTP carriage fields when `stress` is `busy` or `lossy` (support / debug).
    pub diagnostic_detail: Option<String>,
}

impl NetworkSample {
    fn from_push_window(window: iopp_ap::rtp::PushCarriageSample) -> Self {
        let r = window.rates;
        let diagnostic_detail = if r.stress == CarriageStress::Normal {
            None
        } else {
            Some(format_push_carriage_diagnostic_detail(
                window.prev,
                window.current,
                window.window_secs,
            ))
        };
        Self {
            rt_req_per_min: r.replay_req_per_min,
            unavailable_per_min: r.unavailable_per_min,
            retransmitted_per_min: r.retransmitted_per_min,
            over_budget_per_min: r.over_budget_per_min,
            stress: r.stress,
            diagnostic_detail,
        }
    }
}

pub struct NetworkStatsTracker {
    sampler: PushCarriageSampler,
    last_tray_busy: Option<Instant>,
    last_tray_lossy: Option<Instant>,
}

impl Default for NetworkStatsTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl NetworkStatsTracker {
    pub fn new() -> Self {
        Self {
            sampler: PushCarriageSampler::new(DEFAULT_SAMPLE_INTERVAL),
            last_tray_busy: None,
            last_tray_lossy: None,
        }
    }

    pub fn reset(&mut self) {
        self.sampler.reset();
        self.last_tray_busy = None;
        self.last_tray_lossy = None;
    }

    pub fn maybe_sample(&mut self, current: ReplayCounters, now: Instant) -> Option<NetworkSample> {
        self.sampler
            .maybe_sample(current, now)
            .map(NetworkSample::from_push_window)
    }

    pub fn format_health_line(sample: &NetworkSample) -> String {
        let rates = PushCarriageRates {
            replay_req_per_min: sample.rt_req_per_min,
            unavailable_per_min: sample.unavailable_per_min,
            retransmitted_per_min: sample.retransmitted_per_min,
            over_budget_per_min: sample.over_budget_per_min,
            stress: sample.stress,
        };
        format!(
            "[health] episode=network_stats detail={}",
            format_push_carriage_detail(&rates)
        )
    }

    pub fn format_tray_hint_line(sample: &NetworkSample) -> String {
        format!(
            "[health] episode=network_stats_tray detail=stress={}",
            sample.stress.as_str()
        )
    }

    pub fn format_diagnostic_line(sample: &NetworkSample) -> Option<String> {
        sample.diagnostic_detail.as_ref().map(|detail| {
            format!("[health] episode=network_stats_diag detail={detail}")
        })
    }

    pub fn should_notify_tray(
        &mut self,
        sample: &NetworkSample,
        now: Instant,
    ) -> Option<NetworkStress> {
        match sample.stress {
            NetworkStress::Normal => None,
            NetworkStress::Busy => {
                if self
                    .last_tray_busy
                    .is_some_and(|t| now.saturating_duration_since(t) < TRAY_COOLDOWN)
                {
                    return None;
                }
                self.last_tray_busy = Some(now);
                Some(NetworkStress::Busy)
            }
            NetworkStress::Lossy => {
                if self
                    .last_tray_lossy
                    .is_some_and(|t| now.saturating_duration_since(t) < TRAY_COOLDOWN)
                {
                    return None;
                }
                self.last_tray_lossy = Some(now);
                Some(NetworkStress::Lossy)
            }
        }
    }
}

pub fn classify_stress(rt_req_per_min: f64, unavailable_per_min: f64) -> NetworkStress {
    iopp_ap::rtp::classify_push_carriage_stress(rt_req_per_min, unavailable_per_min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_tiers() {
        assert_eq!(classify_stress(0.0, 0.0), NetworkStress::Normal);
        assert_eq!(classify_stress(10.0, 0.0), NetworkStress::Busy);
        assert_eq!(classify_stress(0.5, 0.1), NetworkStress::Lossy);
        assert_eq!(classify_stress(25.0, 0.0), NetworkStress::Lossy);
    }

    #[test]
    fn format_line_contains_stress() {
        let sample = NetworkSample {
            rt_req_per_min: 10.0,
            unavailable_per_min: 0.0,
            retransmitted_per_min: 10.0,
            over_budget_per_min: 0.0,
            stress: NetworkStress::Busy,
            diagnostic_detail: Some("sync_per_min=1.0".into()),
        };
        let line = NetworkStatsTracker::format_health_line(&sample);
        assert!(line.contains("episode=network_stats"));
        assert!(line.contains("stress=busy"));
        let diag = NetworkStatsTracker::format_diagnostic_line(&sample).expect("diag");
        assert!(diag.contains("episode=network_stats_diag"));
    }

    #[test]
    fn tray_cooldown_suppresses_repeat() {
        let mut t = NetworkStatsTracker::new();
        let now = Instant::now();
        let sample = NetworkSample {
            rt_req_per_min: 10.0,
            unavailable_per_min: 0.0,
            retransmitted_per_min: 0.0,
            over_budget_per_min: 0.0,
            stress: NetworkStress::Busy,
            diagnostic_detail: None,
        };
        assert_eq!(
            t.should_notify_tray(&sample, now),
            Some(NetworkStress::Busy)
        );
        assert_eq!(
            t.should_notify_tray(&sample, now + Duration::from_secs(1)),
            None
        );
    }

    #[test]
    fn tray_hint_uses_stress_keyword() {
        let sample = NetworkSample {
            rt_req_per_min: 10.0,
            unavailable_per_min: 0.0,
            retransmitted_per_min: 0.0,
            over_budget_per_min: 0.0,
            stress: NetworkStress::Busy,
            diagnostic_detail: None,
        };
        let hint = NetworkStatsTracker::format_tray_hint_line(&sample);
        assert!(hint.contains("episode=network_stats_tray"));
        assert!(hint.contains("stress=busy"));
    }
}
