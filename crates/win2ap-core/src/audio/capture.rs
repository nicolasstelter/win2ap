use crossbeam_channel::{Receiver, Sender};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use wasapi::*;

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
    pub fn start(render_device_id: Option<&str>) -> anyhow::Result<Self> {
        let (tx, rx) = crossbeam_channel::bounded(512);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let id = render_device_id.map(|s| s.to_string());

        let handle = thread::spawn(move || {
            if let Err(e) = capture_loop(tx, id.as_deref(), stop_flag) {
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

fn capture_loop(tx: Sender<FramePcm>, device_id: Option<&str>, stop: Arc<AtomicBool>) -> anyhow::Result<()> {
    let _ = initialize_mta();
    let device = match device_id {
        Some(id) => super::devices::device_by_id(id)?,
        None => get_default_device(&Direction::Render)?,
    };

    let mut audio_client = device.get_iaudioclient()?;
    let desired_format = WaveFormat::new(32, 32, &SampleType::Float, SAMPLE_RATE as usize, 2, None);
    let blockalign = desired_format.get_blockalign() as usize;
    let (_, min_time) = audio_client.get_periods()?;

    audio_client.initialize_client(
        &desired_format,
        min_time,
        &Direction::Capture,
        &ShareMode::Shared,
        true,
    )?;

    let h_event = audio_client.set_get_eventhandle()?;
    let capture_client = audio_client.get_audiocaptureclient()?;
    audio_client.start_stream()?;

    let mut queue: VecDeque<u8> = VecDeque::new();
    let frame_bytes = PCM_FRAME_BYTES;
    let frame_ticks = Duration::from_secs_f64(352.0 / SAMPLE_RATE as f64);
    let mut next_tick = Instant::now();

    while !stop.load(Ordering::SeqCst) {
        let _ = capture_client.read_from_device_to_deque(&mut queue);
        while queue.len() >= frame_bytes {
            let mut pcm = [0i16; PCM_FRAME_SAMPLES];
            let mut raw = vec![0u8; frame_bytes];
            for b in raw.iter_mut() {
                *b = queue.pop_front().unwrap_or(0);
            }
            float_bytes_to_s16(&raw, &mut pcm, blockalign);
            if tx.send(pcm).is_err() {
                audio_client.stop_stream()?;
                return Ok(());
            }
            next_tick += frame_ticks;
            let wait = next_tick.saturating_duration_since(Instant::now());
            if wait > Duration::ZERO {
                thread::sleep(wait.min(Duration::from_millis(50)));
            } else if Instant::now().duration_since(next_tick) > frame_ticks * 4 {
                next_tick = Instant::now();
            }
        }
        if h_event.wait_for_event(50).is_err() && queue.len() < frame_bytes {
            thread::sleep(Duration::from_millis(2));
        }
    }
    audio_client.stop_stream()?;
    Ok(())
}

fn float_bytes_to_s16(raw: &[u8], out: &mut [i16; PCM_FRAME_SAMPLES], blockalign: usize) {
    let mut idx = 0;
    let mut byte_i = 0;
    while byte_i + 8 <= raw.len() && idx + 1 < out.len() {
        let l = f32::from_le_bytes(raw[byte_i..byte_i + 4].try_into().unwrap());
        let r = f32::from_le_bytes(raw[byte_i + 4..byte_i + 8].try_into().unwrap());
        out[idx] = (l.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        out[idx + 1] = (r.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        idx += 2;
        byte_i += blockalign.max(8);
    }
    while idx < out.len() {
        out[idx] = 0;
        idx += 1;
    }
}