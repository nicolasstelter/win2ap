use crate::audio::mute::LocalMute;
use crate::audio::{default_device, CaptureSource, FramePcm, LoopbackCapture, VirtualOutput};
use crate::capture_hub::CaptureFanout;
use crate::discovery::{self, RaopReceiver};
use crate::health::{HealthCounters, HealthEpisode};
use crate::paths::AppPaths;
use crate::profile::{EffectiveStreamProfile, StreamProfileOverrides, StreamingProfileResolver};
use crate::sender::{clear_credentials, load_credentials, AirPlaySender, SenderConfig};
use crate::settings::AppSettings;
use crate::speaker::{log_output_tag, speaker_id, SPEAKER_MAX_RECONNECT_ATTEMPTS};
use crate::stability::StabilityController;
use crate::stream_metrics::StreamMetrics;
use crossbeam_channel::{bounded, Receiver, Sender};
use iopp_ap::hap::HapCredential;
use iopp_ap::{ClassifiedError, RecoveryAction, RecoveryMachine, RecoveryPolicy};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct StreamTarget {
    pub speaker_id: String,
    pub host: String,
    pub port: u16,
    pub name: String,
    pub profile: EffectiveStreamProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamPhase {
    Idle,
    Pairing,
    Streaming,
    Stopping,
    Error,
}

pub struct StreamSession {
    inner: Arc<SessionInner>,
}

struct SessionInner {
    phase: Mutex<StreamPhase>,
    stop: Arc<AtomicBool>,
    pin_txs: Mutex<HashMap<String, Sender<String>>>,
    workers: Mutex<Vec<JoinHandle<()>>>,
    fanout: Mutex<Option<Arc<CaptureFanout>>>,
    capture: Mutex<Option<LoopbackCapture>>,
    saved_default: Mutex<Option<String>>,
    health: Mutex<HealthCounters>,
    started_at: Mutex<Option<Instant>>,
    active_profile: Mutex<Option<EffectiveStreamProfile>>,
    session_id: Mutex<Option<String>>,
    mute: Mutex<Option<LocalMute>>,
    log_subs: Mutex<Vec<Sender<String>>>,
    /// Set when the sender will retry; cleared when `READY` logs after a reconnect.
    reconnect_recover_pending: AtomicBool,
    /// Active AirPlay worker generations; worker clears on exit if still current.
    worker_generation: AtomicU32,
    stream_metrics: Arc<Mutex<StreamMetrics>>,
    last_stability_tier: Mutex<u8>,
    live_machine_extra: Mutex<Option<Arc<AtomicI32>>>,
    capture_restart: Arc<AtomicBool>,
}

impl StreamSession {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(SessionInner {
                phase: Mutex::new(StreamPhase::Idle),
                stop: Arc::new(AtomicBool::new(false)),
                pin_txs: Mutex::new(HashMap::new()),
                workers: Mutex::new(Vec::new()),
                fanout: Mutex::new(None),
                capture: Mutex::new(None),
                saved_default: Mutex::new(None),
                health: Mutex::new(HealthCounters::default()),
                started_at: Mutex::new(None),
                active_profile: Mutex::new(None),
                session_id: Mutex::new(None),
                mute: Mutex::new(None),
                log_subs: Mutex::new(Vec::new()),
                reconnect_recover_pending: AtomicBool::new(false),
                worker_generation: AtomicU32::new(0),
                stream_metrics: Arc::new(Mutex::new(StreamMetrics::default())),
                last_stability_tier: Mutex::new(0),
                live_machine_extra: Mutex::new(None),
                capture_restart: Arc::new(AtomicBool::new(false)),
            }),
        }
    }

    pub fn phase(&self) -> StreamPhase {
        *self.inner.phase.lock()
    }

    pub fn is_active(&self) -> bool {
        matches!(self.phase(), StreamPhase::Pairing | StreamPhase::Streaming)
    }

    pub fn subscribe_logs(&self) -> Receiver<String> {
        let (tx, rx) = bounded(256);
        self.inner.log_subs.lock().push(tx);
        rx
    }

    fn push_log_line(&self, line: &str) {
        log_to_file(line);
        if line.starts_with("[health]") {
            self.inner.health.lock().record_line(line);
            if line.contains("episode=stability_tier") {
                if let Some(rest) = line.split("tier=").nth(1) {
                    if let Some(d) = rest.chars().next().and_then(|c| c.to_digit(10)) {
                        *self.inner.last_stability_tier.lock() = d as u8;
                    }
                }
            }
        }
        for s in self.inner.log_subs.lock().iter() {
            let _ = s.try_send(line.to_string());
        }
    }

    fn emit_log_output(&self, output_name: &str, line: &str) {
        let tagged = log_output_tag(output_name, line);
        self.emit_log(&tagged);
    }

    fn emit_log(&self, line: &str) {
        self.push_log_line(line);
        if line.contains("READY") || line.contains("Connected — streaming") {
            *self.inner.phase.lock() = StreamPhase::Streaming;
            // `airplay_reconnect` recovered is logged from the sender once audio playout resumes.
            let _ = self
                .inner
                .reconnect_recover_pending
                .swap(false, Ordering::SeqCst);
        }
        if line.contains("episode=disconnect") || line.contains("episode=reconnecting") {
            *self.inner.phase.lock() = StreamPhase::Pairing;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &self,
        host: String,
        port: u16,
        pin: Option<String>,
        name: String,
        mute_local: bool,
        use_virtual_output: bool,
        render_device_id: Option<String>,
        settings: &AppSettings,
        overrides: Option<StreamProfileOverrides>,
        discovery_hint: Option<&[RaopReceiver]>,
    ) -> anyhow::Result<()> {
        let profile = StreamingProfileResolver::resolve(settings, overrides.as_ref());
        let id = speaker_id(&host, port);
        let mut pins = HashMap::new();
        if let Some(p) = pin {
            pins.insert(id.clone(), p);
        }
        self.start_multi(
            vec![StreamTarget {
                speaker_id: id,
                host,
                port,
                name,
                profile,
            }],
            pins,
            mute_local,
            use_virtual_output,
            render_device_id,
            settings,
            discovery_hint,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_multi(
        &self,
        targets: Vec<StreamTarget>,
        pins: HashMap<String, String>,
        mute_local: bool,
        use_virtual_output: bool,
        render_device_id: Option<String>,
        settings: &AppSettings,
        discovery_hint: Option<&[RaopReceiver]>,
    ) -> anyhow::Result<()> {
        if self.is_active() {
            anyhow::bail!("Already streaming.");
        }
        if let Some(msg) = crate::receive::outbound_blocked_reason() {
            anyhow::bail!("{msg}");
        }
        if targets.is_empty() {
            anyhow::bail!("No receivers selected.");
        }
        if targets.len() > settings.max_concurrent_speakers_usize() {
            anyhow::bail!(
                "Too many speakers ({}); max is {}.",
                targets.len(),
                settings.max_concurrent_speakers_usize()
            );
        }

        let mut route_log = |line: &str| self.emit_log(line);
        crate::atv_route::apply_before_stream(settings, &targets, &mut route_log)?;

        self.inner.stop.store(false, Ordering::SeqCst);
        let sid = format!("{:08x}", rand::random::<u32>());
        *self.inner.session_id.lock() = Some(sid.clone());
        *self.inner.started_at.lock() = Some(Instant::now());
        *self.inner.health.lock() = HealthCounters::default();
        *self.inner.last_stability_tier.lock() = 0;
        *self.inner.stream_metrics.lock() = StreamMetrics::default();
        *self.inner.phase.lock() = StreamPhase::Pairing;
        *self.inner.active_profile.lock() = Some(targets[0].profile.clone());
        *self.inner.pin_txs.lock() = HashMap::new();
        self.inner.workers.lock().clear();

        let profile_ref = &targets[0].profile;
        let mut calibration = settings.stability_calibration.clone();
        calibration.clamp_extra_for_profile(profile_ref);
        let mut machine_extra = calibration.recommended_extra_prebuffer_frames;
        if use_virtual_output {
            machine_extra = machine_extra.max(2);
            if machine_extra > calibration.recommended_extra_prebuffer_frames {
                self.emit_log(
                    "Virtual output: applying VB-Cable baseline extra prebuffer for this session.",
                );
            }
        }
        let live_extra = Arc::new(AtomicI32::new(machine_extra));
        *self.inner.live_machine_extra.lock() = Some(Arc::clone(&live_extra));

        self.emit_log(&format!(
            "--- session start id={sid} speakers={} ---",
            targets.len()
        ));
        if targets.len() > 1 {
            self.emit_log(
                "Multi-speaker: playback may be slightly out of sync between speakers (see Settings).",
            );
            self.emit_log("[health] episode=capture_hub_start detail=shared_capture");
        }
        for t in &targets {
            self.emit_log_output(&t.name, &t.profile.summary_line());
        }
        self.emit_log(&format!(
            "Stability calibration: extra_prebuffer_frames={machine_extra} (persisted)"
        ));

        for t in &targets {
            warn_if_missing_txt(&t.host, t.port, discovery_hint, |m| {
                self.emit_log_output(&t.name, m);
            });
        }

        let capture_source = resolve_capture_source(
            use_virtual_output,
            render_device_id.as_deref(),
            &mut self.inner.saved_default.lock(),
            |m| self.emit_log(m),
        )?;

        let (capture_health_tx, capture_health_master) = bounded::<String>(64);
        let log_cap = self.clone();
        std::thread::spawn(move || {
            while let Ok(line) = capture_health_master.recv() {
                log_cap.push_log_line(&line);
            }
        });

        let metrics_arc = Arc::clone(&self.inner.stream_metrics);
        self.inner.capture_restart.store(false, Ordering::SeqCst);
        let mut capture = LoopbackCapture::start_with_restart(
            capture_source,
            Some(capture_health_tx),
            Some(metrics_arc),
            Arc::clone(&self.inner.capture_restart),
        )?;
        let pcm_source = capture.take_receiver();
        *self.inner.capture.lock() = Some(capture);

        let fanout = CaptureFanout::start(pcm_source);
        *self.inner.fanout.lock() = Some(Arc::clone(&fanout));

        if mute_local {
            self.emit_log(
                "Note: muting PC speakers can silence the AirPlay stream on some PCs — leave unchecked if TV is quiet.",
            );
            if let Ok(m) = LocalMute::try_mute_default() {
                *self.inner.mute.lock() = Some(m);
                self.emit_log("Muted local speakers.");
            }
        }

        let use_virtual_output_c = use_virtual_output;
        let capture_restart_c = Arc::clone(&self.inner.capture_restart);
        let stop_flag = Arc::clone(&self.inner.stop);

        let fanout_arc = Arc::clone(self.inner.fanout.lock().as_ref().expect("fanout"));

        for target in targets {
            let speaker_pcm = fanout_arc.register(&target.speaker_id);

            let (pin_tx, pin_rx) = bounded::<String>(1);
            if let Some(p) = pins.get(&target.speaker_id) {
                let _ = pin_tx.send(p.clone());
            }
            self.inner
                .pin_txs
                .lock()
                .insert(target.speaker_id.clone(), pin_tx);

            let creds = load_credentials(&target.host, target.port);
            if creds.is_some() {
                self.emit_log_output(&target.name, "Using saved pairing.");
            }
            self.emit_log_output(&target.name, "Opening AirPlay session…");

            let (_speaker_health_tx, speaker_health_rx) = bounded::<String>(8);

            let handle = spawn_speaker_worker(
                Arc::clone(&self.inner),
                self.clone(),
                target,
                creds,
                speaker_pcm,
                Arc::clone(&fanout_arc),
                speaker_health_rx,
                pin_rx,
                live_extra.clone(),
                use_virtual_output_c,
                Arc::clone(&capture_restart_c),
                Arc::clone(&stop_flag),
            );
            self.inner.workers.lock().push(handle);
        }
        Ok(())
    }

    pub fn submit_pin(&self, pin: String) -> anyhow::Result<()> {
        let pins = self.inner.pin_txs.lock();
        if pins.len() == 1 {
            if let Some(tx) = pins.values().next() {
                tx.send(pin)?;
                self.emit_log("Sent pairing code to sender.");
            }
        } else {
            anyhow::bail!("Multiple speakers are pairing — use submit_pin_for_speaker.");
        }
        Ok(())
    }

    pub fn submit_pin_for_speaker(&self, speaker_id: &str, pin: String) -> anyhow::Result<()> {
        if let Some(tx) = self.inner.pin_txs.lock().get(speaker_id) {
            tx.send(pin)?;
            self.emit_log(&format!("Sent pairing code for speaker {speaker_id}."));
            Ok(())
        } else {
            anyhow::bail!("No pairing wait for speaker {speaker_id}.");
        }
    }

    pub fn stop(&self) -> anyhow::Result<()> {
        if self.phase() == StreamPhase::Idle || self.phase() == StreamPhase::Stopping {
            return Ok(());
        }
        *self.inner.phase.lock() = StreamPhase::Stopping;
        self.inner.worker_generation.fetch_add(1, Ordering::SeqCst);
        self.inner.stop.store(true, Ordering::SeqCst);
        self.inner.pin_txs.lock().clear();
        let had_fanout = self.inner.fanout.lock().is_some();
        let handles: Vec<_> = self.inner.workers.lock().drain(..).collect();
        for h in handles {
            let _ = h.join();
        }
        if had_fanout {
            self.emit_log("[health] episode=capture_hub_stop detail=shared_capture");
        }
        *self.inner.fanout.lock() = None;
        let settings = AppSettings::load();
        self.write_session_summary(&settings);
        *self.inner.live_machine_extra.lock() = None;
        *self.inner.capture.lock() = None;
        if let Some(m) = self.inner.mute.lock().take() {
            let _ = m.restore();
        }
        if let Some(saved) = self.inner.saved_default.lock().take() {
            match default_device::try_set_default_render(&saved) {
                Ok(()) => self.emit_log("Restored previous Windows output device."),
                Err(e) => self.emit_log(&format!(
                    "Warning: could not restore previous output device ({e:#})."
                )),
            }
        }
        *self.inner.phase.lock() = StreamPhase::Idle;
        self.emit_log("Stopped.");
        Ok(())
    }

    fn write_session_summary(&self, settings: &AppSettings) {
        let duration = self
            .inner
            .started_at
            .lock()
            .as_ref()
            .map(|s| s.elapsed().as_secs())
            .unwrap_or(0);
        let health = self.inner.health.lock();
        let metrics = self.inner.stream_metrics.lock();
        let metrics_suffix = metrics.summary_metrics_suffix();
        let profile = self
            .inner
            .active_profile
            .lock()
            .as_ref()
            .map(|p| p.summary_line())
            .unwrap_or_else(|| "stream profile: (unknown)".into());
        let suffix = health.summary_suffix(&profile, &metrics_suffix);
        let line = suffix.replace("{duration}", &duration.to_string());
        log_to_file(&line);

        let profile_snap = self.inner.active_profile.lock().clone();
        let tier = *self.inner.last_stability_tier.lock();
        if let Some(ref profile_snap) = profile_snap {
            let persisted_extra = settings
                .stability_calibration
                .recommended_extra_prebuffer_frames;
            let effective = crate::calibration::effective_target_stash_frames(
                profile_snap,
                persisted_extra,
                &metrics,
                tier,
            );
            let before = settings
                .stability_calibration
                .recommended_extra_prebuffer_frames;
            let mut updated = settings.clone();
            updated.stability_calibration.apply_session_result(
                profile_snap,
                &metrics,
                tier,
                effective,
            );
            let diagnosis = metrics.last_diagnosis();
            let allow_live = matches!(diagnosis, "healthy" | "playout_underrun" | "clock_drift");
            if allow_live {
                if let Some(ref live) = *self.inner.live_machine_extra.lock() {
                    let live_v = live.load(Ordering::Relaxed);
                    if live_v
                        > updated
                            .stability_calibration
                            .recommended_extra_prebuffer_frames
                    {
                        updated
                            .stability_calibration
                            .recommended_extra_prebuffer_frames = live_v;
                    }
                }
            }
            updated
                .stability_calibration
                .clamp_extra_for_profile(profile_snap);
            let after = updated
                .stability_calibration
                .recommended_extra_prebuffer_frames;
            if after != before {
                self.emit_log(&format!(
                    "Stability calibration: updated extra_prebuffer_frames={after} (persisted)"
                ));
            }
            let _ = updated.save();
        }
    }
}

impl Clone for StreamSession {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl Default for StreamSession {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_speaker_worker(
    inner: Arc<SessionInner>,
    log_session: StreamSession,
    target: StreamTarget,
    mut creds: Option<HapCredential>,
    pcm_rx: crossbeam_channel::Receiver<FramePcm>,
    capture_fanout: Arc<CaptureFanout>,
    capture_health_rx: crossbeam_channel::Receiver<String>,
    pin_rx: crossbeam_channel::Receiver<String>,
    live_extra: Arc<AtomicI32>,
    use_virtual_output: bool,
    capture_restart: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
) -> JoinHandle<()> {
    let speaker_name = target.name.clone();
    let speaker_id = target.speaker_id.clone();
    let host_c = target.host.clone();
    let port = target.port;
    let profile_c = target.profile.clone();
    let metrics_worker = Arc::new(Mutex::new(StreamMetrics::default()));
    let reconnect_flag = Arc::new(AtomicBool::new(false));
    let _worker_gen = inner.worker_generation.fetch_add(1, Ordering::SeqCst) + 1;

    std::thread::spawn(move || {
        let stability = Arc::new(parking_lot::Mutex::new(StabilityController::new(
            &profile_c,
            live_extra.load(Ordering::Relaxed),
            use_virtual_output,
        )));
        let recovery = Arc::new(parking_lot::Mutex::new(RecoveryMachine::new(
            RecoveryPolicy {
                max_attempts: SPEAKER_MAX_RECONNECT_ATTEMPTS + 1,
                max_elapsed: Duration::from_secs(120),
                retry_delay: Duration::from_millis(750),
                wait_delay: Duration::from_secs(1),
                delay_cap: Duration::from_secs(8),
            },
        )));
        let recovery_started = Arc::new(parking_lot::Mutex::new(Instant::now()));
        let recovering = Arc::new(AtomicBool::new(false));
        let reached_ready = Arc::new(AtomicBool::new(false));
        let mut pending_pin: Option<String> = None;
        loop {
            if stop_flag.load(Ordering::SeqCst) {
                break;
            }
            reached_ready.store(false, Ordering::SeqCst);
            let after_reconnect = reconnect_flag.load(Ordering::SeqCst);
            let log_name = speaker_name.clone();
            let log_sess = log_session.clone();
            let reconnect_cb = Arc::clone(&reconnect_flag);
            let stability_cb = Arc::clone(&stability);
            let recovery_cb = Arc::clone(&recovery);
            let recovery_started_cb = Arc::clone(&recovery_started);
            let recovering_cb = Arc::clone(&recovering);
            let reached_ready_cb = Arc::clone(&reached_ready);
            let result = AirPlaySender::run(
                SenderConfig {
                    host: &host_c,
                    port,
                    name: "win2ap",
                    credentials: creds.clone(),
                    profile: &profile_c,
                    pin: pending_pin.clone(),
                    after_reconnect,
                    machine_extra_prebuffer: live_extra.load(Ordering::Relaxed),
                    live_machine_extra: Some(Arc::clone(&live_extra)),
                    metrics: Arc::clone(&metrics_worker),
                    use_virtual_output,
                    capture_restart: Some(Arc::clone(&capture_restart)),
                    capture_fanout: Some(Arc::clone(&capture_fanout)),
                    capture_speaker_id: speaker_id.clone(),
                },
                &pcm_rx,
                &capture_health_rx,
                &pin_rx,
                Arc::clone(&stop_flag),
                move |line| {
                    if line == "READY" {
                        reached_ready_cb.store(true, Ordering::SeqCst);
                        stability_cb.lock().reset_reconnect();
                        recovery_cb.lock().reset();
                        *recovery_started_cb.lock() = Instant::now();
                        recovering_cb.store(false, Ordering::SeqCst);
                        reconnect_cb.store(false, Ordering::SeqCst);
                    }
                    log_sess.emit_log_output(&log_name, line);
                },
            );
            match result {
                Ok(()) => break,
                Err(e) => {
                    if stop_flag.load(Ordering::SeqCst) {
                        break;
                    }
                    if reached_ready.load(Ordering::SeqCst) {
                        pending_pin = None;
                        refresh_auth_for_retry(&mut creds, &pending_pin, &host_c, port);
                    }
                    let classified = classify_send_error(&e);
                    log_session.emit_log_output(
                        &speaker_name,
                        &format!(
                            "Connect failed: {e:#} kind={} recovery={}",
                            classified.kind.as_str(),
                            classified.recovery().as_str()
                        ),
                    );
                    reconnect_flag.store(true, Ordering::SeqCst);
                    inner
                        .reconnect_recover_pending
                        .store(true, Ordering::SeqCst);
                    if !recovering.load(Ordering::SeqCst) {
                        recovery.lock().reset();
                        *recovery_started.lock() = Instant::now();
                        recovering.store(true, Ordering::SeqCst);
                    }
                    let attempt = stability.lock().next_reconnect_attempt();
                    let elapsed = recovery_started.lock().elapsed();
                    let action = recovery.lock().on_failure(&classified, elapsed);
                    match action {
                        RecoveryAction::Delay { duration } => {
                            let delay = duration.as_millis() as u64;
                            log_session.emit_log_output(
                                &speaker_name,
                                &format!(
                                    "[health] episode=speaker_reconnect_scheduled detail=attempt {attempt} delay_ms={delay} kind={}",
                                    classified.kind.as_str()
                                ),
                            );
                            let _ = stability.lock().record_stress("reconnecting");
                            refresh_auth_for_retry(&mut creds, &pending_pin, &host_c, port);
                            while pcm_rx.try_recv().is_ok() {}
                            if !sleep_interruptible(duration, &stop_flag) {
                                break;
                            }
                            if matches!(
                                recovery.lock().on_delay_elapsed(),
                                RecoveryAction::Stop { .. }
                            ) {
                                break;
                            }
                        }
                        RecoveryAction::Retry => {
                            refresh_auth_for_retry(&mut creds, &pending_pin, &host_c, port);
                            while pcm_rx.try_recv().is_ok() {}
                        }
                        RecoveryAction::Pair | RecoveryAction::Authenticate => {
                            log_session.emit_log_output(&speaker_name, "NEED_PIN");
                            log_session.emit_log_output(
                                &speaker_name,
                                "Enter the 4-digit code shown on your Apple TV.",
                            );
                            match wait_for_pin(&pin_rx, &stop_flag) {
                                Some(pin) => {
                                    clear_credentials(&host_c, port);
                                    pending_pin = Some(pin);
                                    creds = None;
                                    let _ = recovery.lock().on_action_ok();
                                    while pcm_rx.try_recv().is_ok() {}
                                }
                                None => {
                                    log_session.emit_log_output(
                                        &speaker_name,
                                        &HealthEpisode::GiveUp.format_line("PIN cancelled"),
                                    );
                                    break;
                                }
                            }
                        }
                        RecoveryAction::Rekey | RecoveryAction::FreeCapacity => {
                            refresh_auth_for_retry(&mut creds, &pending_pin, &host_c, port);
                            let _ = recovery.lock().on_action_ok();
                            while pcm_rx.try_recv().is_ok() {}
                        }
                        RecoveryAction::Reset => {
                            refresh_auth_for_retry(&mut creds, &pending_pin, &host_c, port);
                            if !sleep_interruptible(Duration::from_secs(1), &stop_flag) {
                                break;
                            }
                            let _ = recovery.lock().on_action_ok();
                            while pcm_rx.try_recv().is_ok() {}
                        }
                        RecoveryAction::FixInput
                        | RecoveryAction::Stop { .. }
                        | RecoveryAction::Recovered => {
                            log_session.emit_log_output(
                                &speaker_name,
                                &format!(
                                    "Error: {e:#} kind={} recovery={}",
                                    classified.kind.as_str(),
                                    classified.recovery().as_str()
                                ),
                            );
                            log_session.emit_log_output(
                                &speaker_name,
                                &HealthEpisode::GiveUp.format_line(&format!("{e:#}")),
                            );
                            log_session.emit_log_output(
                                &speaker_name,
                                &format!(
                                    "[health] episode=speaker_gave_up detail={} kind={}",
                                    action.as_str(),
                                    classified.kind.as_str()
                                ),
                            );
                            break;
                        }
                    }
                }
            }
        }
        capture_fanout.unregister(&speaker_id);
        log_session.emit_log_output(
            &speaker_name,
            "[health] episode=speaker_leave detail=worker_exit",
        );
    })
}

fn resolve_capture_source(
    use_virtual_output: bool,
    render_device_id: Option<&str>,
    saved_default: &mut Option<String>,
    mut log: impl FnMut(&str),
) -> anyhow::Result<CaptureSource> {
    if use_virtual_output {
        let cable = VirtualOutput::find_virtual_cable()?.ok_or_else(|| {
            anyhow::anyhow!(
                "Virtual output device not found. Install VB-Audio Virtual Cable, then reboot or replug audio."
            )
        })?;
        *saved_default = default_device::get_default_render_id()?;
        if let Err(e) = default_device::try_set_default_render(&cable.id) {
            log(&format!(
                "Warning: could not switch Windows output ({e:#}). Set “{}” manually in Sound settings.",
                cable.name
            ));
        } else {
            log(&format!(
                "Windows output set to {} — apps should play audio there.",
                cable.name
            ));
        }
        if let Some(out) = VirtualOutput::find_cable_output_capture()? {
            log(&format!(
                "Capture source: {} (direct recording endpoint)",
                out.name
            ));
            return Ok(CaptureSource::DirectCapture {
                capture_device_id: out.id,
            });
        }
        log(&format!(
            "Capture source: {} (loopback)",
            default_device::describe_device(&cable.id)
        ));
        return Ok(CaptureSource::LoopbackRender {
            render_device_id: Some(cable.id),
        });
    }
    let id = render_device_id.map(|s| s.to_string());
    log(&match id.as_deref() {
        None => "Capture source: Windows default output (loopback)".into(),
        Some(i) => format!(
            "Capture source: {} (loopback)",
            default_device::describe_device(i)
        ),
    });
    Ok(CaptureSource::LoopbackRender {
        render_device_id: id,
    })
}

pub fn log_to_file(line: &str) {
    let path = AppPaths::log_file();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let timestamp = chrono_lite_timestamp();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{timestamp}] {line}");
        let _ = f.flush();
    }
}

pub(crate) fn chrono_lite_timestamp() -> String {
    local_time_hms().unwrap_or_else(utc_time_hms)
}

fn utc_time_hms() -> String {
    use std::time::SystemTime;
    let dur = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs();
    let h = (secs / 3600 % 24) as u32;
    let m = (secs / 60 % 60) as u32;
    let s = (secs % 60) as u32;
    format!("{h:02}:{m:02}:{s:02}Z")
}

#[cfg(windows)]
fn local_time_hms() -> Option<String> {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = unsafe { GetLocalTime() };
    Some(format!(
        "{:02}:{:02}:{:02}",
        st.wHour, st.wMinute, st.wSecond
    ))
}

#[cfg(not(windows))]
fn local_time_hms() -> Option<String> {
    None
}

fn refresh_auth_for_retry(
    creds: &mut Option<HapCredential>,
    pending_pin: &Option<String>,
    host: &str,
    port: u16,
) {
    if pending_pin.is_some() {
        return;
    }
    if let Some(saved) = load_credentials(host, port) {
        *creds = Some(saved);
    }
}

fn sleep_interruptible(duration: Duration, stop_flag: &AtomicBool) -> bool {
    let started = Instant::now();
    while started.elapsed() < duration {
        if stop_flag.load(Ordering::SeqCst) {
            return false;
        }
        let remaining = duration.saturating_sub(started.elapsed());
        std::thread::sleep(remaining.min(Duration::from_millis(200)));
    }
    !stop_flag.load(Ordering::SeqCst)
}

fn wait_for_pin(
    pin_rx: &crossbeam_channel::Receiver<String>,
    stop_flag: &AtomicBool,
) -> Option<String> {
    loop {
        if stop_flag.load(Ordering::SeqCst) {
            return None;
        }
        match pin_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(pin) => return Some(pin),
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => return None,
        }
    }
}

fn classify_send_error(err: &anyhow::Error) -> ClassifiedError {
    crate::adapters::cidermill::classify_send_error(err)
}

pub async fn discover_receivers() -> anyhow::Result<Vec<RaopReceiver>> {
    discovery::discover(std::time::Duration::from_secs(4)).await
}

pub fn test_connection(host: &str, port: u16) -> anyhow::Result<bool> {
    test_connection_timeout(host, port, Duration::from_secs(5))
}

pub fn test_connection_timeout(host: &str, port: u16, timeout: Duration) -> anyhow::Result<bool> {
    use std::net::TcpStream;
    let addr: std::net::SocketAddr = format!("{host}:{port}").parse()?;
    Ok(TcpStream::connect_timeout(&addr, timeout).is_ok())
}

fn warn_if_missing_txt(
    host: &str,
    port: u16,
    hint: Option<&[RaopReceiver]>,
    mut log: impl FnMut(&str),
) {
    if !discovery::txt_for_host(hint.unwrap_or(&[]), host, port).is_empty() {
        return;
    }
    if tokio::runtime::Handle::try_current().is_err() {
        if let Ok(rt) = tokio::runtime::Runtime::new() {
            if let Ok(found) = rt.block_on(discovery::discover(Duration::from_millis(500))) {
                if !discovery::txt_for_host(&found, host, port).is_empty() {
                    return;
                }
            }
        }
    }
    log("Warning: no mDNS TXT records — discovery may have failed.");
}
#[cfg(test)]
mod tests {
    use super::chrono_lite_timestamp;

    #[test]
    fn timestamp_hms_format() {
        let t = chrono_lite_timestamp();
        let parts: Vec<_> = t.split(':').collect();
        assert_eq!(parts.len(), 3);
        assert!(parts
            .iter()
            .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_digit())));
    }
}
