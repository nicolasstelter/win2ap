use std::collections::VecDeque;
use std::time::{Duration, Instant};

const MAX_INTERVAL_SAMPLES: usize = 512;
const RATE_WINDOW: Duration = Duration::from_secs(1);
const STABLE_INTERVAL_MAX_MS: f32 = 40.0;
/// Nominal 44.1 kHz / 352-sample frames per second.
pub const NOMINAL_CAPTURE_FPS: f32 = 44100.0 / 352.0;

/// Rolling telemetry for adaptive stability and the health supervisor.
#[derive(Debug)]
pub struct StreamMetrics {
    capture_intervals_ms: Vec<f32>,
    stable_intervals_ms: Vec<f32>,
    last_capture_emit: Option<Instant>,
    last_real_pcm: Option<Instant>,
    last_silence_pad: Option<Instant>,
    last_capture_heartbeat: Option<Instant>,
    capture_emit_times: VecDeque<Instant>,
    sender_pull_times: VecDeque<Instant>,
    stash_sum_frames: u64,
    stash_samples: u64,
    stash_min_frames: u32,
    stash_min_initialized: bool,
    underrun_full: u32,
    underrun_low: u32,
    capture_idle: u32,
    pcm_queue_depth: u32,
    pcm_queue_depth_max: u32,
    capture_frames_emitted: u64,
    silence_pads: u64,
    wasapi_packets: u64,
    dropped_frames: u64,
    sender_pulls: u64,
    resampler_pending: u32,
    playout_hold: bool,
    capture_thread_alive: bool,
    tv_paused: bool,
    network_stress: bool,
    last_diagnosis: String,
}

impl Default for StreamMetrics {
    fn default() -> Self {
        Self {
            capture_intervals_ms: Vec::with_capacity(64),
            stable_intervals_ms: Vec::with_capacity(64),
            last_capture_emit: None,
            last_real_pcm: None,
            last_silence_pad: None,
            last_capture_heartbeat: None,
            capture_emit_times: VecDeque::with_capacity(256),
            sender_pull_times: VecDeque::with_capacity(256),
            stash_sum_frames: 0,
            stash_samples: 0,
            stash_min_frames: u32::MAX,
            stash_min_initialized: false,
            underrun_full: 0,
            underrun_low: 0,
            capture_idle: 0,
            pcm_queue_depth: 0,
            pcm_queue_depth_max: 0,
            capture_frames_emitted: 0,
            silence_pads: 0,
            wasapi_packets: 0,
            dropped_frames: 0,
            sender_pulls: 0,
            resampler_pending: 0,
            playout_hold: false,
            capture_thread_alive: false,
            tv_paused: false,
            network_stress: false,
            last_diagnosis: "healthy".into(),
        }
    }
}

impl StreamMetrics {
    pub fn record_capture_heartbeat(&mut self) {
        self.last_capture_heartbeat = Some(Instant::now());
        self.capture_thread_alive = true;
    }

    pub fn set_capture_thread_alive(&mut self, alive: bool) {
        self.capture_thread_alive = alive;
        if alive {
            self.last_capture_heartbeat = Some(Instant::now());
        }
    }

    pub fn record_wasapi_packet(&mut self) {
        self.wasapi_packets = self.wasapi_packets.saturating_add(1);
    }

    pub fn record_resampler_pending(&mut self, pending: u32) {
        self.resampler_pending = pending;
    }

    pub fn record_dropped_frames(&mut self, total: u64) {
        self.dropped_frames = total;
    }

    pub fn record_capture_frame_emitted(&mut self) {
        self.record_capture_emit(false);
    }

    pub fn record_silence_pad(&mut self) {
        self.silence_pads = self.silence_pads.saturating_add(1);
        self.last_silence_pad = Some(Instant::now());
        self.record_capture_emit(true);
    }

    fn record_capture_emit(&mut self, silence: bool) {
        let now = Instant::now();
        if !silence {
            self.capture_frames_emitted = self.capture_frames_emitted.saturating_add(1);
            self.last_real_pcm = Some(now);
        }
        if let Some(prev) = self.last_capture_emit {
            let ms = now.duration_since(prev).as_secs_f32() * 1000.0;
            if ms > 0.0 && ms < 500.0 {
                if self.capture_intervals_ms.len() >= MAX_INTERVAL_SAMPLES {
                    self.capture_intervals_ms.remove(0);
                }
                self.capture_intervals_ms.push(ms);
                if ms <= STABLE_INTERVAL_MAX_MS {
                    if self.stable_intervals_ms.len() >= MAX_INTERVAL_SAMPLES {
                        self.stable_intervals_ms.remove(0);
                    }
                    self.stable_intervals_ms.push(ms);
                }
            }
        }
        self.last_capture_emit = Some(now);
        self.capture_emit_times.push_back(now);
        Self::trim_times(&mut self.capture_emit_times, now);
        self.record_capture_heartbeat();
    }

    pub fn record_sender_pull(&mut self, frames: u32) {
        if frames == 0 {
            return;
        }
        let now = Instant::now();
        self.sender_pulls = self.sender_pulls.saturating_add(frames as u64);
        for _ in 0..frames {
            self.sender_pull_times.push_back(now);
        }
        Self::trim_times(&mut self.sender_pull_times, now);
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
        self.pcm_queue_depth = depth;
        self.pcm_queue_depth_max = self.pcm_queue_depth_max.max(depth);
    }

    pub fn set_playout_hold(&mut self, hold: bool) {
        self.playout_hold = hold;
    }

    pub fn set_tv_paused(&mut self, paused: bool) {
        self.tv_paused = paused;
    }

    pub fn set_network_stress(&mut self, stressed: bool) {
        self.network_stress = stressed;
    }

    pub fn set_last_diagnosis(&mut self, class: &str) {
        self.last_diagnosis = class.to_string();
    }

    pub fn last_diagnosis(&self) -> &str {
        &self.last_diagnosis
    }

    pub fn capture_interval_p50_ms(&self) -> Option<f32> {
        percentile(&self.capture_intervals_ms, 50.0)
    }

    pub fn capture_interval_p95_ms(&self) -> Option<f32> {
        percentile(&self.capture_intervals_ms, 95.0)
    }

    /// p95 from intervals that were not stall-sized gaps.
    pub fn capture_interval_p95_stable_ms(&self) -> Option<f32> {
        percentile(&self.stable_intervals_ms, 95.0).or_else(|| self.capture_interval_p95_ms())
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

    pub fn capture_emit_fps(&self) -> f32 {
        Self::rate_hz(&self.capture_emit_times)
    }

    pub fn sender_pull_fps(&self) -> f32 {
        Self::rate_hz(&self.sender_pull_times)
    }

    pub fn ms_since_capture_emit(&self) -> Option<u64> {
        self.last_capture_emit
            .map(|t| t.elapsed().as_millis() as u64)
    }

    pub fn ms_since_real_pcm(&self) -> Option<u64> {
        self.last_real_pcm.map(|t| t.elapsed().as_millis() as u64)
    }

    pub fn capture_thread_alive(&self) -> bool {
        if !self.capture_thread_alive {
            return false;
        }
        self.last_capture_heartbeat
            .map(|t| t.elapsed() < Duration::from_millis(500))
            .unwrap_or(false)
    }

    pub fn pcm_queue_depth(&self) -> u32 {
        self.pcm_queue_depth
    }

    pub fn dropped_frames(&self) -> u64 {
        self.dropped_frames
    }

    pub fn silence_pads(&self) -> u64 {
        self.silence_pads
    }

    pub fn capture_frames_emitted(&self) -> u64 {
        self.capture_frames_emitted
    }

    pub fn playout_hold(&self) -> bool {
        self.playout_hold
    }

    pub fn tv_paused(&self) -> bool {
        self.tv_paused
    }

    pub fn network_stress(&self) -> bool {
        self.network_stress
    }

    pub fn resampler_pending(&self) -> u32 {
        self.resampler_pending
    }

    /// Capture emit rate is close enough to real-time playout.
    pub fn capture_emit_healthy(&self) -> bool {
        if !self.capture_thread_alive() {
            return false;
        }
        if let Some(ms) = self.ms_since_capture_emit() {
            if ms > 150 {
                return false;
            }
        }
        let fps = self.capture_emit_fps();
        fps >= NOMINAL_CAPTURE_FPS * 0.7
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
        format!(
            "capture_p95_ms={p95} stash_min={stash_min} emit_fps={:.0} pull_fps={:.0} queue={} drops={} pads={} alive={} hold={} class={}",
            self.capture_emit_fps(),
            self.sender_pull_fps(),
            self.pcm_queue_depth,
            self.dropped_frames,
            self.silence_pads,
            if self.capture_thread_alive() { 1 } else { 0 },
            if self.playout_hold { 1 } else { 0 },
            self.last_diagnosis,
        )
    }

    pub fn summary_metrics_suffix(&self) -> String {
        let p95 = self
            .capture_interval_p95_stable_ms()
            .map(|v| format!("{v:.1}"))
            .unwrap_or_else(|| "-".into());
        format!(
            "metrics_capture_p95={p95} metrics_underrun_full={} metrics_underrun_low={} metrics_capture_idle={} metrics_stash_min={} metrics_diagnosis={}",
            self.underrun_full,
            self.underrun_low,
            self.capture_idle,
            self.stash_min_frames()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
            self.last_diagnosis,
        )
    }

    /// Frames to add above preset prebuffer from measured capture jitter (~8 ms per frame).
    pub fn jitter_margin_frames_from_capture(&self) -> i32 {
        self.jitter_margin_frames_from_capture_opts(false)
    }

    pub fn jitter_margin_frames_from_capture_opts(&self, virtual_cable_path: bool) -> i32 {
        let Some(p95) = self.capture_interval_p95_stable_ms() else {
            return 0;
        };
        let threshold = if virtual_cable_path { 8.0 } else { 9.5 };
        if p95 <= threshold {
            return 0;
        }
        ((p95 / 8.0).ceil() as i32).min(4)
    }

    fn trim_times(times: &mut VecDeque<Instant>, now: Instant) {
        while times
            .front()
            .is_some_and(|t| now.duration_since(*t) > RATE_WINDOW)
        {
            times.pop_front();
        }
    }

    fn rate_hz(times: &VecDeque<Instant>) -> f32 {
        times.len() as f32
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
            m.stable_intervals_ms.push(16.0);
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

    #[test]
    fn stall_gap_excluded_from_stable_p95() {
        let mut m = StreamMetrics::default();
        m.record_capture_frame_emitted();
        std::thread::sleep(Duration::from_millis(8));
        m.record_capture_frame_emitted();
        std::thread::sleep(Duration::from_millis(80));
        m.record_capture_frame_emitted();
        let stable = m.capture_interval_p95_stable_ms().unwrap();
        assert!(stable < 40.0, "stable p95={stable}");
    }
}
