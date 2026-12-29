//! AirPlay receive: cidermill receiver host, identity, pairings, mDNS advertise.

mod controller_store;
mod hex;
mod host;
mod identity_store;
mod mdns;
use cidermill_airplay::receiver::{ControllerStore, ReceiverConfig, ReceiverIdentity};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub use host::HostOptions as ReceiveHostOptions;
pub use mdns::MdnsRegistrar as InboundMdnsRegistrar;
pub use crate::adapters::cidermill_rtp::{
    buffered_counters_from_stats, buffered_stream_counters_from_stats, inbound_counters_from_stats,
    playout_counters_from_stats, realtime_stream_counters_from_stats,
};

/// Stable receiver identity (device id, keys) for this PC.
pub struct InboundIdentity(ReceiverIdentity);

pub fn default_display_name() -> String {
    identity_store::default_display_name()
}

pub fn load_or_create_identity(display_name: &str) -> anyhow::Result<InboundIdentity> {
    identity_store::load_or_create_identity(display_name).map(InboundIdentity)
}

#[derive(Clone)]
pub struct PairedSenderStore(Arc<controller_store::FileControllerStore>);

impl PairedSenderStore {
    pub fn load() -> Self {
        Self(Arc::new(controller_store::FileControllerStore::load()))
    }

    pub fn clear_all(&self) -> anyhow::Result<()> {
        self.0.clear_all().map_err(|e| anyhow::anyhow!("{e}"))
    }
}

fn build_config(
    identity: ReceiverIdentity,
    port: u16,
    controllers: Arc<controller_store::FileControllerStore>,
) -> anyhow::Result<Arc<ReceiverConfig>> {
    let store: Arc<dyn ControllerStore> = controllers;
    Ok(ReceiverConfig::builder(identity, port)
        .allow_transient(true)
        .controllers(store)
        .build())
}

pub fn register_mdns(
    identity: &InboundIdentity,
    port: u16,
    controllers: &PairedSenderStore,
) -> anyhow::Result<InboundMdnsRegistrar> {
    let config = build_config(identity.0.clone(), port, Arc::clone(&controllers.0))?;
    let ad = config.advertisement();
    mdns::MdnsRegistrar::register(ad, &mdns::host_label())
}

fn serve_forever(
    listener: TcpListener,
    identity: InboundIdentity,
    port: u16,
    controllers: PairedSenderStore,
    options: host::HostOptions,
    stop: Arc<AtomicBool>,
) {
    match build_config(identity.0, port, controllers.0) {
        Ok(config) => host::serve_forever(listener, config, options, stop),
        Err(e) => crate::session::log_to_file(&format!("[receive] config failed: {e:#}")),
    }
}

/// Orchestration facade for inbound receive (identity, mDNS, host thread, pairings).
pub struct InboundReceiveRuntime {
    controllers: PairedSenderStore,
}

impl InboundReceiveRuntime {
    pub fn new() -> Self {
        Self {
            controllers: PairedSenderStore::load(),
        }
    }

    pub fn default_display_name() -> String {
        default_display_name()
    }

    pub fn load_identity(display_name: &str) -> anyhow::Result<InboundIdentity> {
        load_or_create_identity(display_name)
    }

    pub fn register_mdns(
        &self,
        identity: &InboundIdentity,
        port: u16,
    ) -> anyhow::Result<InboundMdnsRegistrar> {
        register_mdns(identity, port, &self.controllers)
    }

    pub fn clear_pairings(&self) -> anyhow::Result<()> {
        self.controllers.clear_all()
    }

    pub fn spawn_host(
        &self,
        listener: TcpListener,
        identity: InboundIdentity,
        port: u16,
        options: ReceiveHostOptions,
        stop: Arc<AtomicBool>,
    ) -> std::thread::JoinHandle<()> {
        let controllers = self.controllers.clone();
        std::thread::spawn(move || {
            serve_forever(listener, identity, port, controllers, options, stop);
        })
    }
}

impl Default for InboundReceiveRuntime {
    fn default() -> Self {
        Self::new()
    }
}
