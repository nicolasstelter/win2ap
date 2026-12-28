use crate::audio::PCM_FRAME_SAMPLES;
use crate::health::{record_stress_logged, HealthEpisode};
use crate::profile::EffectiveStreamProfile;
use crate::stability::StabilityController;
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
use cidermill_airplay::{Auth, ControlChannel, NtpTimestamp, OsRng};
use crossbeam_channel::Receiver;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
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
    pub metrics: Arc<Mutex<StreamMetrics>>,
    pub use_virtual_output: bool,
}

fn drain_pcm_queue(pcm_rx: &Receiver<[i16; PCM_FRAME_SAMPLES]>) -> usize {
    let mut n = 0usize;
    while pcm_rx.try_recv().is_ok() {
        n += 1;
    }
    n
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
            .timeout(Duration::from_secs(60))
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
        let mut stability =
            StabilityController::new(cfg.profile, cfg.machine_extra_prebuffer);
        let metrics = Arc::clone(&cfg.metrics);
        let mut jitter_margin_applied = false;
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
        let mut last_underrun_log = Instant::now() - Duration::from_secs(60);
        let mut last_starvation_log = Instant::now() - Duration::from_secs(60);
        let mut last_drop_log = Instant::now() - Duration::from_secs(60);
        let mut last_backlog_log = Instant::now() - Duration::from_secs(60);
        let mut last_low_stash_log = Instant::now() - Duration::from_secs(60);
        let mut last_pulse_log = Instant::now();
        let mut pulse_underruns: u32 = 0;
        let mut pulse_low_stash: u32 = 0;
        let mut prebuffer_logged = false;
        let mut warmup_full_since: Option<Instant> = None;
        let mut playout_underrun = false;
        let mut chronic_low_stash_since: Option<Instant> = None;
        let mut in_session_extra_bumped = false;
        let mut high_capture_jitter_warned = false;
        const WARMUP_HOLD: Duration = Duration::from_secs(1);

        while !stop.load(Ordering::SeqCst) {
            if let Err(e) = service_event_channel(&mut event_channel, &mut event_inbox, &mut on_log)
            {
                record_stress_logged(&mut stability, "disconnect", &mut on_log);
                return Err(e);
            }
            let now = clock.elapsed();
            match state.poll(now) {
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
                    if let Err(e) =
                        service_event_channel(&mut event_channel, &mut event_inbox, &mut on_log)
                    {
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
                    // NTP realtime: receiver adds its own playout delay; extra frames skew sync.
                    .with_latency_frames(0);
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
                _ => {
                    drain_health_lines(capture_health_rx, &mut on_log);

                    let metrics_snap = metrics.lock();
                    if !jitter_margin_applied {
                        let margin = metrics_snap.jitter_margin_frames_from_capture();
                        if margin > 0
                            || metrics_snap.capture_interval_p95_ms().is_some()
                        {
                            stability.set_jitter_margin_frames(margin);
                            jitter_margin_applied = true;
                        }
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
                        (target_stash_frames + margin_frames).clamp(6, 20);
                    let max_stash_samples = max_stash_frames * PCM_FRAME_SAMPLES;

                    if let Ok(depth) = u32::try_from(pcm_rx.len()) {
                        metrics.lock().note_pcm_queue_depth(depth);
                    }

                    let stash_frames_before = stash.len() / PCM_FRAME_SAMPLES;
                    let hungry = stash.len() < target_stash_frames * PCM_FRAME_SAMPLES;
                    let pull_limit = if hungry { 48 } else { 16 };
                    let mut pulled = 0usize;
                    while stash.len() < max_stash_samples && pulled < pull_limit {
                        let recv = if hungry && pulled == 0 && stash_frames_before < 3 {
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
                    let start_prebuffer_frames = match send_phase {
                        SendPhase::Warmup => warmup_prebuffer_frames,
                        SendPhase::Steady => stability.prebuffer_frames().max(1) as usize,
                    };
                    let pre_bytes = start_prebuffer_frames * PCM_FRAME_SAMPLES;
                    if ready_streaming && !audio_started && stash.len() >= pre_bytes {
                        audio_started = true;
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
                    let stash_frames = stash.len() / PCM_FRAME_SAMPLES;
                    metrics.lock().record_stash_frames(stash_frames as u32);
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
                            if !in_session_extra_bumped
                                && since.elapsed() >= Duration::from_secs(30)
                            {
                                stability.bump_machine_extra_prebuffer(cfg.profile, 1);
                                in_session_extra_bumped = true;
                                chronic_low_stash_since = None;
                                on_log(&HealthEpisode::Calibration.format_line(&format!(
                                    "in_session_extra_prebuffer={} reason=chronic_low_stash",
                                    stability.machine_extra_prebuffer()
                                )));
                            }
                        } else {
                            chronic_low_stash_since = None;
                        }
                    }
                    let target_samples = target_stash_frames * PCM_FRAME_SAMPLES;
                    let playout_floor_frames =
                        (target_stash_frames.saturating_sub(3)).max(4);
                    if audio_started
                        && stash_frames < playout_floor_frames
                        && last_low_stash_log.elapsed() > Duration::from_secs(2)
                    {
                        on_log(&HealthEpisode::PcmUnderrun.format_line(&format!(
                            "low stash={stash_frames} frames (risk of stutter)"
                        )));
                        metrics.lock().record_underrun_low();
                        last_low_stash_log = Instant::now();
                        pulse_low_stash += 1;
                    }
                    if playout_underrun && stash_frames >= target_stash_frames {
                        if let Some((sender, _)) = streaming.as_mut() {
                            sender.resync();
                        }
                        playout_underrun = false;
                        on_log(
                            &HealthEpisode::Recovered.format_line("stash_refilled_after_underrun"),
                        );
                    }
                    if stash.len() > max_stash_samples {
                        let drop = stash.len().saturating_sub(target_samples);
                        if drop > 0 {
                            let dropped_frames = drop / PCM_FRAME_SAMPLES;
                            stash.drain(0..drop);
                            if audio_started && last_drop_log.elapsed() > Duration::from_secs(2) {
                                on_log(&HealthEpisode::PcmDrop.format_line(&format!(
                                    "trimmed {dropped_frames} stash frame(s) to cap"
                                )));
                                record_stress_logged(&mut stability, "pcm_drop", &mut on_log);
                                last_drop_log = Instant::now();
                            }
                        }
                    }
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

                    let Some((sender, _started)) = streaming.as_mut() else {
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    };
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
                    let max_packets_per_tick = if stash_frames < target_stash_frames {
                        1
                    } else {
                        match send_phase {
                            SendPhase::Warmup => 2,
                            SendPhase::Steady => 4,
                        }
                    };
                    let mut sent_audio = 0u32;
                    loop {
                        let now = clock.elapsed();
                        match sender.next_action(now, ntp) {
                            RealtimeAction::Send(out) => {
                                let _ = control.send_to(out.data, out.to);
                            }
                            RealtimeAction::Audio => {
                                if !audio_started {
                                    break;
                                }
                                let below_floor = stash_frames < playout_floor_frames;
                                if stash.len() < need || below_floor {
                                    let samples = stash.len();
                                    playout_underrun = true;
                                    let chunk: Vec<i32> = vec![0i32; need];
                                    if audio_started
                                        && last_underrun_log.elapsed()
                                            > Duration::from_secs(2)
                                    {
                                        let detail = if below_floor && samples >= need {
                                            format!(
                                                "stash={stash_frames} frames below floor={playout_floor_frames} — hold buffer, send silence"
                                            )
                                        } else {
                                            format!(
                                                "need {need} samples have {samples} — hold stash, send silence"
                                            )
                                        };
                                        on_log(&HealthEpisode::PcmUnderrun.format_line(&detail));
                                        if !below_floor || samples < need {
                                            record_stress_logged(
                                                &mut stability,
                                                "pcm_underrun",
                                                &mut on_log,
                                            );
                                            metrics.lock().record_underrun_full();
                                            pulse_underruns += 1;
                                        }
                                        last_underrun_log = Instant::now();
                                    }
                                    match data.send(sender.packet(&chunk)?) {
                                        Ok(_) => {
                                            sent_audio += 1;
                                            if sent_audio >= max_packets_per_tick {
                                                break;
                                            }
                                        }
                                        Err(_) => {
                                            on_log(&HealthEpisode::RtpBackpressure.format_line(
                                                "RTP queue full",
                                            ));
                                            break;
                                        }
                                    }
                                    continue;
                                }
                                let chunk: Vec<i32> = stash
                                    .drain(..need)
                                    .map(i32::from)
                                    .collect();
                                match data.send(sender.packet(&chunk)?) {
                                    Ok(_) => {
                                        sent_audio += 1;
                                        if sent_audio >= max_packets_per_tick
                                            || stash.len() < need * 2
                                        {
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
                        let pulse_extra = metrics.lock().pulse_extra();
                        on_log(&format!(
                            "[health] episode=stream_pulse detail=stash_frames={stash_frames} target={target_stash_frames} tier={} underruns={pulse_underruns} low_stash={pulse_low_stash} {pulse_extra}",
                            stability.tier()
                        ));
                        pulse_underruns = 0;
                        pulse_low_stash = 0;
                    }
                }
            }
        }
        state.stop();
        Ok(())
    }
}

fn drain_health_lines(rx: &Receiver<String>, on_log: &mut impl FnMut(&str)) {
    while let Ok(line) = rx.try_recv() {
        on_log(&line);
    }
}

/// Answers `POST /command` on the event channel (required after RECORD or the TV drops RTSP).
fn service_event_channel(
    events: &mut Option<EventChannel>,
    inbox: &mut EventInbox,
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