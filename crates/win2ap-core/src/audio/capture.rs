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

/// WASAPI capture endpoint (loopback on a render device, or a recording device).
#[derive(Debug, Clone)]
pub enum CaptureSource {
    LoopbackRender {
        render_device_id: Option<String>,
    },
    DirectCapture {
        capture_device_id: String,
    },
}

pub struct LoopbackCapture {
    rx: Option<Receiver<FramePcm>>,
    thread: CaptureThread,
    restart: Arc<AtomicBool>,
}

impl LoopbackCapture {
    pub fn start(
        source: CaptureSource,
        health_tx: Option<Sender<String>>,
        metrics: Option<Arc<Mutex<StreamMetrics>>>,
    ) -> anyhow::Result<Self> {
        Self::start_with_restart(source, health_tx, metrics, Arc::new(AtomicBool::new(false)))
    }

    pub fn start_with_restart(
        source: CaptureSource,
        health_tx: Option<Sender<String>>,
        metrics: Option<Arc<Mutex<StreamMetrics>>>,
        restart: Arc<AtomicBool>,
    ) -> anyhow::Result<Self> {
        let (tx, rx) = crossbeam_channel::bounded(1024);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let restart_flag = Arc::clone(&restart);
        let metrics_alive = metrics.clone();

        let handle = thread::spawn(move || {
            if let Some(ref m) = metrics_alive {
                m.lock().set_capture_thread_alive(true);
            }
            if let Err(e) = capture_loop(tx, source, stop_flag, restart_flag, health_tx, metrics) {
                tracing::error!("capture loop ended: {e:#}");
            }
            if let Some(ref m) = metrics_alive {
                m.lock().set_capture_thread_alive(false);
            }
        });

        Ok(Self {
            rx: Some(rx),
            thread: CaptureThread {
                stop,
                handle: Some(handle),
            },
            restart,
        })
    }

    pub fn request_restart(&self) {
        self.restart.store(true, Ordering::SeqCst);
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
    source: CaptureSource,
    stop: Arc<AtomicBool>,
    restart: Arc<AtomicBool>,
    health_tx: Option<Sender<String>>,
    metrics: Option<Arc<Mutex<StreamMetrics>>>,
) -> anyhow::Result<()> {
    let _ = initialize_mta();
    loop {
        if stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        restart.store(false, Ordering::SeqCst);
        match capture_session(
            tx.clone(),
            source.clone(),
            Arc::clone(&stop),
            Arc::clone(&restart),
            health_tx.clone(),
            metrics.clone(),
        ) {
            Ok(()) if stop.load(Ordering::SeqCst) => return Ok(()),
            Ok(()) if restart.load(Ordering::SeqCst) => {
                if let Some(ref health) = health_tx {
                    let _ = health.try_send(
                        HealthEpisode::Recovered.format_line("capture_thread_restart"),
                    );
                }
                thread::sleep(Duration::from_millis(40));
                continue;
            }
            Ok(()) => return Ok(()),
            Err(e) => {
                if stop.load(Ordering::SeqCst) {
                    return Ok(());
                }
                if let Some(ref health) = health_tx {
                    let _ = health.try_send(HealthEpisode::CaptureStarvation.format_line(
                        &format!("capture session error ({e:#}); restarting"),
                    ));
                }
                thread::sleep(Duration::from_millis(80));
            }
        }
    }
}

fn capture_session(
    tx: Sender<FramePcm>,
    source: CaptureSource,
    stop: Arc<AtomicBool>,
    restart: Arc<AtomicBool>,
    health_tx: Option<Sender<String>>,
    metrics: Option<Arc<Mutex<StreamMetrics>>>,
) -> anyhow::Result<()> {
    let loopback = match &source {
        CaptureSource::LoopbackRender { render_device_id } => {
            let device = match render_device_id.as_deref() {
                Some(id) => super::devices::device_by_id(id)?,
                None => get_default_device(&Direction::Render)?,
            };
            (device, true)
        }
        CaptureSource::DirectCapture {
            capture_device_id,
        } => (
            super::devices::capture_device_by_id(capture_device_id)?,
            false,
        ),
    };
    let (device, loopback) = loopback;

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
    let capture_mode = if loopback {
        "loopback"
    } else {
        "direct_capture"
    };
    let calibration_detail = format!(
        "mode={capture_mode} rate={input_rate} channels={channels} sample_type={sample_type_name} period_default_us={def_period} period_min_us={min_time}"
    );
    if let Some(ref health) = health_tx {
        let _ = health.try_send(HealthEpisode::Calibration.format_line(&calibration_detail));
    }

    audio_client.initialize_client(
        &mix_format,
        min_time,
        &Direction::Capture,
        &ShareMode::Shared,
        loopback,
    )?;

    let h_event = audio_client.set_get_eventhandle()?;
    let capture_client = audio_client.get_audiocaptureclient()?;
    audio_client.start_stream()?;

    let mut queue: VecDeque<u8> = VecDeque::new();
    let mut pipeline = CapturePcmPipeline::new(input_rate)?;
    let mut last_queue_full_log = Instant::now() - Duration::from_secs(60);
    let mut dropped_frames: u64 = 0;
    // Pad silence only when capture is truly idle. At 48 kHz the resampler holds ~11 ms of audio
    // before emitting a frame; injecting silence every ~8 ms caused zipper noise / crackle.
    let frame_period =
        Duration::from_micros((352_u64 * 1_000_000).saturating_div(SAMPLE_RATE as u64).max(1));
    let silence_pad_after = if input_rate == SAMPLE_RATE {
        frame_period * 2
    } else {
        frame_period * 6
    };
    let mut last_frame_sent = Instant::now();

    while !stop.load(Ordering::SeqCst) && !restart.load(Ordering::SeqCst) {
        if let Some(ref m) = metrics {
            m.lock().record_capture_heartbeat();
        }
        let read = capture_client.read_from_device_to_deque(&mut queue);
        if read.is_ok() {
            if let Some(ref m) = metrics {
                m.lock().record_wasapi_packet();
                m.lock()
                    .record_resampler_pending(pipeline.pending_sample_count() as u32);
            }
        }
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
                    Err(crossbeam_channel::TrySendError::Full(frame)) => {
                        dropped_frames += 1;
                        if let Some(ref m) = metrics {
                            m.lock().record_dropped_frames(dropped_frames);
                        }
                        match tx.send_timeout(frame, Duration::from_millis(12)) {
                            Ok(()) => {
                                last_frame_sent = Instant::now();
                                if let Some(ref m) = metrics {
                                    m.lock().record_capture_frame_emitted();
                                }
                            }
                            Err(_) => {
                                if last_queue_full_log.elapsed() > Duration::from_secs(2) {
                                    last_queue_full_log = Instant::now();
                                    if let Some(ref health) = health_tx {
                                        let _ = health.try_send(
                                            HealthEpisode::CaptureStarvation.format_line(
                                                &format!(
                                                    "pcm capture queue full (dropped_frames_total={dropped_frames})"
                                                ),
                                            ),
                                        );
                                    }
                                }
                                break;
                            }
                        }
                    }
                    Err(crossbeam_channel::TrySendError::Disconnected(_)) => {
                        audio_client.stop_stream()?;
                        return Ok(());
                    }
                }
            }
        }
        if queue.is_empty()
            && pipeline.has_audio_buffered()
            && last_frame_sent.elapsed() > silence_pad_after
        {
            let _ = pipeline.flush_resampler_partial();
            for frame in pipeline.drain_frames() {
                if tx.try_send(frame).is_ok() {
                    last_frame_sent = Instant::now();
                    if let Some(ref m) = metrics {
                        m.lock().record_capture_frame_emitted();
                    }
                }
            }
        }
        if last_frame_sent.elapsed() > silence_pad_after
            && queue.is_empty()
            && !pipeline.has_audio_buffered()
        {
            let silence = [0i16; PCM_FRAME_SAMPLES];
            if tx.try_send(silence).is_ok() {
                last_frame_sent = Instant::now();
                if let Some(ref m) = metrics {
                    m.lock().record_silence_pad();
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