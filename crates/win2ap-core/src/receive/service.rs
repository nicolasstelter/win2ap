use crate::receive::controller_store::FileControllerStore;
use crate::receive::host::{serve_forever, HostOptions};
use crate::receive::identity_store::{default_display_name, load_or_create_identity};
use crate::receive::mdns::{host_label, MdnsRegistrar};
use crate::session::log_to_file;
use crate::settings::AppSettings;
use cidermill_airplay::receiver::{ReceiverConfig, ReceiverIdentity};
use parking_lot::Mutex;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

static RECEIVE_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn is_active() -> bool {
    RECEIVE_ACTIVE.load(Ordering::SeqCst)
}

pub fn outbound_blocked_reason() -> Option<&'static str> {
    if is_active() {
        Some("Stop receive from iPhone before streaming to a TV or speaker.")
    } else {
        None
    }
}

#[derive(Debug, Clone, Default)]
pub struct ReceiveStatus {
    pub listening: bool,
    pub display_name: String,
    pub port: u16,
    pub last_error: Option<String>,
}

pub struct ReceiveService {
    inner: Arc<ReceiveInner>,
}

struct ReceiveInner {
    stop: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
    mdns: Mutex<Option<MdnsRegistrar>>,
    status: Mutex<ReceiveStatus>,
    controllers: Arc<FileControllerStore>,
}

impl ReceiveService {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(ReceiveInner {
                stop: Arc::new(AtomicBool::new(false)),
                worker: Mutex::new(None),
                mdns: Mutex::new(None),
                status: Mutex::new(ReceiveStatus::default()),
                controllers: Arc::new(FileControllerStore::load()),
            }),
        }
    }

    pub fn status(&self) -> ReceiveStatus {
        self.inner.status.lock().clone()
    }

    pub fn start(&self, settings: &AppSettings) -> anyhow::Result<()> {
        if is_active() {
            return Ok(());
        }
        self.stop();
        let receive = settings.receive.clone();
        let display_name = receive
            .display_name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(default_display_name);
        let port = receive.listen_port.max(1);
        let identity = load_or_create_identity(&display_name)?;
        let config = build_config(identity, port, Arc::clone(&self.inner.controllers))?;
        let ad = config.advertisement();
        let host = host_label();
        let mdns_reg = MdnsRegistrar::register(ad.clone(), &host)?;
        *self.inner.mdns.lock() = Some(mdns_reg);
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let actual_port = listener.local_addr()?.port();
        log_to_file(&format!(
            "[receive] listening as \"{display_name}\" on port {actual_port}"
        ));
        RECEIVE_ACTIVE.store(true, Ordering::SeqCst);
        {
            let mut st = self.inner.status.lock();
            st.listening = true;
            st.display_name = display_name;
            st.port = actual_port;
            st.last_error = None;
        }
        let stop = Arc::clone(&self.inner.stop);
        stop.store(false, Ordering::SeqCst);
        let options = HostOptions {
            output_device_id: receive.output_device_id.clone(),
        };
        let handle = std::thread::spawn(move || {
            serve_forever(listener, config, options, stop);
        });
        *self.inner.worker.lock() = Some(handle);
        Ok(())
    }

    pub fn stop(&self) {
        if !RECEIVE_ACTIVE.load(Ordering::SeqCst) {
            return;
        }
        self.inner.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.inner.worker.lock().take() {
            let _ = handle.join();
        }
        *self.inner.mdns.lock() = None;
        RECEIVE_ACTIVE.store(false, Ordering::SeqCst);
        {
            let mut st = self.inner.status.lock();
            st.listening = false;
        }
        log_to_file("[receive] stopped");
    }

    pub fn clear_pairings(&self) -> anyhow::Result<()> {
        self.inner
            .controllers
            .clear_all()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        log_to_file("[receive] cleared paired senders");
        Ok(())
    }
}

impl Default for ReceiveService {
    fn default() -> Self {
        Self::new()
    }
}

fn build_config(
    identity: ReceiverIdentity,
    port: u16,
    controllers: Arc<FileControllerStore>,
) -> anyhow::Result<Arc<ReceiverConfig>> {
    let store: Arc<dyn cidermill_airplay::receiver::ControllerStore> = controllers;
    let config = ReceiverConfig::builder(identity, port)
        .allow_transient(true)
        .controllers(store)
        .build();
    Ok(config)
}

impl ReceiveService {
    pub fn try_start_when_outbound_idle(
        &self,
        settings: &AppSettings,
        outbound_active: bool,
    ) -> anyhow::Result<()> {
        if outbound_active {
            anyhow::bail!("Stop streaming to speakers/TV before receiving from iPhone.");
        }
        self.start(settings)
    }
}
