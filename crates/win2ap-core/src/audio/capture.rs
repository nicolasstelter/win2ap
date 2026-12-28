use crate::health::HealthEpisode;
use crate::stream_metrics::StreamMetrics;
use crossbeam_channel::{Receiver, Sender};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use wasapi::*;

use super::resample::CapturePcmPipeline;

pub const SAMPLE_RATE: u32 = 44100;
pub const PCM_FRAME_SAMPLES: usize = 352 * 2;
pub const PCM_FRAME_BYTES: usize = PCM_FRAME_SAMPLES * 2;

pub type FramePcm = [i16; PCM_FRAME_SAMPLES];

struct CaptureThread {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

pub struct LoopbackCapture {
    rx: Option<Receiver<FramePcm>>,
    thread: CaptureThread,
}

impl LoopbackCapture {
    pub fn start(
        render_device_id: Option<&str>,
        health_tx: Option<Sender<String>>,
        metrics: Option<Arc<Mutex<StreamMetrics>>>,
    ) -> anyhow::Result<Self> {
        let (tx, rx) = crossbeam_channel::bounded(256);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let id = render_device_id.map(|s| s.to_string());

        let handle = thread::spawn(move || {
            if let Err(e) = capture_loop(tx, id.as_deref(), stop_flag, health_tx, metrics) {
                tracing::error!("capture loop ended: {e:#}");
            }
        });

        Ok(Self {
            rx: Some(rx),
            thread: CaptureThread {
                stop,
                handle: Some(handle),
            },
        })
    }

    pub fn take_receiver(&mut self) -> Receiver<FramePcm> {
        self.rx.take().expect("pcm receiver already taken")
    }

    pub fn recv_frame(&self, timeout: Duration) -> Option<FramePcm> {
        self.rx.as_ref()?.recv_timeout(timeout).ok()
    }
}

impl Drop for LoopbackCapture {
    fn drop(&mut self) {
        self.thread.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.thread.handle.take() {
            let _ = h.join();
        }
    }
}

fn capture_loop(
    tx: Sender<FramePcm>,
    device_id: Option<&str>,
    stop: Arc<AtomicBool>,
    health_tx: Option<Sender<String>>,
    metrics: Option<Arc<Mutex<StreamMetrics>>>,
) -> anyhow::Result<()> {
    let _ = initialize_mta();
    let device = match device_id {
        Some(id) => super::devices::device_by_id(id)?,
        None => get_default_device(&Direction::Render)?,
    };

    let mut audio_client = device.get_iaudioclient()?;
    let mix_format = audio_client
        .get_mixformat()
        .unwrap_or_else(|_| WaveFormat::new(32, 32, &SampleType::Float, 48000, 2, None));
    let input_rate = mix_format.get_samplespersec();
    let channels = mix_format.get_nchannels().max(1) as usize;
    let blockalign = mix_format.get_blockalign().max(1) as usize;
    let sample_type = mix_format.get_subformat().unwrap_or(SampleType::Float);
    let (def_period, min_time) = audio_client.get_periods()?;
    let sample_type_name = match sample_type {
        SampleType::Float => "float",
        SampleType::Int => "int",
    };
    let calibration_detail = format!(
        "rate={input_rate} channels={channels} sample_type={sample_type_name} period_default_us={def_period} period_min_us={min_time}"
    );
    if let Some(ref health) = health_tx {
        let _ = health.try_send(HealthEpisode::Calibration.format_line(&calibration_detail));
    }

    audio_client.initialize_client(
        &mix_format,
        min_time,
        &Direction::Capture,
        &ShareMode::Shared,
        true,
    )?;

    let h_event = audio_client.set_get_eventhandle()?;
    let capture_client = audio_client.get_audiocaptureclient()?;
    audio_client.start_stream()?;

    let mut queue: VecDeque<u8> = VecDeque::new();
    let mut pipeline = CapturePcmPipeline::new(input_rate)?;
    let mut last_queue_full_log = Instant::now() - Duration::from_secs(60);
    let mut dropped_frames: u64 = 0;
    // Keep PCM cadence when WASAPI loopback goes quiet (empty buffers during silence).
    let frame_period =
        Duration::from_micros((352_u64 * 1_000_000).saturating_div(SAMPLE_RATE as u64).max(1));
    let mut last_frame_sent = Instant::now();

    while !stop.load(Ordering::SeqCst) {
        let _ = capture_client.read_from_device_to_deque(&mut queue);
        while queue.len() >= blockalign {
            let mut frame_bytes = vec![0u8; blockalign];
            for b in frame_bytes.iter_mut() {
                *b = queue.pop_front().unwrap_or(0);
            }
            if let Some((l, r)) = decode_stereo_frame(&frame_bytes, channels, &sample_type) {
                pipeline.push_stereo(l, r)?;
            }
            for frame in pipeline.drain_frames() {
                match tx.try_send(frame) {
                    Ok(()) => {
                        last_frame_sent = Instant::now();
                        if let Some(ref m) = metrics {
                            m.lock().record_capture_frame_emitted();
                        }
                    }
                    Err(crossbeam_channel::TrySendError::Full(_)) => {
                        dropped_frames += 1;
                        if last_queue_full_log.elapsed() > Duration::from_secs(2) {
                            last_queue_full_log = Instant::now();
                            if let Some(ref health) = health_tx {
                                let _ = health.try_send(HealthEpisode::CaptureStarvation.format_line(
                                    &format!(
                                        "pcm capture queue full (dropped_frames_total={dropped_frames})"
                                    ),
                                ));
                            }
                        }
                        break;
                    }
                    Err(crossbeam_channel::TrySendError::Disconnected(_)) => {
                        audio_client.stop_stream()?;
                        return Ok(());
                    }
                }
            }
        }
        if last_frame_sent.elapsed() > frame_period {
            let silence = [0i16; PCM_FRAME_SAMPLES];
            if tx.try_send(silence).is_ok() {
                last_frame_sent = Instant::now();
                if let Some(ref m) = metrics {
                    m.lock().record_capture_frame_emitted();
                }
            }
        }
        if h_event.wait_for_event(50).is_err() && queue.is_empty() {
            thread::sleep(Duration::from_millis(2));
        }
    }
    audio_client.stop_stream()?;
    Ok(())
}

pub(crate) fn decode_stereo_frame(raw: &[u8], channels: usize, sample_type: &SampleType) -> Option<(f32, f32)> {
    let mut samples = Vec::with_capacity(channels);
    match sample_type {
        SampleType::Float => {
            if raw.len() < channels * 4 {
                return None;
            }
            for ch in 0..channels {
                let off = ch * 4;
                samples.push(f32::from_le_bytes(raw[off..off + 4].try_into().ok()?));
            }
        }
        SampleType::Int => {
            if raw.len() < channels * 2 {
                return None;
            }
            for ch in 0..channels {
                let off = ch * 2;
                let s = i16::from_le_bytes(raw[off..off + 2].try_into().ok()?);
                samples.push(s as f32 / i16::MAX as f32);
            }
        }
    }
    let l = samples.first().copied().unwrap_or(0.0);
    let r = if channels > 1 {
        samples.get(1).copied().unwrap_or(l)
    } else {
        l
    };
    Some((l, r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_float_stereo() {
        let l = 0.25f32;
        let r = -0.5f32;
        let mut raw = Vec::new();
        raw.extend_from_slice(&l.to_le_bytes());
        raw.extend_from_slice(&r.to_le_bytes());
        let (dl, dr) = decode_stereo_frame(&raw, 2, &SampleType::Float).expect("decode");
        assert!((dl - l).abs() < 1e-6);
        assert!((dr - r).abs() < 1e-6);
    }

    #[test]
    fn decode_float_mono_duplicates_channel() {
        let l = 0.75f32;
        let raw = l.to_le_bytes().to_vec();
        let (dl, dr) = decode_stereo_frame(&raw, 1, &SampleType::Float).expect("decode");
        assert!((dl - l).abs() < 1e-6);
        assert!((dr - l).abs() < 1e-6);
    }

    #[test]
    fn decode_int_stereo() {
        let l_s: i16 = 16_000;
        let r_s: i16 = -8_000;
        let mut raw = Vec::new();
        raw.extend_from_slice(&l_s.to_le_bytes());
        raw.extend_from_slice(&r_s.to_le_bytes());
        let (dl, dr) = decode_stereo_frame(&raw, 2, &SampleType::Int).expect("decode");
        assert!((dl - l_s as f32 / i16::MAX as f32).abs() < 1e-5);
        assert!((dr - r_s as f32 / i16::MAX as f32).abs() < 1e-5);
    }

    #[test]
    fn decode_short_buffer_returns_none() {
        assert!(decode_stereo_frame(&[0u8; 3], 2, &SampleType::Float).is_none());
        assert!(decode_stereo_frame(&[0u8; 1], 1, &SampleType::Int).is_none());
    }
}