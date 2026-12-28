use crate::audio::{
    default_device, LoopbackCapture, VirtualOutput,
};
use crate::audio::mute::LocalMute;
use crate::discovery::{self, RaopReceiver};
use crate::health::{HealthCounters, HealthEpisode};
use crate::paths::AppPaths;
use crate::profile::{EffectiveStreamProfile, StreamProfileOverrides, StreamingProfileResolver};
use crate::sender::{load_credentials, AirPlaySender, SenderConfig};
use crate::stability::StabilityController;
use crate::settings::AppSettings;
use crate::stream_metrics::StreamMetrics;
use crossbeam_channel::{bounded, Receiver, Sender};
use parking_lot::Mutex;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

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
    pin_tx: Mutex<Option<Sender<String>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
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
}

impl StreamSession {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(SessionInner {
                phase: Mutex::new(StreamPhase::Idle),
                stop: Arc::new(AtomicBool::new(false)),
                pin_tx: Mutex::new(None),
                worker: Mutex::new(None),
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

    fn emit_log(&self, line: &str) {
        self.push_log_line(line);
        if line == "READY" || line.contains("Connected — streaming") {
            *self.inner.phase.lock() = StreamPhase::Streaming;
            if self
                .inner
                .reconnect_recover_pending
                .swap(false, Ordering::SeqCst)
            {
                self.push_log_line(
                    &HealthEpisode::Recovered.format_line("airplay_reconnect"),
                );
            }
        }
        if line.contains("episode=disconnect") || line.contains("episode=reconnecting") {
            *self.inner.phase.lock() = StreamPhase::Pairing;
        }
    }

    pub fn start(
        &self,
        host: String,
        port: u16,
        pin: Option<String>,
        _name: String,
        mute_local: bool,
        use_virtual_output: bool,
        render_device_id: Option<String>,
        settings: &AppSettings,
        overrides: Option<StreamProfileOverrides>,
        discovery_hint: Option<&[RaopReceiver]>,
    ) -> anyhow::Result<()> {
        if self.is_active() {
            anyhow::bail!("Already streaming.");
        }
        self.inner.stop.store(false, Ordering::SeqCst);
        let profile = StreamingProfileResolver::resolve(settings, overrides.as_ref());
        *self.inner.active_profile.lock() = Some(profile.clone());
        let sid = format!("{:08x}", rand::random::<u32>());
        *self.inner.session_id.lock() = Some(sid.clone());
        *self.inner.started_at.lock() = Some(Instant::now());
        *self.inner.health.lock() = HealthCounters::default();
        *self.inner.last_stability_tier.lock() = 0;
        *self.inner.stream_metrics.lock() = StreamMetrics::default();
        *self.inner.phase.lock() = StreamPhase::Pairing;

        let mut calibration = settings.stability_calibration.clone();
        calibration.clamp_extra_for_profile(&profile);
        let machine_extra = calibration.recommended_extra_prebuffer_frames;

        self.emit_log(&format!("--- session start id={sid} ---"));
        self.emit_log(&profile.summary_line());
        self.emit_log(&format!(
            "Stability calibration: extra_prebuffer_frames={machine_extra} (persisted)"
        ));

        warn_if_missing_txt(&host, port, discovery_hint, |m| self.emit_log(m));

        let capture_id = resolve_capture_id(
            use_virtual_output,
            render_device_id.as_deref(),
            &mut *self.inner.saved_default.lock(),
            |m| self.emit_log(m),
        )?;

        let (pin_tx, pin_rx) = bounded::<String>(1);
        *self.inner.pin_tx.lock() = Some(pin_tx.clone());
        if let Some(p) = pin {
            let _ = pin_tx.send(p);
        }

        let (capture_health_tx, capture_health_rx) = bounded::<String>(64);
        let metrics_arc = Arc::clone(&self.inner.stream_metrics);
        let mut capture = LoopbackCapture::start(
            capture_id.as_deref(),
            Some(capture_health_tx),
            Some(metrics_arc),
        )?;
        let pcm_rx = capture.take_receiver();
        *self.inner.capture.lock() = Some(capture);

        if mute_local {
            self.emit_log(
                "Note: muting PC speakers can silence the AirPlay stream on some PCs — leave unchecked if TV is quiet.",
            );
            if let Ok(m) = LocalMute::try_mute_default() {
                *self.inner.mute.lock() = Some(m);
                self.emit_log("Muted local speakers.");
            }
        }

        let creds = load_credentials(&host, port);
        if creds.is_some() {
            self.emit_log("Using saved pairing.");
        }

        self.emit_log("Opening AirPlay session…");

        let inner = Arc::clone(&self.inner);
        let log_session = self.clone();
        let log_err = self.clone();
        let host_c = host.clone();
        let profile_c = profile.clone();
        let machine_extra_c = machine_extra;
        let use_virtual_output_c = use_virtual_output;
        let metrics_worker = Arc::clone(&self.inner.stream_metrics);
        let stop_flag = Arc::clone(&inner.stop);
        inner.stop.store(false, Ordering::SeqCst);

        let worker_gen = inner.worker_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let handle = std::thread::spawn(move || {
            let stability = Arc::new(parking_lot::Mutex::new(StabilityController::new(
                &profile_c,
                machine_extra_c,
            )));
            let mut creds = creds;
            loop {
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                let stability_cb = Arc::clone(&stability);
                let log_session_cb = log_session.clone();
                let inner_cb = Arc::clone(&inner);
                let after_reconnect = inner
                    .reconnect_recover_pending
                    .load(Ordering::SeqCst);
                let result = AirPlaySender::run(
                    SenderConfig {
                        host: &host_c,
                        port,
                        name: "win2ap",
                        credentials: creds.clone(),
                        profile: &profile_c,
                        pin: None,
                        after_reconnect,
                        machine_extra_prebuffer: machine_extra_c,
                        metrics: Arc::clone(&metrics_worker),
                        use_virtual_output: use_virtual_output_c,
                    },
                    &pcm_rx,
                    &capture_health_rx,
                    &pin_rx,
                    Arc::clone(&stop_flag),
                    move |line| {
                        if line == "READY"
                            && inner_cb
                                .reconnect_recover_pending
                                .load(Ordering::SeqCst)
                        {
                            stability_cb.lock().reset_reconnect();
                        }
                        log_session_cb.emit_log(line);
                    },
                );
                match result {
                    Ok(()) => break,
                    Err(e) => {
                        if stop_flag.load(Ordering::SeqCst) {
                            break;
                        }
                        inner
                            .reconnect_recover_pending
                            .store(true, Ordering::SeqCst);
                        let attempt = stability.lock().next_reconnect_attempt();
                        if attempt > StabilityController::MAX_RECONNECT {
                            log_err.emit_log(
                                &HealthEpisode::GiveUp.format_line(&format!("{e:#}")),
                            );
                            log_err.emit_log(&format!("Error: {e:#} (gave up reconnecting)"));
                            *inner.phase.lock() = StreamPhase::Error;
                            break;
                        }
                        creds = load_credentials(&host_c, port).or(creds);
                        let delay = stability.lock().reconnect_delay_ms();
                        log_err.emit_log(&format!(
                            "[health] episode=reconnecting attempt={attempt} in {delay}ms ({e:#})"
                        ));
                        let _ = stability.lock().record_stress("reconnecting");
                        let mut flushed = 0usize;
                        while pcm_rx.try_recv().is_ok() {
                            flushed += 1;
                        }
                        if flushed > 0 {
                            log_err.emit_log(&format!(
                                "Flushed {flushed} captured frame(s) while reconnecting."
                            ));
                        }
                        std::thread::sleep(Duration::from_millis(delay));
                    }
                }
            }
            if inner.worker_generation.load(Ordering::SeqCst) == worker_gen
                && !stop_flag.load(Ordering::SeqCst)
                && *inner.phase.lock() != StreamPhase::Error
            {
                *inner.phase.lock() = StreamPhase::Error;
                log_err.emit_log("Error: stream worker stopped unexpectedly.");
            }
        });
        *self.inner.worker.lock() = Some(handle);
        Ok(())
    }

    pub fn submit_pin(&self, pin: String) -> anyhow::Result<()> {
        if let Some(tx) = self.inner.pin_tx.lock().as_ref() {
            tx.send(pin)?;
            self.emit_log("Sent pairing code to sender.");
        }
        Ok(())
    }

    pub fn stop(&self) -> anyhow::Result<()> {
        if self.phase() == StreamPhase::Idle || self.phase() == StreamPhase::Stopping {
            return Ok(());
        }
        *self.inner.phase.lock() = StreamPhase::Stopping;
        self.inner.worker_generation.fetch_add(1, Ordering::SeqCst);
        self.inner.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.inner.worker.lock().take() {
            let _ = h.join();
        }
        let settings = AppSettings::load();
        self.write_session_summary(&settings);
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
            let persisted_extra = settings.stability_calibration.recommended_extra_prebuffer_frames;
            let effective = crate::calibration::effective_target_stash_frames(
                profile_snap,
                persisted_extra,
                &metrics,
                tier,
            );
            let before = settings.stability_calibration.recommended_extra_prebuffer_frames;
            let mut updated = settings.clone();
            updated.stability_calibration.apply_session_result(
                profile_snap,
                &metrics,
                tier,
                effective,
            );
            let after = updated.stability_calibration.recommended_extra_prebuffer_frames;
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

fn resolve_capture_id(
    use_virtual_output: bool,
    render_device_id: Option<&str>,
    saved_default: &mut Option<String>,
    mut log: impl FnMut(&str),
) -> anyhow::Result<Option<String>> {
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
        log(&format!(
            "Capture source: {}",
            default_device::describe_device(&cable.id)
        ));
        return Ok(Some(cable.id));
    }
    let id = render_device_id.map(|s| s.to_string());
    log(&match id.as_deref() {
        None => "Capture source: Windows default output".into(),
        Some(i) => format!("Capture source: {}", default_device::describe_device(i)),
    });
    Ok(id)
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
    if let Ok(rt) = tokio::runtime::Runtime::new() {
        if let Ok(found) = rt.block_on(discovery::discover(Duration::from_millis(500))) {
            if !discovery::txt_for_host(&found, host, port).is_empty() {
                return;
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
