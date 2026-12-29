//! WASAPI shared-mode render sink for AirPlay receive playout.

use cidermill_airplay::receiver::SinkDelay;
use std::time::Duration;
use wasapi::*;

const DEVICE_LATENCY: Duration = Duration::from_millis(30);

pub struct WasapiPcmSink {
    sample_rate: u32,
    channels: u8,
    play_end: Option<Duration>,
    _audio_client: AudioClient,
    render_client: AudioRenderClient,
    blockalign: usize,
    format: SampleType,
}

impl WasapiPcmSink {
    pub fn open(
        device_id: Option<&str>,
        sample_rate: u32,
        channels: u8,
    ) -> anyhow::Result<Self> {
        let _ = initialize_mta();
        let device = match device_id {
            Some(id) => super::devices::device_by_id(id)?,
            None => get_default_device(&Direction::Render)?,
        };
        let mut audio_client = device.get_iaudioclient()?;
        let ch = channels.max(1) as u16;
        let desired = WaveFormat::new(
            16,
            16,
            &SampleType::Int,
            sample_rate as usize,
            ch as usize,
            None,
        );
        let (_, min_time) = audio_client.get_periods()?;
        audio_client.initialize_client(
            &desired,
            min_time,
            &Direction::Render,
            &ShareMode::Shared,
            true,
        )?;
        let render_client = audio_client.get_audiorenderclient()?;
        audio_client.start_stream()?;
        let blockalign = desired.get_blockalign() as usize;
        Ok(Self {
            sample_rate,
            channels,
            play_end: None,
            _audio_client: audio_client,
            render_client,
            blockalign,
            format: SampleType::Int,
        })
    }

    pub fn delay(&self, now: Duration) -> SinkDelay {
        let queued = self
            .play_end
            .map_or(Duration::ZERO, |end| end.saturating_sub(now));
        SinkDelay::Known(queued + DEVICE_LATENCY)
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
        if samples.is_empty() {
            return;
        }
        let ch = usize::from(self.channels.max(1));
        let total_frames = samples.len() / ch;
        let Ok(buffer_frame_count) = self._audio_client.get_available_space_in_frames() else {
            return;
        };
        if buffer_frame_count == 0 {
            return;
        }
        let to_write = total_frames.min(buffer_frame_count as usize);
        let mut bytes = vec![0u8; to_write * self.blockalign];
        for (frame, chunk) in samples
            .chunks(ch)
            .take(to_write)
            .enumerate()
        {
            let base = frame * self.blockalign;
            match self.format {
                SampleType::Int => {
                    for (c, sample) in chunk.iter().enumerate() {
                        let off = base + c * 2;
                        if off + 1 < bytes.len() {
                            bytes[off] = *sample as u8;
                            bytes[off + 1] = (*sample >> 8) as u8;
                        }
                    }
                }
                SampleType::Float => {
                    for (c, sample) in chunk.iter().enumerate() {
                        let off = base + c * 4;
                        if off + 3 < bytes.len() {
                            let f = (*sample as f32) / 32768.0;
                            bytes[off..off + 4].copy_from_slice(&f.to_le_bytes());
                        }
                    }
                }
            }
        }
        let _ = self
            .render_client
            .write_to_device(to_write, &bytes, None);
    }
}