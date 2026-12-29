//! WASAPI shared-mode render sink for AirPlay receive playout.

use crate::adapters::wasapi::HostRenderSession;
use crate::audio::playout::QueueDelay;
use std::time::Duration;

const DEVICE_LATENCY: Duration = Duration::from_millis(30);

pub struct WasapiPcmSink {
    sample_rate: u32,
    channels: u8,
    play_end: Option<Duration>,
    session: HostRenderSession,
}

impl WasapiPcmSink {
    pub fn open(device_id: Option<&str>, sample_rate: u32, channels: u8) -> anyhow::Result<Self> {
        crate::adapters::wasapi::initialize_mta();
        let session = HostRenderSession::open(device_id, sample_rate, channels)
            .map_err(anyhow::Error::msg)?;
        Ok(Self {
            sample_rate,
            channels,
            play_end: None,
            session,
        })
    }

    pub fn delay(&self, now: Duration) -> QueueDelay {
        let queued = self
            .play_end
            .map_or(Duration::ZERO, |end| end.saturating_sub(now));
        QueueDelay::known_queued_plus_device_latency(queued, DEVICE_LATENCY)
    }

    pub fn flush(&mut self) {
        self.play_end = None;
    }

    pub fn silence(&mut self, now: Duration, frames: u32) {
        let samples = vec![0i16; frames as usize * usize::from(self.channels)];
        self.write(now, &samples);
    }

    /// Queue PCM; returns when the first sample should be heard.
    pub fn write(&mut self, now: Duration, samples: &[i16]) -> Duration {
        let rate = f64::from(self.sample_rate);
        let start = match self.play_end {
            Some(end) if end >= now => end,
            Some(_) => now,
            None => now,
        };
        self.push(samples);
        let frames = samples.len() / usize::from(self.channels.max(1));
        self.play_end = Some(start + Duration::from_secs_f64(frames as f64 / rate));
        start + DEVICE_LATENCY
    }

    fn push(&mut self, samples: &[i16]) {
        let _ = self.session.write_i16(samples, self.channels);
    }
}
