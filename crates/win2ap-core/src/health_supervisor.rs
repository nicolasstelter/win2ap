use crate::stream_metrics::{StreamMetrics, NOMINAL_CAPTURE_FPS};

/// Named failure class for the live audio path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosisClass {
    Healthy,
    CaptureStall,
    CaptureTrickle,
    CaptureOverflow,
    PlayoutUnderrun,
    ClockDrift,
    Network,
    TvPaused,
    Unknown,
}

impl DiagnosisClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::CaptureStall => "capture_stall",
            Self::CaptureTrickle => "capture_trickle",
            Self::CaptureOverflow => "capture_overflow",
            Self::PlayoutUnderrun => "playout_underrun",
            Self::ClockDrift => "clock_drift",
            Self::Network => "network",
            Self::TvPaused => "tv_paused",
            Self::Unknown => "unknown",
        }
    }

    /// Extra prebuffer is the right lesson only when capture is actually delivering.
    pub fn allows_prebuffer_learn(self) -> bool {
        matches!(
            self,
            Self::Healthy | Self::PlayoutUnderrun | Self::ClockDrift
        )
    }

    pub fn needs_playout_hold(self) -> bool {
        matches!(self, Self::CaptureStall | Self::CaptureTrickle)
    }
}

/// Snapshot used by the classifier (built from metrics + sender stash).
#[derive(Debug, Clone)]
pub struct PipelineSnapshot {
    pub stash_frames: u32,
    pub target_stash_frames: u32,
    pub queue_depth: u32,
    pub dropped_frames: u64,
    pub emit_fps: f32,
    pub pull_fps: f32,
    pub ms_since_emit: Option<u64>,
    pub capture_alive: bool,
    pub capture_emit_healthy: bool,
    pub tv_paused: bool,
    pub network_stress: bool,
    pub underrun_full: u32,
}

impl PipelineSnapshot {
    pub fn from_metrics(
        metrics: &StreamMetrics,
        stash_frames: u32,
        target_stash_frames: u32,
    ) -> Self {
        Self {
            stash_frames,
            target_stash_frames,
            queue_depth: metrics.pcm_queue_depth(),
            dropped_frames: metrics.dropped_frames(),
            emit_fps: metrics.capture_emit_fps(),
            pull_fps: metrics.sender_pull_fps(),
            ms_since_emit: metrics.ms_since_capture_emit(),
            capture_alive: metrics.capture_thread_alive(),
            capture_emit_healthy: metrics.capture_emit_healthy(),
            tv_paused: metrics.tv_paused(),
            network_stress: metrics.network_stress(),
            underrun_full: metrics.underrun_full_count(),
        }
    }
}

/// Classify the current pipeline window. Order is intentional: capture faults beat buffer depth.
pub fn classify(snap: &PipelineSnapshot) -> DiagnosisClass {
    if snap.tv_paused {
        return DiagnosisClass::TvPaused;
    }
    if snap.network_stress {
        return DiagnosisClass::Network;
    }
    if !snap.capture_alive {
        let frames_in_flight =
            snap.queue_depth >= 4 || snap.pull_fps > 10.0 || snap.emit_fps > 10.0;
        if !frames_in_flight {
            return DiagnosisClass::CaptureStall;
        }
    }
    if snap.ms_since_emit.is_some_and(|ms| ms > 150) {
        return DiagnosisClass::CaptureStall;
    }
    if snap.queue_depth >= 48 || snap.dropped_frames > 0 && snap.queue_depth >= 24 {
        return DiagnosisClass::CaptureOverflow;
    }
    let stash_low = snap.stash_frames + 5 < snap.target_stash_frames;
    if stash_low && snap.emit_fps > 0.0 && snap.emit_fps < NOMINAL_CAPTURE_FPS * 0.7 {
        return DiagnosisClass::CaptureTrickle;
    }
    if stash_low
        && snap.queue_depth >= 8
        && snap.pull_fps > 0.0
        && snap.pull_fps + 20.0 < snap.emit_fps
    {
        return DiagnosisClass::CaptureOverflow;
    }
    if snap.capture_emit_healthy
        && snap.emit_fps > 0.0
        && (snap.emit_fps < NOMINAL_CAPTURE_FPS * 0.75
            || snap.emit_fps > NOMINAL_CAPTURE_FPS * 1.25)
        && stash_low
    {
        return DiagnosisClass::ClockDrift;
    }
    if snap.capture_emit_healthy && (snap.stash_frames == 0 || snap.underrun_full > 0 && stash_low)
    {
        return DiagnosisClass::PlayoutUnderrun;
    }
    if stash_low && snap.capture_emit_healthy {
        return DiagnosisClass::PlayoutUnderrun;
    }
    if stash_low {
        return DiagnosisClass::Unknown;
    }
    DiagnosisClass::Healthy
}

pub fn diagnosis_detail(class: DiagnosisClass, snap: &PipelineSnapshot) -> String {
    format!(
        "class={} stash={} target={} emit_fps={:.0} pull_fps={:.0} queue={} drops={} alive={} since_emit_ms={}",
        class.as_str(),
        snap.stash_frames,
        snap.target_stash_frames,
        snap.emit_fps,
        snap.pull_fps,
        snap.queue_depth,
        snap.dropped_frames,
        if snap.capture_alive { 1 } else { 0 },
        snap.ms_since_emit
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-".into()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy_snap() -> PipelineSnapshot {
        PipelineSnapshot {
            stash_frames: 13,
            target_stash_frames: 13,
            queue_depth: 2,
            dropped_frames: 0,
            emit_fps: 125.0,
            pull_fps: 125.0,
            ms_since_emit: Some(8),
            capture_alive: true,
            capture_emit_healthy: true,
            tv_paused: false,
            network_stress: false,
            underrun_full: 0,
        }
    }

    #[test]
    fn healthy_when_stash_at_target() {
        assert_eq!(classify(&healthy_snap()), DiagnosisClass::Healthy);
    }

    #[test]
    fn stall_when_no_emit() {
        let mut s = healthy_snap();
        s.stash_frames = 0;
        s.ms_since_emit = Some(200);
        s.capture_emit_healthy = false;
        s.emit_fps = 0.0;
        assert_eq!(classify(&s), DiagnosisClass::CaptureStall);
    }

    #[test]
    fn stall_when_thread_dead() {
        let mut s = healthy_snap();
        s.capture_alive = false;
        s.queue_depth = 0;
        s.emit_fps = 0.0;
        s.pull_fps = 0.0;
        assert_eq!(classify(&s), DiagnosisClass::CaptureStall);
    }

    #[test]
    fn trickle_when_emit_below_consume() {
        let mut s = healthy_snap();
        s.stash_frames = 1;
        s.emit_fps = 40.0;
        s.capture_emit_healthy = false;
        assert_eq!(classify(&s), DiagnosisClass::CaptureTrickle);
    }

    #[test]
    fn overflow_when_queue_deep() {
        let mut s = healthy_snap();
        s.queue_depth = 300;
        assert_eq!(classify(&s), DiagnosisClass::CaptureOverflow);
    }

    #[test]
    fn startup_backlog_is_overflow() {
        let mut s = healthy_snap();
        s.queue_depth = 72;
        assert_eq!(classify(&s), DiagnosisClass::CaptureOverflow);
        s.queue_depth = 20;
        assert_eq!(classify(&s), DiagnosisClass::Healthy);
    }

    #[test]
    fn brief_emit_dip_is_not_clock_drift() {
        let mut s = healthy_snap();
        s.stash_frames = 10;
        s.target_stash_frames = 14;
        s.emit_fps = 94.0;
        s.pull_fps = 96.0;
        assert_ne!(classify(&s), DiagnosisClass::ClockDrift);
    }

    #[test]
    fn mild_low_stash_stays_healthy() {
        let mut s = healthy_snap();
        s.stash_frames = 11;
        s.target_stash_frames = 15;
        assert_eq!(classify(&s), DiagnosisClass::Healthy);
    }

    #[test]
    fn playout_underrun_when_capture_healthy() {
        let mut s = healthy_snap();
        s.stash_frames = 0;
        s.underrun_full = 2;
        assert_eq!(classify(&s), DiagnosisClass::PlayoutUnderrun);
    }

    #[test]
    fn stall_does_not_allow_prebuffer_learn() {
        assert!(!DiagnosisClass::CaptureStall.allows_prebuffer_learn());
        assert!(!DiagnosisClass::CaptureTrickle.allows_prebuffer_learn());
        assert!(DiagnosisClass::PlayoutUnderrun.allows_prebuffer_learn());
    }

    #[test]
    fn tv_pause_beats_other_classes() {
        let mut s = healthy_snap();
        s.tv_paused = true;
        s.ms_since_emit = Some(400);
        assert_eq!(classify(&s), DiagnosisClass::TvPaused);
    }
}
