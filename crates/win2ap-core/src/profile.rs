use crate::settings::AppSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverrideSource {
    Cli,
    Settings,
    Default,
}

impl OverrideSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cli => "cli",
            Self::Settings => "settings",
            Self::Default => "default",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StreamProfileOverrides {
    pub delay_ms: Option<i32>,
    pub quality_preset: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EffectiveStreamProfile {
    pub quality_preset: String,
    pub playback_delay_ms: i32,
    pub latency_frames: i32,
    pub prebuffer_frames: i32,
    pub rtp_buffer_packets: i32,
    pub stability_adapt: bool,
    pub delay_source: OverrideSource,
    pub quality_source: OverrideSource,
}

impl EffectiveStreamProfile {
    /// Frames required before first audio during startup warmup (fidelity = steady prebuffer).
    pub fn warmup_prebuffer_frames(&self) -> i32 {
        if self.quality_preset == "fidelity" {
            self.prebuffer_frames
        } else {
            2
        }
    }

    pub fn uses_stream_warmup(&self) -> bool {
        // Warmup caused audible clock/level artifacts on some setups; use full prebuffer first.
        false
    }

    pub fn summary_line(&self) -> String {
        let adapt = if self.stability_adapt { 1 } else { 0 };
        format!(
            "stream profile: quality={} delay={}ms prebuffer={} rtp>={} stability_adapt={} warmup={} (delay={}, quality={})",
            self.quality_preset,
            self.playback_delay_ms,
            self.prebuffer_frames,
            self.rtp_buffer_packets,
            adapt,
            if self.uses_stream_warmup() { 1 } else { 0 },
            self.delay_source.as_str(),
            self.quality_source.as_str(),
        )
    }
}

pub struct StreamingProfileResolver;

impl StreamingProfileResolver {
    pub const MIN_DELAY_MS: i32 = 30;
    pub const MAX_DELAY_MS: i32 = 500;
    pub const DEFAULT_DELAY_MS: i32 = 80;
    pub const DEFAULT_LATENCY_FRAMES: i32 = 4410;
    const SAMPLE_RATE: i32 = 44100;
    const FRAME_SAMPLES: i32 = 352;
    const MAX_RTP_BUFFER_PACKETS: i32 = 260;

    pub fn is_valid_preset(preset: &str) -> bool {
        let p = preset.to_lowercase();
        matches!(p.as_str(), "balanced" | "fidelity" | "stable")
    }

    pub fn is_valid_delay(delay_ms: i32) -> bool {
        (Self::MIN_DELAY_MS..=Self::MAX_DELAY_MS).contains(&delay_ms)
    }

    pub fn resolve(
        settings: &AppSettings,
        cli: Option<&StreamProfileOverrides>,
    ) -> EffectiveStreamProfile {
        let (delay_ms, delay_source) = Self::resolve_delay(settings, cli);
        let (preset, quality_source) = Self::resolve_quality(settings, cli);
        let preset = Self::normalize_preset(&preset);
        let ms_packets = Self::ms_to_packets(delay_ms);
        let (prebuffer, rtp_packets) = Self::preset_buffers(&preset, ms_packets);
        let latency_frames = Self::delay_ms_to_latency_frames(delay_ms);
        let stability_adapt = preset != "fidelity";

        EffectiveStreamProfile {
            quality_preset: preset,
            playback_delay_ms: delay_ms,
            latency_frames,
            prebuffer_frames: prebuffer,
            rtp_buffer_packets: rtp_packets,
            stability_adapt,
            delay_source,
            quality_source,
        }
    }

    fn resolve_delay(
        settings: &AppSettings,
        cli: Option<&StreamProfileOverrides>,
    ) -> (i32, OverrideSource) {
        if let Some(c) = cli {
            if let Some(d) = c.delay_ms {
                if Self::is_valid_delay(d) {
                    return (d, OverrideSource::Cli);
                }
            }
        }
        if Self::is_valid_delay(settings.playback_delay_ms) {
            return (settings.playback_delay_ms, OverrideSource::Settings);
        }
        (Self::DEFAULT_DELAY_MS, OverrideSource::Default)
    }

    fn resolve_quality(
        settings: &AppSettings,
        cli: Option<&StreamProfileOverrides>,
    ) -> (String, OverrideSource) {
        if let Some(c) = cli {
            if let Some(ref q) = c.quality_preset {
                if Self::is_valid_preset(q) {
                    return (q.to_lowercase(), OverrideSource::Cli);
                }
            }
        }
        if Self::is_valid_preset(&settings.streaming_quality_preset) {
            return (
                settings.streaming_quality_preset.to_lowercase(),
                OverrideSource::Settings,
            );
        }
        ("balanced".into(), OverrideSource::Default)
    }

    fn normalize_preset(preset: &str) -> String {
        match preset.to_lowercase().as_str() {
            "fidelity" => "fidelity".into(),
            "stable" => "stable".into(),
            _ => "balanced".into(),
        }
    }

    fn preset_buffers(preset: &str, ms_packets: i32) -> (i32, i32) {
        match preset {
            "fidelity" => (1, ms_packets),
            "stable" => {
                let rtp = (ms_packets * 4)
                    .max(64)
                    .max(ms_packets)
                    .min(Self::MAX_RTP_BUFFER_PACKETS);
                // PCM stash depth must exceed balanced; RTP alone does not fix capture jitter.
                (11, rtp)
            }
            _ => (
                7,
                (ms_packets + 80)
                    .max(120)
                    .max(ms_packets)
                    .min(Self::MAX_RTP_BUFFER_PACKETS),
            ),
        }
    }

    fn ms_to_packets(delay_ms: i32) -> i32 {
        let f = (delay_ms as f64 / 1000.0 * Self::SAMPLE_RATE as f64 / Self::FRAME_SAMPLES as f64)
            .ceil();
        (f as i32).max(4)
    }

    pub fn delay_ms_to_latency_frames(delay_ms: i32) -> i32 {
        (delay_ms as f64 * (Self::DEFAULT_LATENCY_FRAMES as f64 / Self::DEFAULT_DELAY_MS as f64))
            .round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balanced_80ms() {
        let s = AppSettings::default();
        let p = StreamingProfileResolver::resolve(&s, None);
        assert_eq!(p.playback_delay_ms, 80);
        assert_eq!(p.latency_frames, 4410);
        assert_eq!(p.prebuffer_frames, 7);
        assert!(p.rtp_buffer_packets >= 120);
        assert!(p.stability_adapt);
    }

    #[test]
    fn fidelity_no_adapt() {
        let s = AppSettings {
            streaming_quality_preset: "fidelity".into(),
            ..Default::default()
        };
        let p = StreamingProfileResolver::resolve(&s, None);
        assert_eq!(p.prebuffer_frames, 1);
        assert!(!p.stability_adapt);
    }

    #[test]
    fn cli_overrides_settings_delay() {
        let s = AppSettings::default();
        let cli = StreamProfileOverrides {
            delay_ms: Some(100),
            quality_preset: None,
        };
        let p = StreamingProfileResolver::resolve(&s, Some(&cli));
        assert_eq!(p.playback_delay_ms, 100);
        assert_eq!(p.delay_source, OverrideSource::Cli);
    }

    #[test]
    fn delay_latency_linear_scaling() {
        assert_eq!(
            StreamingProfileResolver::delay_ms_to_latency_frames(80),
            4410
        );
        assert_eq!(
            StreamingProfileResolver::delay_ms_to_latency_frames(200),
            11025
        );
    }
}
