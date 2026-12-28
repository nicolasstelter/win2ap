use std::time::Instant;

const MAX_INTERVAL_SAMPLES: usize = 512;

/// Rolling telemetry for adaptive stability (capture jitter, stash, underruns).
#[derive(Debug)]
pub struct StreamMetrics {
    capture_intervals_ms: Vec<f32>,
    last_capture_emit: Option<Instant>,
    stash_sum_frames: u64,
    stash_samples: u64,
    stash_min_frames: u32,
    stash_min_initialized: bool,
    underrun_full: u32,
    underrun_low: u32,
    capture_idle: u32,
    pcm_queue_depth_max: u32,
}

impl Default for StreamMetrics {
    fn default() -> Self {
        Self {
            capture_intervals_ms: Vec::with_capacity(64),
            last_capture_emit: None,
            stash_sum_frames: 0,
            stash_samples: 0,
            stash_min_frames: u32::MAX,
            stash_min_initialized: false,
            underrun_full: 0,
            underrun_low: 0,
            capture_idle: 0,
            pcm_queue_depth_max: 0,
        }
    }
}

impl StreamMetrics {
    pub fn record_capture_frame_emitted(&mut self) {
        let now = Instant::now();
        if let Some(prev) = self.last_capture_emit {
            let ms = now.duration_since(prev).as_secs_f32() * 1000.0;
            if ms > 0.0 && ms < 500.0 {
                if self.capture_intervals_ms.len() >= MAX_INTERVAL_SAMPLES {
                    self.capture_intervals_ms.remove(0);
                }
                self.capture_intervals_ms.push(ms);
            }
        }
        self.last_capture_emit = Some(now);
    }

    pub fn record_stash_frames(&mut self, frames: u32) {
        self.stash_sum_frames += frames as u64;
        self.stash_samples += 1;
        if !self.stash_min_initialized {
            self.stash_min_frames = frames;
            self.stash_min_initialized = true;
        } else {
            self.stash_min_frames = self.stash_min_frames.min(frames);
        }
    }

    pub fn record_underrun_full(&mut self) {
        self.underrun_full += 1;
    }

    pub fn record_underrun_low(&mut self) {
        self.underrun_low += 1;
    }

    pub fn record_capture_idle(&mut self) {
        self.capture_idle += 1;
    }

    pub fn note_pcm_queue_depth(&mut self, depth: u32) {
        self.pcm_queue_depth_max = self.pcm_queue_depth_max.max(depth);
    }

    pub fn capture_interval_p50_ms(&self) -> Option<f32> {
        percentile(&self.capture_intervals_ms, 50.0)
    }

    pub fn capture_interval_p95_ms(&self) -> Option<f32> {
        percentile(&self.capture_intervals_ms, 95.0)
    }

    pub fn stash_avg_frames(&self) -> Option<f32> {
        if self.stash_samples == 0 {
            return None;
        }
        Some(self.stash_sum_frames as f32 / self.stash_samples as f32)
    }

    pub fn stash_min_frames(&self) -> Option<u32> {
        self.stash_min_initialized.then_some(self.stash_min_frames)
    }

    pub fn underrun_full_count(&self) -> u32 {
        self.underrun_full
    }

    pub fn underrun_low_count(&self) -> u32 {
        self.underrun_low
    }

    pub fn capture_idle_count(&self) -> u32 {
        self.capture_idle
    }

    pub fn session_healthy_for_calibration(
        &self,
        effective_target_stash_frames: u32,
        final_tier: u8,
    ) -> bool {
        final_tier == 0
            && self.underrun_full == 0
            && self.underrun_low < 5
            && self
                .stash_min_frames()
                .map(|m| m >= effective_target_stash_frames.saturating_sub(1))
                .unwrap_or(true)
    }

    pub fn calibration_detail(&self, extra_prebuffer: i32, jitter_margin: i32) -> String {
        let p50 = self
            .capture_interval_p50_ms()
            .map(|v| format!("{v:.1}"))
            .unwrap_or_else(|| "-".into());
        let p95 = self
            .capture_interval_p95_ms()
            .map(|v| format!("{v:.1}"))
            .unwrap_or_else(|| "-".into());
        format!(
            "capture_p50_ms={p50} capture_p95_ms={p95} extra_prebuffer={extra_prebuffer} jitter_margin={jitter_margin}"
        )
    }

    pub fn pulse_extra(&self) -> String {
        let p95 = self
            .capture_interval_p95_ms()
            .map(|v| format!("{v:.1}"))
            .unwrap_or_else(|| "-".into());
        let stash_min = self
            .stash_min_frames()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-".into());
        format!("capture_p95_ms={p95} stash_min={stash_min}")
    }

    pub fn summary_metrics_suffix(&self) -> String {
        let p95 = self
            .capture_interval_p95_ms()
            .map(|v| format!("{v:.1}"))
            .unwrap_or_else(|| "-".into());
        format!(
            "metrics_capture_p95={p95} metrics_underrun_full={} metrics_underrun_low={} metrics_capture_idle={} metrics_stash_min={}",
            self.underrun_full,
            self.underrun_low,
            self.capture_idle,
            self.stash_min_frames()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
        )
    }

    /// Frames to add above preset prebuffer from measured capture jitter (~8 ms per frame).
    pub fn jitter_margin_frames_from_capture(&self) -> i32 {
        let Some(p95) = self.capture_interval_p95_ms() else {
            return 0;
        };
        if p95 <= 9.5 {
            return 0;
        }
        ((p95 / 8.0).ceil() as i32).min(4)
    }
}

fn percentile(samples: &[f32], pct: f32) -> Option<f32> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((pct / 100.0) * (sorted.len() - 1) as f32).round() as usize;
    Some(sorted[idx])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_interval_percentiles() {
        let mut m = StreamMetrics::default();
        for _ in 0..10 {
            m.capture_intervals_ms.push(8.0);
        }
        m.capture_intervals_ms.push(20.0);
        let p95 = m.capture_interval_p95_ms().unwrap();
        assert!(p95 >= 8.0);
    }

    #[test]
    fn jitter_margin_from_p95() {
        let mut m = StreamMetrics::default();
        for _ in 0..5 {
            m.capture_intervals_ms.push(16.0);
        }
        assert!(m.jitter_margin_frames_from_capture() >= 2);
    }

    #[test]
    fn session_health_flags_underrun() {
        let mut m = StreamMetrics::default();
        m.record_stash_frames(7);
        assert!(m.session_healthy_for_calibration(7, 0));
        m.record_underrun_full();
        assert!(!m.session_healthy_for_calibration(7, 0));
    }
}