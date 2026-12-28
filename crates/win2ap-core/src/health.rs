#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthEpisode {
    PcmBackpressure,
    RtpBackpressure,
    Recovered,
    Disconnect,
    Reconnecting,
    GiveUp,
    StabilityTier,
    RtspRetry,
    TvPause,
    TvPlay,
}

impl HealthEpisode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PcmBackpressure => "pcm_backpressure",
            Self::RtpBackpressure => "rtp_backpressure",
            Self::Recovered => "recovered",
            Self::Disconnect => "disconnect",
            Self::Reconnecting => "reconnecting",
            Self::GiveUp => "give_up",
            Self::StabilityTier => "stability_tier",
            Self::RtspRetry => "rtsp_retry",
            Self::TvPause => "tv_pause",
            Self::TvPlay => "tv_play",
        }
    }

    pub fn format_line(self, detail: &str) -> String {
        format!("[health] episode={} detail={}", self.as_str(), detail)
    }
}

pub struct HealthCounters {
    pub pcm: u32,
    pub rtp: u32,
    pub recovered: u32,
    pub disconnect: u32,
    pub tv_pause: u32,
}

impl Default for HealthCounters {
    fn default() -> Self {
        Self {
            pcm: 0,
            rtp: 0,
            recovered: 0,
            disconnect: 0,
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
        } else if line.contains("episode=rtp_backpressure") {
            self.rtp += 1;
        } else if line.contains("episode=recovered") {
            self.recovered += 1;
        } else if line.contains("episode=disconnect") {
            self.disconnect += 1;
        } else if line.contains("episode=tv_pause") {
            self.tv_pause += 1;
        }
    }

    pub fn summary_suffix(&self, profile: &str) -> String {
        format!(
            "session summary: duration={{duration}}s health_pcm={} health_rtp={} health_recovered={} health_disconnect={} health_tv_pause={} {}",
            self.pcm, self.rtp, self.recovered, self.disconnect, self.tv_pause, profile
        )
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
            || line.contains("episode=tv_pause");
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
    None
}