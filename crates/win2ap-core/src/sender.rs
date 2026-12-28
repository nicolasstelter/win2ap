use crate::audio::PCM_FRAME_SAMPLES;
use crate::health::HealthEpisode;
use crate::profile::EffectiveStreamProfile;
use crate::stability::StabilityController;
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
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct SenderConfig<'a> {
    pub host: &'a str,
    pub port: u16,
    pub name: &'a str,
    pub credentials: Option<HapCredentials>,
    pub profile: &'a EffectiveStreamProfile,
    pub pin: Option<String>,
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
        pin_rx: &Receiver<String>,
        stop: Arc<AtomicBool>,
        mut on_log: impl FnMut(&str) + Send + 'static,
    ) -> anyhow::Result<()> {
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
        if let Some(events) = media_session.events.take() {
            spawn_event_pump(events, Arc::clone(&stop));
        }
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
        let mut stability = StabilityController::new(cfg.profile);
        let steady_prebuffer_frames = cfg.profile.prebuffer_frames.max(1) as usize;
        let warmup_prebuffer_frames = cfg.profile.warmup_prebuffer_frames().max(1) as usize;
        let uses_warmup = cfg.profile.uses_stream_warmup();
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
        let mut prebuffer_logged = false;
        let mut warmup_full_since: Option<Instant> = None;
        const WARMUP_HOLD: Duration = Duration::from_secs(1);
        let max_stash_frames = (steady_prebuffer_frames + 4).clamp(6, 14);
        let max_stash_samples = max_stash_frames * PCM_FRAME_SAMPLES;
        let target_stash_frames = steady_prebuffer_frames.max(2);

        while !stop.load(Ordering::SeqCst) {
            let now = clock.elapsed();
            match state.poll(now) {
                Action::Send { step, request } => {
                    let response = match channel.session_request(request) {
                        Ok(r) => r,
                        Err(e) => {
                            on_log(&HealthEpisode::Disconnect.format_line(&format!("{e:#}")));
                            let _ = stability.record_stress("disconnect");
                            return Err(e.into());
                        }
                    };
                    if let (Step::SetParameter(push), false) = (step, response.is_success()) {
                        on_log(&format!("receiver refused push {push:?} ({})", response.status));
                    }
                    state.on_response(&response)?;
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
                    let _ = stability.record_stress("disconnect");
                    anyhow::bail!("AirPlay session ended");
                }
                Action::Failed { reason, .. } => {
                    on_log(&HealthEpisode::Disconnect.format_line(&reason));
                    let _ = stability.record_stress("disconnect");
                    anyhow::bail!("AirPlay failed: {reason}");
                }
                _ => {
                    // One frame per tick so RTSP /feedback and control stay on schedule.
                    if stash.len() < max_stash_samples {
                        if let Ok(frame) = pcm_rx.try_recv() {
                            stash.extend_from_slice(&frame);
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
                    let target_samples = target_stash_frames * PCM_FRAME_SAMPLES;
                    if stash.len() > max_stash_samples {
                        let drop = stash.len().saturating_sub(target_samples);
                        if drop > 0 {
                            stash.drain(0..drop);
                        }
                    }
                    if send_phase == SendPhase::Warmup {
                        if stash_frames >= steady_prebuffer_frames {
                            let since = *warmup_full_since.get_or_insert_with(Instant::now);
                            if since.elapsed() >= WARMUP_HOLD {
                                send_phase = SendPhase::Steady;
                                warmup_full_since = None;
                                stability.set_adapt_enabled(cfg.profile.stability_adapt);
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
                            "stash holds {stash_frames} frames (trimmed to cap)"
                        )));
                        let _ = stability.record_stress("pcm_backpressure");
                        last_backpressure_log = Instant::now();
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
                    if send_phase == SendPhase::Steady
                        && audio_started
                        && backlog_frames > 6
                    {
                        let due = sender.next_packet_due();
                        if now > due + Duration::from_millis(40) {
                            let _ = sender.skip_to_backlog(due, now);
                        }
                    }
                    let max_packets_per_tick = match send_phase {
                        SendPhase::Warmup => 2,
                        SendPhase::Steady => 4,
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
                                if stash.len() < need {
                                    break;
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
                                            let _ = stability.record_stress("rtp_backpressure");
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
                        if let Some(line) = stability.evaluate_tier_down() {
                            on_log(&line);
                        }
                    }
                }
            }
        }
        state.stop();
        Ok(())
    }
}

/// Answers `POST /command` on the event channel (required after RECORD or the TV drops RTSP).
fn spawn_event_pump(mut events: EventChannel, stop: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let mut inbox = EventInbox::new();
        while !stop.load(Ordering::SeqCst) {
            match events.poll() {
                Ok(bytes) if !bytes.is_empty() => {
                    let pushed = inbox.push(&bytes);
                    if !pushed.received().is_empty()
                        && events.respond(&pushed.reply_bytes()).is_err()
                    {
                        break;
                    }
                    if pushed.desynced().is_some() {
                        break;
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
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
    use cidermill_airplay::pairing::HapCredentials;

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
}