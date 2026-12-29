use crate::audio::PCM_FRAME_SAMPLES;
use crate::health::{record_stress_logged, HealthEpisode};
use crate::health_supervisor::{classify, diagnosis_detail, DiagnosisClass, PipelineSnapshot};
use crate::profile::EffectiveStreamProfile;
use crate::stability::StabilityController;
use crate::network_stats::NetworkStatsTracker;
use crate::stream_metrics::StreamMetrics;
use parking_lot::Mutex;
use std::sync::Arc;
use cidermill_airplay::audio::{
    Action, AudioSendConfig, AudioSendState, RealtimeAction, RealtimeSender, Step, StreamFormat,
    StreamType, TimingMode,
};
use cidermill_airplay::pairing::HapCredentials;
use cidermill_airplay::client::PinKind;
use cidermill_airplay::session::events::EventInbox;
use cidermill_airplay::session::EventChannel;
use cidermill_airplay::command::{MrCommand, PlaybackState};
use cidermill_airplay::session::events::EventMessage;
use cidermill_airplay::{Auth, ControlChannel, NtpTimestamp, OsRng};
use crossbeam_channel::Receiver;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

pub struct SenderConfig<'a> {
    pub host: &'a str,
    pub port: u16,
    pub name: &'a str,
    pub credentials: Option<HapCredentials>,
    pub profile: &'a EffectiveStreamProfile,
    pub pin: Option<String>,
    /// After a disconnect, skip 1-frame warmup and flush queued capture before streaming.
    pub after_reconnect: bool,
    pub machine_extra_prebuffer: i32,
    pub live_machine_extra: Option<Arc<AtomicI32>>,
    pub metrics: Arc<Mutex<StreamMetrics>>,
    pub use_virtual_output: bool,
    pub capture_restart: Option<Arc<AtomicBool>>,
}

fn drain_pcm_queue(pcm_rx: &Receiver<[i16; PCM_FRAME_SAMPLES]>) -> usize {
    let mut n = 0usize;
    while pcm_rx.try_recv().is_ok() {
        n += 1;
    }
    n
}

/// Drop oldest queued capture frames so live latency cannot sit hundreds of ms behind.
fn bound_capture_queue(pcm_rx: &Receiver<[i16; PCM_FRAME_SAMPLES]>, keep: usize) -> usize {
    let mut dropped = 0usize;
    while pcm_rx.len() > keep {
        if pcm_rx.try_recv().is_ok() {
            dropped += 1;
        } else {
            break;
        }
    }
    dropped
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SendPhase {
    Warmup,
    Steady,
}

pub struct AirPlaySender;

impl AirPlaySender {
    pub fn run(
        cfg: SenderConfig<'_>,
        pcm_rx: &Receiver<[i16; PCM_FRAME_SAMPLES]>,
        capture_health_rx: &Receiver<String>,
        pin_rx: &Receiver<String>,
        stop: Arc<AtomicBool>,
        mut on_log: impl FnMut(&str) + Send + 'static,
    ) -> anyhow::Result<()> {
        if cfg.after_reconnect {
            let dropped = drain_pcm_queue(pcm_rx);
            if dropped > 0 {
                on_log(&format!(
                    "Flushed {dropped} captured frame(s) before reconnect stream."
                ));
            }
        }

        let mut channel = ControlChannel::builder(cfg.host)
            .port(cfg.port)
            .client_name(cfg.name)
            .timeout(Duration::from_secs(10))
            .connect()
            .map_err(|e| anyhow::anyhow!("connect failed: {e}"))?;

        if let Some(ref cred) = cfg.credentials {
            channel.authenticate(Auth::Stored(cred), &mut OsRng)?;
            on_log("Using saved auth for receiver.");
        } else if let Some(pin) = cfg.pin.clone().or_else(|| pin_rx.try_recv().ok()) {
            on_log(&format!("Submitting pairing code {pin}…"));
            let cred = channel.show_and_pair_hap(&pin, &mut OsRng)?;
            save_credentials(cfg.host, cfg.port, &cred)?;
            channel.authenticate(Auth::Stored(&cred), &mut OsRng)?;
            on_log("Pair-verify on this connection.");
        } else {
            channel.show_pin(PinKind::Hap)?;
            on_log("NEED_PIN");
            on_log("Enter the 4-digit code shown on your Apple TV.");
            let pin = pin_rx.recv().map_err(|_| anyhow::anyhow!("PIN cancelled"))?;
            on_log(&format!("Submitting pairing code {pin}…"));
            let cred = channel.pair_hap(pin.trim(), &mut OsRng)?;
            save_credentials(cfg.host, cfg.port, &cred)?;
            channel.authenticate(Auth::Stored(&cred), &mut OsRng)?;
            on_log("Pair-verify on this connection.");
        }

        let mut media_session = channel.start_media_session()?;
        let mut event_channel = media_session.events.take();
        let mut event_inbox = EventInbox::new();
        let _media_session = media_session;
        on_log("READY");
        on_log("Connected — streaming PC audio.");

        let local = channel.connection().local_ip();
        let data = UdpSocket::bind((local, 0))?;
        let control = UdpSocket::bind((local, 0))?;
        let format = StreamFormat::ALAC_44100_16_STEREO;
        let send_cfg = AudioSendConfig::generate(
            channel.connection(),
            StreamType::Realtime,
            format,
            control.local_addr()?.port(),
            TimingMode::Ntp,
            &mut OsRng,
        );
        let mut state = AudioSendState::new(send_cfg);
        let initial_machine_extra = cfg
            .live_machine_extra
            .as_ref()
            .map(|a| a.load(Ordering::Relaxed))
            .unwrap_or(cfg.machine_extra_prebuffer);
        let mut stability = StabilityController::new(
            cfg.profile,
            initial_machine_extra,
            cfg.use_virtual_output,
        );
        let metrics = Arc::clone(&cfg.metrics);
        let mut last_applied_jitter_margin: i32 = -1;
        let mut calibration_logged = false;
        let steady_prebuffer_frames = cfg.profile.prebuffer_frames.max(1) as usize;
        let warmup_prebuffer_frames = cfg.profile.warmup_prebuffer_frames().max(1) as usize;
        let uses_warmup = cfg.profile.uses_stream_warmup() && !cfg.after_reconnect;
        let mut send_phase = if uses_warmup {
            stability.set_adapt_enabled(false);
            SendPhase::Warmup
        } else {
            SendPhase::Steady
        };
        let clock = Instant::now();
        let mut streaming: Option<(RealtimeSender, Duration)> = None;
        let mut buffer = [0u8; 2048];
        let mut stash: Vec<i16> = Vec::new();
        let mut audio_started = false;
        let mut ready_streaming = false;
        let mut last_backpressure_log = Instant::now();
        let mut last_starvation_log = Instant::now() - Duration::from_secs(60);
        let mut last_drop_log = Instant::now() - Duration::from_secs(60);
        let mut last_backlog_log = Instant::now() - Duration::from_secs(60);
        let mut last_low_stash_log = Instant::now() - Duration::from_secs(60);
        let mut last_low_stash_stress = Instant::now() - Duration::from_secs(60);
        let mut last_pulse_log = Instant::now();
        let mut network_tracker = NetworkStatsTracker::new();
        let mut pulse_underruns: u32 = 0;
        let mut pulse_low_stash: u32 = 0;
        let mut prebuffer_logged = false;
        let mut startup_queue_bounded = false;
        let mut prebuffer_hold_since: Option<Instant> = None;
        let mut warmup_full_since: Option<Instant> = None;
        const STARTUP_BUFFER_HOLD: Duration = Duration::from_millis(250);
        const STARTUP_BUFFER_HOLD_VIRTUAL: Duration = Duration::from_millis(450);
        let mut playout_underrun = false;
        let mut playout_starved = false;
        let mut chronic_low_stash_since: Option<Instant> = None;
        let mut playout_hold = false;
        let mut last_diagnosis = DiagnosisClass::Healthy;
        let mut diagnosis_since: Option<Instant> = None;
        let mut capture_restart_issued = false;
        let mut last_diagnosis_log = Instant::now() - Duration::from_secs(60);
        let mut last_machine_extra_bump: Option<Instant> = None;
        const MACHINE_EXTRA_BUMP_COOLDOWN: Duration = Duration::from_secs(60);
        let mut high_capture_jitter_warned = false;
        let reconnect_session = cfg.after_reconnect;
        let mut media_remote_announced = false;
        let mut playout_warmup_until: Option<Instant> = None;
        let mut playout_warmup_started: Option<Instant> = None;
        let mut playout_warmup_boost_until: Option<Instant> = None;
        let mut playout_rtp_armed = false;
        let mut playout_send_active = false;
        let mut last_playout_gate_log = Instant::now() - Duration::from_secs(60);
        const WARMUP_HOLD: Duration = Duration::from_secs(1);
        const PLAYOUT_WARMUP_VIRTUAL: Duration = Duration::from_millis(400);

        while !stop.load(Ordering::SeqCst) {
            if let Err(e) = service_event_channel(
                &mut event_channel,
                &mut event_inbox,
                &mut channel,
                &metrics,
                &mut on_log,
            ) {
                metrics.lock().set_network_stress(true);
                record_stress_logged(&mut stability, "disconnect", &mut on_log);
                return Err(e);
            } else {
                metrics.lock().set_network_stress(false);
            }
            let now = clock.elapsed();
            // Poll RTSP once per tick; playout runs before blocking session_request (feedback).
            let rtsp_action = state.poll(now);
            drain_health_lines(capture_health_rx, &mut on_log);

                    let metrics_snap = metrics.lock();
                    let mut margin = metrics_snap
                        .jitter_margin_frames_from_capture_opts(cfg.use_virtual_output);
                    if cfg.use_virtual_output {
                        margin = margin.max(1);
                    }
                    if margin != last_applied_jitter_margin
                        && (margin > 0 || metrics_snap.capture_interval_p95_ms().is_some())
                    {
                        stability.set_jitter_margin_frames(margin);
                        last_applied_jitter_margin = margin;
                    }
                    let active_prebuffer = match send_phase {
                        SendPhase::Warmup => warmup_prebuffer_frames,
                        SendPhase::Steady => {
                            stability
                                .prebuffer_frames()
                                .max(steady_prebuffer_frames as i32) as usize
                        }
                    };
                    let target_stash_frames = active_prebuffer.max(2);
                    let margin_frames = stability.stash_margin_frames(&metrics_snap);
                    drop(metrics_snap);
                    let max_stash_frames =
                        (target_stash_frames + margin_frames).clamp(6, 24);
                    let in_playout_warmup = playout_warmup_until
                        .is_some_and(|until| Instant::now() < until);
                    let stash_cap_frames = if in_playout_warmup {
                        (target_stash_frames + 4).clamp(6, max_stash_frames)
                    } else {
                        max_stash_frames
                    };
                    let max_stash_samples = stash_cap_frames * PCM_FRAME_SAMPLES;

                    // Emergency only: dropping live frames causes the tiny skips.
                    if audio_started
                        && !in_playout_warmup
                        && pcm_rx.len() > 96
                        && !playout_hold
                    {
                        let dropped = bound_capture_queue(pcm_rx, 16);
                        if dropped > 0 && last_drop_log.elapsed() > Duration::from_secs(2) {
                            on_log(&HealthEpisode::PcmDrop.format_line(&format!(
                                "dropped {dropped} stale capture frame(s) to bound latency"
                            )));
                            last_drop_log = Instant::now();
                        }
                    }
                    if let Ok(depth) = u32::try_from(pcm_rx.len()) {
                        metrics.lock().note_pcm_queue_depth(depth);
                    }

                    let stash_frames_before = stash.len() / PCM_FRAME_SAMPLES;
                    let hungry = stash.len() < target_stash_frames * PCM_FRAME_SAMPLES;
                    let queue_depth = pcm_rx.len();
                    let post_warmup_boost = playout_warmup_boost_until
                        .is_some_and(|t| Instant::now() < t);
                    let pull_limit = if post_warmup_boost || queue_depth >= 8
                        || (audio_started && hungry)
                    {
                        96
                    } else if !audio_started && queue_depth > 0 {
                        48
                    } else if hungry {
                        32
                    } else {
                        24
                    };
                    let mut pulled = 0usize;
                    while stash.len() < max_stash_samples && pulled < pull_limit {
                        let recv = if stash_frames_before < 3 && pulled == 0 {
                            pcm_rx
                                .recv_timeout(Duration::from_millis(2))
                                .map_err(|_| ())
                        } else {
                            pcm_rx.try_recv().map_err(|_| ())
                        };
                        match recv {
                            Ok(frame) => {
                                stash.extend_from_slice(&frame);
                                pulled += 1;
                            }
                            Err(_) => break,
                        }
                    }
                    if pulled > 0 {
                        metrics.lock().record_sender_pull(pulled as u32);
                    }
                    // Keep a live queue depth near the playout target (do not drain to a handful of frames).
                    if ready_streaming && !audio_started
                        && pcm_rx.len() > target_stash_frames + 12
                    {
                        bound_capture_queue(pcm_rx, target_stash_frames + 4);
                    }
                    let start_prebuffer_frames = match send_phase {
                        SendPhase::Warmup => warmup_prebuffer_frames,
                        SendPhase::Steady => stability
                            .prebuffer_frames()
                            .max(steady_prebuffer_frames as i32)
                            .max(1) as usize,
                    };
                    let min_start_frames = start_prebuffer_frames.max(target_stash_frames);
                    let pre_bytes = min_start_frames * PCM_FRAME_SAMPLES;
                    let startup_hold = if cfg.after_reconnect {
                        Duration::ZERO
                    } else if cfg.use_virtual_output {
                        STARTUP_BUFFER_HOLD_VIRTUAL
                    } else {
                        STARTUP_BUFFER_HOLD
                    };
                    if ready_streaming && !audio_started {
                        if stash.len() >= pre_bytes {
                            let hold_met = if startup_hold.is_zero() {
                                true
                            } else {
                                prebuffer_hold_since
                                    .get_or_insert_with(Instant::now)
                                    .elapsed()
                                    >= startup_hold
                            };
                            let stash_at_hold = stash.len() / PCM_FRAME_SAMPLES;
                            let queue_at_hold = pcm_rx.len();
                            let pipeline_frames = stash_at_hold + queue_at_hold;
                            let min_pipeline = min_start_frames
                                + if cfg.use_virtual_output { 8 } else { 4 };
                            let capture_feed_ready = if cfg.use_virtual_output {
                                queue_at_hold >= min_start_frames.saturating_sub(2).max(4)
                            } else {
                                true
                            };
                            if hold_met
                                && pipeline_frames >= min_pipeline
                                && capture_feed_ready
                            {
                                if !startup_queue_bounded {
                                    startup_queue_bounded = true;
                                    let mut absorbed = 0usize;
                                    let queue_reserve =
                                        target_stash_frames.saturating_add(4).max(4);
                                    while stash.len() < max_stash_samples
                                        && pcm_rx.len() > queue_reserve
                                    {
                                        match pcm_rx.try_recv() {
                                            Ok(frame) => {
                                                stash.extend_from_slice(&frame);
                                                absorbed += 1;
                                            }
                                            Err(_) => break,
                                        }
                                    }
                                    if pcm_rx.len() > target_stash_frames + 20 {
                                        let dropped =
                                            bound_capture_queue(pcm_rx, target_stash_frames + 4);
                                        if dropped > 0 {
                                            on_log(&format!(
                                                "Startup PCM: absorbed {absorbed} queued frame(s); dropped {dropped} excess capture frame(s)."
                                            ));
                                        }
                                    } else if absorbed > 0 {
                                        on_log(&format!(
                                            "Startup PCM: absorbed {absorbed} queued frame(s) into stash."
                                        ));
                                    }
                                }
                                audio_started = true;
                                prebuffer_hold_since = None;
                                if cfg.use_virtual_output && !cfg.after_reconnect {
                                    playout_warmup_started = Some(Instant::now());
                                    playout_warmup_until =
                                        Some(Instant::now() + PLAYOUT_WARMUP_VIRTUAL);
                                    playout_hold = true;
                                }
                                if !prebuffer_logged {
                                    prebuffer_logged = true;
                                    let tag = if send_phase == SendPhase::Warmup {
                                        "warmup"
                                    } else {
                                        "steady"
                                    };
                                    on_log(&format!(
                                        "Audio pre-buffer ready ({} frames, {tag}).",
                                        stash.len() / PCM_FRAME_SAMPLES
                                    ));
                                }
                            }
                        } else {
                            prebuffer_hold_since = None;
                        }
                    }
                    let mut stash_frames = stash.len() / PCM_FRAME_SAMPLES;
                    metrics.lock().record_stash_frames(stash_frames as u32);
                    if audio_started {
                        let snap = {
                            let m = metrics.lock();
                            PipelineSnapshot::from_metrics(
                                &m,
                                stash_frames as u32,
                                target_stash_frames as u32,
                            )
                        };
                        let class = classify(&snap);
                        metrics.lock().set_last_diagnosis(class.as_str());
                        metrics.lock().set_playout_hold(playout_hold);
                        if class != last_diagnosis {
                            last_diagnosis = class;
                            diagnosis_since = Some(Instant::now());
                            capture_restart_issued = false;
                        }
                        if class != DiagnosisClass::Healthy
                            && last_diagnosis_log.elapsed() > Duration::from_secs(2)
                        {
                            on_log(&HealthEpisode::Diagnosis.format_line(&diagnosis_detail(
                                class, &snap,
                            )));
                            last_diagnosis_log = Instant::now();
                        }
                        if class.needs_playout_hold() {
                            let famine_floor =
                                target_stash_frames.saturating_sub(3).max(4);
                            if stash_frames < famine_floor {
                                playout_hold = true;
                            }
                        }
                        if matches!(
                            class,
                            DiagnosisClass::CaptureStall | DiagnosisClass::CaptureTrickle
                        ) {
                            let stalled_for = diagnosis_since
                                .map(|t| t.elapsed())
                                .unwrap_or(Duration::ZERO);
                            if stalled_for >= Duration::from_secs(1) && !capture_restart_issued {
                                if let Some(flag) = cfg.capture_restart.as_ref() {
                                    flag.store(true, Ordering::SeqCst);
                                    capture_restart_issued = true;
                                    on_log(&HealthEpisode::Diagnosis.format_line(
                                        "class=capture_stall action=restart_capture",
                                    ));
                                }
                            }
                            if stalled_for >= Duration::from_secs(5) {
                                on_log(&HealthEpisode::Disconnect.format_line(
                                    "capture stall persisted after restart",
                                ));
                                anyhow::bail!("capture stall persisted");
                            }
                        }
                        if class == DiagnosisClass::CaptureOverflow {
                            // Drain harder next ticks; overflow is not a prebuffer problem.
                        }
                        if class == DiagnosisClass::ClockDrift
                            && diagnosis_since
                                .is_some_and(|t| t.elapsed() >= Duration::from_secs(2))
                            && stash_frames
                                >= target_stash_frames.saturating_sub(3).max(4)
                        {
                            if let Some((sender, _)) = streaming.as_mut() {
                                sender.resync();
                            }
                            diagnosis_since = Some(Instant::now());
                        }
                        if class == DiagnosisClass::Healthy && playout_hold
                            && stash_frames >= target_stash_frames
                        {
                            playout_hold = false;
                        }
                    }
                    if audio_started && !media_remote_announced {
                        media_remote_announced = true;
                        match announce_media_remote_playing(&mut channel) {
                            Ok(()) => {
                                if reconnect_session {
                                    on_log(&HealthEpisode::Recovered.format_line(
                                        "airplay_reconnect",
                                    ));
                                }
                            }
                            Err(e) => on_log(&format!(
                                "Warning: could not set TV playback state to playing ({e:#})"
                            )),
                        }
                    }
                    if !calibration_logged && audio_started {
                        calibration_logged = true;
                        let m = metrics.lock();
                        on_log(&HealthEpisode::Calibration.format_line(
                            &m.calibration_detail(
                                stability.machine_extra_prebuffer(),
                                stability.jitter_margin_frames(),
                            ),
                        ));
                        if !high_capture_jitter_warned && cfg.use_virtual_output {
                            if let Some(p95) = m.capture_interval_p95_ms() {
                                if p95 > 11.0 {
                                    high_capture_jitter_warned = true;
                                    on_log(&format!(
                                        "WARNING: Capture interval high ({p95:.1} ms); try Settings → direct loopback or Smooth preset if audio glitches."
                                    ));
                                }
                            }
                        }
                    }
                    if audio_started {
                        if stash_frames + 3 < target_stash_frames {
                            let since = chronic_low_stash_since
                                .get_or_insert_with(Instant::now);
                            let chronic_secs = if cfg.use_virtual_output { 15 } else { 30 };
                            let capture_ok = metrics.lock().capture_emit_healthy();
                            if capture_ok
                                && since.elapsed() >= Duration::from_secs(chronic_secs)
                                && try_bump_machine_extra(
                                    &mut stability,
                                    cfg.profile,
                                    &mut last_machine_extra_bump,
                                    MACHINE_EXTRA_BUMP_COOLDOWN,
                                    "chronic_low_stash",
                                    cfg.live_machine_extra.as_ref(),
                                    &mut on_log,
                                )
                            {
                                chronic_low_stash_since = None;
                            }
                        } else {
                            chronic_low_stash_since = None;
                        }
                    }
                    let playout_floor_frames =
                        (target_stash_frames.saturating_sub(3)).max(4);
                    let playout_resume_gate_frames =
                        target_stash_frames.saturating_sub(2).max(4);
                    if playout_hold
                        && stash_frames >= playout_floor_frames.max(2)
                        && !last_diagnosis.needs_playout_hold()
                    {
                        playout_hold = false;
                        metrics.lock().set_playout_hold(false);
                        playout_underrun = false;
                        playout_starved = false;
                        on_log(&HealthEpisode::Recovered.format_line(
                            "capture_famine_hold_released",
                        ));
                    }
                    if playout_starved
                        && stash_frames >= target_stash_frames
                        && playout_underrun
                    {
                        if let Some((sender, _)) = streaming.as_mut() {
                            sender.resync();
                        }
                        playout_underrun = false;
                        playout_starved = false;
                        on_log(
                            &HealthEpisode::Recovered.format_line("stash_refilled_after_underrun"),
                        );
                    } else if playout_underrun && stash_frames >= target_stash_frames {
                        playout_underrun = false;
                    }
                    // Keep live stash intact so playout stays continuous.
                    if send_phase == SendPhase::Warmup {
                        if stash_frames >= steady_prebuffer_frames {
                            let since = *warmup_full_since.get_or_insert_with(Instant::now);
                            if since.elapsed() >= WARMUP_HOLD {
                                send_phase = SendPhase::Steady;
                                warmup_full_since = None;
                                stability.set_adapt_enabled(cfg.profile.stability_adapt);
                                if let Some((sender, _)) = streaming.as_mut() {
                                    sender.resync();
                                }
                                on_log("Stream warmup complete — full buffering active.");
                                on_log(
                                    &HealthEpisode::Recovered
                                        .format_line("stream_warmup_complete"),
                                );
                            }
                        } else {
                            warmup_full_since = None;
                        }
                    }
                    let pressure_threshold = stability.prebuffer_frames() + 4;
                    if send_phase == SendPhase::Steady
                        && audio_started
                        && stash_frames > pressure_threshold as usize
                        && last_backpressure_log.elapsed() > Duration::from_secs(2)
                    {
                        on_log(&HealthEpisode::PcmBackpressure.format_line(&format!(
                            "stash holds {stash_frames} frames (over threshold)"
                        )));
                        record_stress_logged(&mut stability, "pcm_backpressure", &mut on_log);
                        last_backpressure_log = Instant::now();
                    }
                    if audio_started
                        && !playout_hold
                        && pulled == 0
                        && stash_frames < 2
                        && last_starvation_log.elapsed() > Duration::from_secs(2)
                    {
                        on_log(&HealthEpisode::CaptureStarvation.format_line(&format!(
                            "capture idle stash={stash_frames} target={target_stash_frames}"
                        )));
                        metrics.lock().record_capture_idle();
                        record_stress_logged(&mut stability, "capture_starvation", &mut on_log);
                        last_starvation_log = Instant::now();
                    }

                    if let Some(until) = playout_warmup_until {
                        let stash_ready =
                            stash_frames >= target_stash_frames.saturating_add(2);
                        let queue_ready = pcm_rx.len() <= 8;
                        let force_end = playout_warmup_started
                            .is_some_and(|s| s.elapsed() > Duration::from_secs(3));
                        if Instant::now() >= until
                            && stash_ready
                            && (queue_ready || force_end)
                        {
                            playout_warmup_until = None;
                            playout_warmup_started = None;
                            playout_warmup_boost_until =
                                Some(Instant::now() + Duration::from_secs(2));
                            playout_hold = false;
                            on_log(&HealthEpisode::Recovered.format_line(
                                "virtual_playout_warmup_complete",
                            ));
                        }
                    }

                    if let Some((sender, _started)) = streaming.as_mut() {
                    if audio_started {
                        let mut pre_send = 0u32;
                        while stash.len() < max_stash_samples {
                            match pcm_rx.try_recv() {
                                Ok(frame) => {
                                    stash.extend_from_slice(&frame);
                                    pre_send += 1;
                                }
                                Err(_) => break,
                            }
                        }
                        if pre_send > 0 {
                            metrics.lock().record_sender_pull(pre_send);
                        }
                        stash_frames = stash.len() / PCM_FRAME_SAMPLES;
                    }
                    if let Ok((read, from)) = control.recv_from(&mut buffer) {
                        sender.receive_control(&buffer[..read], from);
                    }
                    let need = format.frames_per_packet as usize * format.channels as usize;
                    let ntp = NtpTimestamp::now();
                    let backlog_frames = stash_frames.saturating_sub(target_stash_frames);
                    if audio_started
                        && backlog_frames > 8
                        && last_backlog_log.elapsed() > Duration::from_secs(2)
                    {
                        on_log(&HealthEpisode::StashBacklog.format_line(&format!(
                            "backlog={backlog_frames} frames (may sound late/skippy)"
                        )));
                        last_backlog_log = Instant::now();
                    }
                    // One PCM packet per scheduler wakeup — double-sends drain stash and click.
                    let max_packets_per_tick = 1u32;
                    let mut sent_audio = 0u32;
                    loop {
                        let now = clock.elapsed();
                        match sender.next_action(now, ntp) {
                            RealtimeAction::Send(out) => {
                                let _ = control.send_to(out.data, out.to);
                                break;
                            }
                            RealtimeAction::Audio => {
                                if !audio_started {
                                    break;
                                }
                                let stash_frames_now = stash.len() / PCM_FRAME_SAMPLES;
                                if playout_warmup_until
                                    .is_some_and(|until| Instant::now() < until)
                                {
                                    break;
                                }
                                if playout_hold && stash.len() < need {
                                    break;
                                }
                                if stash_frames_now >= target_stash_frames {
                                    playout_send_active = true;
                                } else if stash_frames_now < playout_resume_gate_frames {
                                    playout_send_active = false;
                                }
                                let send_allowed = stash_frames_now
                                    >= target_stash_frames
                                    || (playout_send_active
                                        && stash_frames_now
                                            >= playout_resume_gate_frames);
                                if !send_allowed {
                                    let due = sender.next_packet_due();
                                    let skipped =
                                        sender.skip_to_backlog(due, now);
                                    if skipped > 0
                                        && last_playout_gate_log.elapsed()
                                            > Duration::from_secs(2)
                                    {
                                        on_log(&HealthEpisode::Diagnosis.format_line(&format!(
                                            "class=playout_gated stash={stash_frames_now} target={target_stash_frames} resume={playout_resume_gate_frames} skipped_pkts={skipped}"
                                        )));
                                        last_playout_gate_log = Instant::now();
                                    } else if skipped == 0 {
                                        let wait = due
                                            .saturating_sub(now)
                                            .min(Duration::from_millis(5));
                                        std::thread::sleep(if wait > Duration::ZERO {
                                            wait
                                        } else {
                                            Duration::from_millis(1)
                                        });
                                    }
                                    break;
                                }
                                if stash.len() < need {
                                    let due = sender.next_packet_due();
                                    let skipped =
                                        sender.skip_to_backlog(due, now);
                                    if skipped > 0 {
                                        playout_starved = true;
                                    }
                                    break;
                                }
                                if stash_frames_now < 4
                                    && last_low_stash_log.elapsed() > Duration::from_secs(2)
                                {
                                    on_log(&HealthEpisode::PcmUnderrun.format_line(&format!(
                                        "low stash={stash_frames_now} frames (below floor={playout_floor_frames}, sending audio)"
                                    )));
                                    metrics.lock().record_underrun_low();
                                    last_low_stash_log = Instant::now();
                                    pulse_low_stash += 1;
                                    if last_low_stash_stress.elapsed()
                                        >= Duration::from_secs(10)
                                    {
                                        record_stress_logged(
                                            &mut stability,
                                            "playout_low_stash",
                                            &mut on_log,
                                        );
                                        last_low_stash_stress = Instant::now();
                                    }
                                }
                                if !playout_rtp_armed {
                                    sender.resync();
                                    playout_rtp_armed = true;
                                    last_pulse_log =
                                        Instant::now() - Duration::from_secs(25);
                                    on_log(&HealthEpisode::Recovered.format_line(
                                        "playout_rtp_started",
                                    ));
                                }
                                let chunk: Vec<i32> = stash
                                    .drain(..need)
                                    .map(i32::from)
                                    .collect();
                                match data.send(sender.packet(&chunk)?) {
                                    Ok(_) => {
                                        playout_underrun = false;
                                        sent_audio += 1;
                                        if sent_audio >= max_packets_per_tick {
                                            break;
                                        }
                                    }
                                    Err(_) => {
                                        on_log(&HealthEpisode::RtpBackpressure.format_line(
                                            "RTP queue full",
                                        ));
                                        if send_phase == SendPhase::Steady {
                                            record_stress_logged(
                                                &mut stability,
                                                "rtp_backpressure",
                                                &mut on_log,
                                            );
                                        }
                                        break;
                                    }
                                }
                            }
                            RealtimeAction::Wait(until) => {
                                if sent_audio > 0 {
                                    break;
                                }
                                std::thread::sleep(
                                    until.saturating_sub(now).min(Duration::from_millis(2)),
                                );
                                break;
                            }
                        }
                    }
                    } else if ready_streaming {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    if send_phase == SendPhase::Steady {
                        if let Some(line) =
                            stability.evaluate_tier_down(&metrics.lock(), stash_frames as u32)
                        {
                            on_log(&line);
                        }
                    }
                    if audio_started
                        && last_pulse_log.elapsed() >= Duration::from_secs(30)
                    {
                        last_pulse_log = Instant::now();
                        let (pulse_extra, mut margin) = {
                            let m = metrics.lock();
                            (
                                m.pulse_extra(),
                                m.jitter_margin_frames_from_capture_opts(cfg.use_virtual_output),
                            )
                        };
                        if cfg.use_virtual_output {
                            margin = margin.max(1);
                        }
                        if margin != last_applied_jitter_margin {
                            stability.set_jitter_margin_frames(margin);
                            last_applied_jitter_margin = margin;
                        }
                        let pulse_low_gate = if cfg.use_virtual_output { 2 } else { 3 };
                        let capture_ok = metrics.lock().capture_emit_healthy();
                        if capture_ok && pulse_low_stash >= pulse_low_gate {
                            try_bump_machine_extra(
                                &mut stability,
                                cfg.profile,
                                &mut last_machine_extra_bump,
                                MACHINE_EXTRA_BUMP_COOLDOWN,
                                "pulse_low_stash",
                                cfg.live_machine_extra.as_ref(),
                                &mut on_log,
                            );
                        }
                        let effective_prebuffer = stability.prebuffer_frames();
                        on_log(&format!(
                            "[health] episode=stream_pulse detail=stash_frames={stash_frames} target={target_stash_frames} max_stash={max_stash_frames} tier={} effective_prebuffer={effective_prebuffer} machine_extra={} jitter_margin={} underruns={pulse_underruns} low_stash={pulse_low_stash} {pulse_extra}",
                            stability.tier(),
                            stability.machine_extra_prebuffer(),
                            stability.jitter_margin_frames(),
                        ));
                        pulse_underruns = 0;
                        pulse_low_stash = 0;
                    }
                    if audio_started {
                        if let Some((sender, _)) = streaming.as_ref() {
                            let now_wall = Instant::now();
                            if let Some(sample) =
                                network_tracker.maybe_sample(sender.stats(), now_wall)
                            {
                                on_log(&NetworkStatsTracker::format_health_line(&sample));
                                let _ = network_tracker.should_notify_tray(&sample, now_wall);
                            }
                        }
                    }
            match rtsp_action {
                Action::Send { step, request } => {
                    let response = match channel.session_request(request) {
                        Ok(r) => r,
                        Err(e) => {
                            on_log(&HealthEpisode::Disconnect.format_line(&format!("{e:#}")));
                            record_stress_logged(&mut stability, "disconnect", &mut on_log);
                            return Err(e.into());
                        }
                    };
                    if let (Step::SetParameter(push), false) = (step, response.is_success()) {
                        on_log(&format!("receiver refused push {push:?} ({})", response.status));
                    }
                    state.on_response(&response)?;
                    if let Err(e) = service_event_channel(
                        &mut event_channel,
                        &mut event_inbox,
                        &mut channel,
                        &metrics,
                        &mut on_log,
                    ) {
                        metrics.lock().set_network_stress(true);
                        record_stress_logged(&mut stability, "disconnect", &mut on_log);
                        return Err(e);
                    }
                }
                Action::ConnectData { data_port, .. } => {
                    data.connect((cfg.host, data_port))?;
                    control.set_nonblocking(true)?;
                    state.data_connected();
                }
                Action::StartStreaming {
                    first_timestamp: _,
                    ..
                } => {
                    let sender = RealtimeSender::from_state(
                        &state,
                        data.peer_addr()?.ip(),
                        now,
                    )?
                    .with_latency_frames(0);
                    network_tracker.reset();
                    streaming = Some((sender, now));
                    ready_streaming = true;
                }
                Action::Finished => {
                    if stop.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    on_log(&HealthEpisode::Disconnect.format_line("session finished"));
                    record_stress_logged(&mut stability, "disconnect", &mut on_log);
                    anyhow::bail!("AirPlay session ended");
                }
                Action::Failed { reason, .. } => {
                    on_log(&HealthEpisode::Disconnect.format_line(&reason));
                    record_stress_logged(&mut stability, "disconnect", &mut on_log);
                    anyhow::bail!("AirPlay failed: {reason}");
                }
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        state.stop();
        Ok(())
    }
}

/// In-session raise of machine extra prebuffer (cooldown + preset cap).
fn try_bump_machine_extra(
    stability: &mut StabilityController,
    profile: &EffectiveStreamProfile,
    last_bump: &mut Option<Instant>,
    cooldown: Duration,
    reason: &str,
    live_extra: Option<&Arc<AtomicI32>>,
    on_log: &mut impl FnMut(&str),
) -> bool {
    let before = stability.machine_extra_prebuffer();
    let max_extra = crate::calibration::StabilityCalibration::max_extra_prebuffer_for_preset(
        &profile.quality_preset,
    );
    if before >= max_extra {
        return false;
    }
    if last_bump
        .is_some_and(|t| t.elapsed() < cooldown)
    {
        return false;
    }
    stability.bump_machine_extra_prebuffer(profile, 1);
    if stability.machine_extra_prebuffer() == before {
        return false;
    }
    *last_bump = Some(Instant::now());
    let extra = stability.machine_extra_prebuffer();
    if let Some(arc) = live_extra {
        arc.store(extra, Ordering::Relaxed);
    }
    on_log(&HealthEpisode::Calibration.format_line(&format!(
        "in_session_extra_prebuffer={extra} reason={reason}",
    )));
    true
}

fn drain_health_lines(rx: &Receiver<String>, on_log: &mut impl FnMut(&str)) {
    while let Ok(line) = rx.try_recv() {
        on_log(&line);
    }
}

/// Answers `POST /command` on the event channel (required after RECORD or the TV drops RTSP).
fn playback_state_needs_resume(state: PlaybackState) -> bool {
    matches!(
        state,
        PlaybackState::Paused | PlaybackState::Stopped | PlaybackState::Interrupted
    )
}

fn announce_media_remote_playing(channel: &mut ControlChannel) -> anyhow::Result<()> {
    for cmd in [
        MrCommand::empty_text_info(),
        MrCommand::PlaybackState(PlaybackState::Playing),
    ] {
        let response = channel.session_request(cmd.request()?)?;
        if !response.is_success() {
            anyhow::bail!("receiver status {}", response.status);
        }
    }
    Ok(())
}

fn service_event_channel(
    events: &mut Option<EventChannel>,
    inbox: &mut EventInbox,
    control: &mut ControlChannel,
    metrics: &Arc<Mutex<StreamMetrics>>,
    on_log: &mut impl FnMut(&str),
) -> anyhow::Result<()> {
    let Some(channel) = events.as_mut() else {
        return Ok(());
    };
    for _ in 0..8 {
        match channel.poll() {
            Ok(bytes) if bytes.is_empty() => break,
            Ok(bytes) => {
                let pushed = inbox.push(&bytes);
                for received in pushed.received() {
                    if let EventMessage::PlaybackState(state) = received.message() {
                        if playback_state_needs_resume(*state) {
                            metrics.lock().set_tv_paused(true);
                            on_log(&HealthEpisode::TvPause.format_line(&format!(
                                "mrPlaybackState={}",
                                state.code()
                            )));
                            match announce_media_remote_playing(control) {
                                Ok(()) => {
                                    metrics.lock().set_tv_paused(false);
                                    on_log(&HealthEpisode::Recovered.format_line(
                                        "tv_pause_auto_resume",
                                    ));
                                }
                                Err(e) => on_log(&format!(
                                    "Warning: TV paused but resume failed ({e:#})"
                                )),
                            }
                        }
                    }
                }
                if !pushed.received().is_empty() {
                    let reply = pushed.reply_bytes();
                    let mut last_err = None;
                    for attempt in 0..3u8 {
                        match channel.respond(&reply) {
                            Ok(()) => {
                                last_err = None;
                                break;
                            }
                            Err(e) => {
                                last_err = Some(e);
                                if attempt < 2 {
                                    std::thread::sleep(Duration::from_millis(5));
                                }
                            }
                        }
                    }
                    if let Some(e) = last_err {
                        on_log(&HealthEpisode::RtspRetry.format_line(&format!(
                            "event respond failed attempt=3 ({e:#})"
                        )));
                        on_log(&HealthEpisode::Disconnect.format_line(&format!(
                            "event respond failed ({e:#})"
                        )));
                        anyhow::bail!("event channel respond failed: {e:#}");
                    }
                }
                if let Some(err) = pushed.desynced() {
                    on_log(&HealthEpisode::Disconnect.format_line(&format!(
                        "event desync ({err:?})"
                    )));
                    anyhow::bail!("event channel desynced");
                }
            }
            Err(e) => {
                on_log(&HealthEpisode::Disconnect.format_line(&format!("event poll ({e:#})")));
                anyhow::bail!("event channel poll failed: {e:#}");
            }
        }
    }
    Ok(())
}

pub fn load_credentials(host: &str, port: u16) -> Option<HapCredentials> {
    let path = crate::paths::AppPaths::pairing_file(host, port);
    let text = std::fs::read_to_string(path).ok()?;
    #[derive(serde::Deserialize)]
    struct Stored {
        credentials: String,
    }
    let stored: Stored = serde_json::from_str(&text).ok()?;
    parse_stored_credentials(&stored.credentials).ok()
}

/// Supports cidermill `to_storage_string()` and legacy Node sender (`label:4×hex`).
pub fn parse_stored_credentials(raw: &str) -> anyhow::Result<HapCredentials> {
    let trimmed = raw.trim();
    if let Ok(c) = HapCredentials::parse(trimmed) {
        return Ok(c);
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() == 5 {
        let hap = parts[1..].join(":");
        return HapCredentials::parse(&hap).map_err(Into::into);
    }
    anyhow::bail!("unrecognized pairing credentials format")
}

pub fn save_credentials(host: &str, port: u16, cred: &HapCredentials) -> anyhow::Result<()> {
    let dir = crate::paths::AppPaths::pairings_dir();
    std::fs::create_dir_all(&dir)?;
    let body = serde_json::json!({
        "credentials": cred.to_storage_string(),
    });
    std::fs::write(crate::paths::AppPaths::pairing_file(host, port), body.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_stored_credentials;

    fn sample_storage_four_part() -> String {
        let hex64 = "ab".repeat(32);
        format!("{hex64}:{hex64}:{hex64}:{hex64}")
    }

    #[test]
    fn cidermill_four_part_storage_string_parses() {
        let raw = sample_storage_four_part();
        let cred = parse_stored_credentials(&raw).expect("four-part storage");
        assert_eq!(cred.to_storage_string(), raw);
    }

    #[test]
    fn trims_surrounding_whitespace() {
        let inner = sample_storage_four_part();
        let raw = format!("  \n{inner}  ");
        assert!(parse_stored_credentials(&raw).is_ok());
    }

    #[test]
    fn legacy_five_part_credentials_strips_label() {
        let hex64 = "ab".repeat(32);
        let raw = format!("node-label:{hex64}:{hex64}:{hex64}:{hex64}");
        let cred = parse_stored_credentials(&raw).expect("legacy five-part");
        let expected = parse_stored_credentials(&sample_storage_four_part()).unwrap();
        assert_eq!(cred, expected);
    }

    #[test]
    fn garbage_and_malformed_are_rejected() {
        let short_hex = "zz".repeat(16);
        for raw in [
            "",
            "not-credentials",
            "a:b:c",
            "one:two:three:four:five:six",
            short_hex.as_str(),
        ] {
            assert!(
                parse_stored_credentials(raw).is_err(),
                "expected error for {raw:?}"
            );
        }
    }

    #[test]
    fn wrong_hex_lengths_fail() {
        let short = "aa:bb:cc:dd";
        assert!(parse_stored_credentials(short).is_err());
    }

    #[test]
    fn trim_surrounding_whitespace() {
        let hex64 = "cd".repeat(32);
        let raw = format!("  {hex64}:{hex64}:{hex64}:{hex64}  ");
        assert!(parse_stored_credentials(&raw).is_ok());
    }

    #[test]
    fn garbage_credentials_err() {
        assert!(parse_stored_credentials("not-valid").is_err());
        assert!(parse_stored_credentials("").is_err());
    }

    #[test]
    fn four_part_hap_only() {
        let hex64 = "ee".repeat(32);
        let raw = format!("{hex64}:{hex64}:{hex64}:{hex64}");
        assert!(parse_stored_credentials(&raw).is_ok());
    }
}