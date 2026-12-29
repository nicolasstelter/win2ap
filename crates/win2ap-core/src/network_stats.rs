use crate::adapters::cidermill::SendReplayStats;
use std::time::{Duration, Instant};

const SAMPLE_INTERVAL: Duration = Duration::from_secs(60);
const TRAY_COOLDOWN: Duration = Duration::from_secs(300);
/// Receiver replay requests per minute at or above this → `busy` (if no unrecoverable).
pub const BUSY_RT_REQ_PER_MIN: f64 = 8.0;
/// At or above this → `lossy` even without unavailable.
pub const LOSSY_RT_REQ_PER_MIN: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkStress {
    Normal,
    Busy,
    Lossy,
}

#[derive(Debug, Clone, Copy)]
pub struct NetworkSample {
    pub rt_req_per_min: f64,
    pub unavailable_per_min: f64,
    pub retransmitted_per_min: f64,
    pub over_budget_per_min: f64,
    pub stress: NetworkStress,
}

pub struct NetworkStatsTracker {
    baseline: Option<SendReplayStats>,
    last_sample_at: Option<Instant>,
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
            baseline: None,
            last_sample_at: None,
            last_tray_busy: None,
            last_tray_lossy: None,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    fn delta_u64(current: u64, prev: u64) -> u64 {
        current.saturating_sub(prev)
    }

    pub fn maybe_sample(
        &mut self,
        current: SendReplayStats,
        now: Instant,
    ) -> Option<NetworkSample> {
        if self.baseline.is_none() {
            self.baseline = Some(current);
            self.last_sample_at = Some(now);
            return None;
        }
        let elapsed = self.last_sample_at?;
        let dt = now.saturating_duration_since(elapsed);
        if dt < SAMPLE_INTERVAL {
            return None;
        }
        let prev = self.baseline.replace(current).unwrap();
        self.last_sample_at = Some(now);
        let mins = (dt.as_secs_f64() / 60.0).max(1.0 / 60.0);
        let rt_req =
            Self::delta_u64(current.retransmit_requests, prev.retransmit_requests) as f64 / mins;
        let unavailable =
            Self::delta_u64(current.replies_unavailable, prev.replies_unavailable) as f64 / mins;
        let retransmitted =
            Self::delta_u64(current.packets_retransmitted, prev.packets_retransmitted) as f64
                / mins;
        let over_budget =
            Self::delta_u64(current.replies_over_budget, prev.replies_over_budget) as f64 / mins;
        let stress = classify_stress(rt_req, unavailable);
        Some(NetworkSample {
            rt_req_per_min: rt_req,
            unavailable_per_min: unavailable,
            retransmitted_per_min: retransmitted,
            over_budget_per_min: over_budget,
            stress,
        })
    }

    pub fn format_health_line(sample: &NetworkSample) -> String {
        let stress = match sample.stress {
            NetworkStress::Normal => "normal",
            NetworkStress::Busy => "busy",
            NetworkStress::Lossy => "lossy",
        };
        format!(
            "[health] episode=network_stats detail=rt_req_per_min={:.1} unavailable_per_min={:.1} retransmitted_per_min={:.1} over_budget_per_min={:.1} stress={stress}",
            sample.rt_req_per_min,
            sample.unavailable_per_min,
            sample.retransmitted_per_min,
            sample.over_budget_per_min,
        )
    }

    /// Whether a tray hint should fire for this sample (and update cooldown state).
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
    if unavailable_per_min > 0.0 || rt_req_per_min >= LOSSY_RT_REQ_PER_MIN {
        NetworkStress::Lossy
    } else if rt_req_per_min >= BUSY_RT_REQ_PER_MIN {
        NetworkStress::Busy
    } else {
        NetworkStress::Normal
    }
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
        };
        let line = NetworkStatsTracker::format_health_line(&sample);
        assert!(line.contains("episode=network_stats"));
        assert!(line.contains("stress=busy"));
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
}
