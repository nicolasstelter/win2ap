#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthEpisode {
    PcmBackpressure,
    PcmUnderrun,
    PcmDrop,
    CaptureStarvation,
    StashBacklog,
    RtpBackpressure,
    Recovered,
    Disconnect,
    Reconnecting,
    GiveUp,
    StabilityTier,
    RtspRetry,
    TvPause,
    TvPlay,
    Calibration,
    Diagnosis,
}

impl HealthEpisode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PcmBackpressure => "pcm_backpressure",
            Self::PcmUnderrun => "pcm_underrun",
            Self::PcmDrop => "pcm_drop",
            Self::CaptureStarvation => "capture_starvation",
            Self::StashBacklog => "stash_backlog",
            Self::RtpBackpressure => "rtp_backpressure",
            Self::Recovered => "recovered",
            Self::Disconnect => "disconnect",
            Self::Reconnecting => "reconnecting",
            Self::GiveUp => "give_up",
            Self::StabilityTier => "stability_tier",
            Self::RtspRetry => "rtsp_retry",
            Self::TvPause => "tv_pause",
            Self::TvPlay => "tv_play",
            Self::Calibration => "calibration",
            Self::Diagnosis => "diagnosis",
        }
    }

    pub fn format_line(self, detail: &str) -> String {
        format!("[health] episode={} detail={}", self.as_str(), detail)
    }
}

pub struct HealthCounters {
    pub pcm: u32,
    pub pcm_underrun: u32,
    pub pcm_drop: u32,
    pub capture_starvation: u32,
    pub stash_backlog: u32,
    pub rtp: u32,
    pub recovered: u32,
    pub disconnect: u32,
    pub stability_tier: u32,
    pub tv_pause: u32,
}

impl Default for HealthCounters {
    fn default() -> Self {
        Self {
            pcm: 0,
            pcm_underrun: 0,
            pcm_drop: 0,
            capture_starvation: 0,
            stash_backlog: 0,
            rtp: 0,
            recovered: 0,
            disconnect: 0,
            stability_tier: 0,
            tv_pause: 0,
        }
    }
}

impl HealthCounters {
    pub fn record_line(&mut self, line: &str) {
        if !line.starts_with("[health] episode=") {
            return;
        }
        if line.contains("episode=pcm_backpressure") {
            self.pcm += 1;
        } else if line.contains("episode=pcm_underrun") {
            self.pcm_underrun += 1;
        } else if line.contains("episode=pcm_drop") {
            self.pcm_drop += 1;
        } else if line.contains("episode=capture_starvation") {
            self.capture_starvation += 1;
        } else if line.contains("episode=stash_backlog") {
            self.stash_backlog += 1;
        } else if line.contains("episode=rtp_backpressure") {
            self.rtp += 1;
        } else if line.contains("episode=recovered") {
            self.recovered += 1;
        } else if line.contains("episode=disconnect") {
            self.disconnect += 1;
        } else if line.contains("episode=stability_tier") {
            self.stability_tier += 1;
        } else if line.contains("episode=tv_pause") {
            self.tv_pause += 1;
        }
    }

    pub fn summary_suffix(&self, profile: &str, metrics_suffix: &str) -> String {
        format!(
            "session summary: duration={{duration}}s health_pcm={} health_pcm_underrun={} health_pcm_drop={} health_capture_starvation={} health_stash_backlog={} health_rtp={} health_recovered={} health_disconnect={} health_stability_tier={} health_tv_pause={} {metrics_suffix} {profile}",
            self.pcm,
            self.pcm_underrun,
            self.pcm_drop,
            self.capture_starvation,
            self.stash_backlog,
            self.rtp,
            self.recovered,
            self.disconnect,
            self.stability_tier,
            self.tv_pause,
        )
    }
}

/// Record adaptive stress and emit a `stability_tier` line when tier changes.
pub fn record_stress_logged(
    stability: &mut crate::stability::StabilityController,
    kind: &'static str,
    on_log: &mut impl FnMut(&str),
) {
    if let Some(line) = stability.record_stress(kind) {
        on_log(&line);
    }
}

pub fn should_show_in_tray(line: &str) -> bool {
    if line.starts_with("[health]") {
        return line.contains("episode=recovered")
            || line.contains("episode=reconnecting")
            || line.contains("episode=disconnect")
            || line.contains("episode=stability_tier")
            || line.contains("episode=give_up")
            || line.contains("episode=rtsp_retry")
            || line.contains("episode=tv_pause")
            || (line.contains("episode=network_stats")
                && (line.contains("stress=busy") || line.contains("stress=lossy")));
    }
    line.starts_with("[stats]")
        || line.starts_with("[debug] audio packet send stats")
        || line.to_lowercase().contains("pre-buffer ready")
        || line.contains("NEED_PIN")
        || line.contains("pair_failed")
        || line.starts_with("[device]")
        || line.starts_with("[error]")
        || line == "READY"
        || line.contains("Connected — streaming")
        || line.starts_with("Using ")
        || line.starts_with("WARNING:")
        || line.contains("Pairing failed")
        || line.contains("Submitting pairing code")
        || line.contains("Using saved pairing")
        || line.contains("Using saved auth")
}

pub fn tray_message_for_health(line: &str) -> Option<String> {
    if line.contains("episode=rtsp_retry") {
        return Some("Rejoining AirPlay control link…".into());
    }
    if line.contains("episode=tv_pause") {
        return Some("Apple TV paused playback — resuming…".into());
    }
    if line.contains("episode=recovered") && line.contains("tv_pause_auto_resume") {
        return Some("Playback resumed on TV.".into());
    }
    if line.contains("episode=recovered") && line.contains("airplay_reconnect") {
        return Some("AirPlay connection restored.".into());
    }
    if line.contains("episode=reconnecting") {
        return Some("Reconnecting to your speaker…".into());
    }
    if line.contains("episode=disconnect") {
        return Some("AirPlay disconnected — trying to recover…".into());
    }
    if line.contains("episode=give_up") {
        return Some("Could not reconnect — stop, then start streaming again.".into());
    }
    if line.contains("episode=network_stats") {
        if line.contains("stress=lossy") {
            return Some(
                "Your speaker asked for audio the stream couldn’t recover — you may have heard a glitch. \
                 Stats don’t always match what you hear; try Stable preset or wired Wi‑Fi."
                    .into(),
            );
        }
        if line.contains("stress=busy") {
            return Some(
                "Wi‑Fi looks busy — if playback glitches, try Settings → Stable or a wired connection."
                    .into(),
            );
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_episode_as_str_roundtrip() {
        let cases = [
            (HealthEpisode::PcmBackpressure, "pcm_backpressure"),
            (HealthEpisode::RtpBackpressure, "rtp_backpressure"),
            (HealthEpisode::Recovered, "recovered"),
            (HealthEpisode::Disconnect, "disconnect"),
            (HealthEpisode::Reconnecting, "reconnecting"),
            (HealthEpisode::GiveUp, "give_up"),
            (HealthEpisode::StabilityTier, "stability_tier"),
            (HealthEpisode::RtspRetry, "rtsp_retry"),
            (HealthEpisode::TvPause, "tv_pause"),
            (HealthEpisode::TvPlay, "tv_play"),
            (HealthEpisode::Calibration, "calibration"),
            (HealthEpisode::Diagnosis, "diagnosis"),
        ];
        for (ep, slug) in cases {
            assert_eq!(ep.as_str(), slug);
            assert!(ep.format_line("x").contains(slug));
        }
    }

    #[test]
    fn health_episode_format_line() {
        let line = HealthEpisode::Disconnect.format_line("peer closed");
        assert_eq!(
            line,
            "[health] episode=disconnect detail=peer closed"
        );
    }

    #[test]
    fn health_counters_record_and_summary() {
        let mut c = HealthCounters::default();
        c.record_line("[health] episode=pcm_backpressure detail=x");
        c.record_line("[health] episode=rtp_backpressure detail=x");
        c.record_line("[health] episode=recovered detail=x");
        c.record_line("[health] episode=disconnect detail=x");
        c.record_line("[health] episode=tv_pause detail=x");
        c.record_line("not health");
        assert_eq!(c.pcm, 1);
        assert_eq!(c.rtp, 1);
        assert_eq!(c.recovered, 1);
        assert_eq!(c.disconnect, 1);
        assert_eq!(c.tv_pause, 1);
        let suffix = c.summary_suffix("profile=balanced", "metrics_capture_p95=-");
        assert!(suffix.contains("health_pcm=1"));
        assert!(suffix.contains("health_rtp=1"));
        assert!(suffix.contains("metrics_capture_p95=-"));
        assert!(suffix.contains("profile=balanced"));
    }

    #[test]
    fn should_show_in_tray_health_episodes() {
        assert!(should_show_in_tray(
            "[health] episode=recovered detail=airplay_reconnect"
        ));
        assert!(should_show_in_tray("[health] episode=reconnecting detail=x"));
        assert!(should_show_in_tray("[health] episode=disconnect detail=x"));
        assert!(should_show_in_tray("[health] episode=stability_tier detail=x"));
        assert!(should_show_in_tray("[health] episode=give_up detail=x"));
        assert!(should_show_in_tray("[health] episode=rtsp_retry detail=x"));
        assert!(should_show_in_tray("[health] episode=tv_pause detail=x"));
        assert!(!should_show_in_tray(
            "[health] episode=pcm_backpressure detail=x"
        ));
        assert!(!should_show_in_tray(
            "[health] episode=network_stats detail=rt_req_per_min=1.0 stress=normal"
        ));
        assert!(should_show_in_tray(
            "[health] episode=network_stats detail=rt_req_per_min=10.0 stress=busy"
        ));
    }

    #[test]
    fn should_show_in_tray_other_signals() {
        assert!(should_show_in_tray("[stats] foo"));
        assert!(should_show_in_tray("NEED_PIN"));
        assert!(should_show_in_tray("READY"));
        assert!(should_show_in_tray("Connected — streaming"));
        assert!(!should_show_in_tray("[health] episode=pcm_backpressure"));
        assert!(!should_show_in_tray("random log line"));
    }

    #[test]
    fn tray_message_for_health_golden() {
        assert_eq!(
            tray_message_for_health("[health] episode=rtsp_retry detail=x"),
            Some("Rejoining AirPlay control link…".into())
        );
        assert_eq!(
            tray_message_for_health("[health] episode=tv_pause detail=x"),
            Some("Apple TV paused playback — resuming…".into())
        );
        assert_eq!(
            tray_message_for_health(
                "[health] episode=recovered detail=tv_pause_auto_resume"
            ),
            Some("Playback resumed on TV.".into())
        );
        assert_eq!(
            tray_message_for_health("[health] episode=recovered detail=airplay_reconnect"),
            Some("AirPlay connection restored.".into())
        );
        assert_eq!(
            tray_message_for_health("[health] episode=reconnecting detail=x"),
            Some("Reconnecting to your speaker…".into())
        );
        assert_eq!(
            tray_message_for_health("[health] episode=disconnect detail=x"),
            Some("AirPlay disconnected — trying to recover…".into())
        );
        assert_eq!(
            tray_message_for_health("[health] episode=give_up detail=x"),
            Some("Could not reconnect — stop, then start streaming again.".into())
        );
    }
}