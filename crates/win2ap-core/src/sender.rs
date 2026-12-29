use crate::adapters::cidermill::to_cidermill_credentials;
use crate::adapters::cidermill_outbound::{self, OutboundConfig};
use crate::audio::PCM_FRAME_SAMPLES;
use crate::capture_hub::CaptureFanout;
use crate::profile::EffectiveStreamProfile;
use crate::stream_metrics::StreamMetrics;
use crossbeam_channel::Receiver;
use iopp_ap::hap::HapCredential;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32};
use std::sync::Arc;

pub use crate::adapters::cidermill::{
    load_credentials, parse_stored_credentials, save_credentials,
};

pub struct SenderConfig<'a> {
    pub host: &'a str,
    pub port: u16,
    pub name: &'a str,
    pub credentials: Option<HapCredential>,
    pub profile: &'a EffectiveStreamProfile,
    pub pin: Option<String>,
    /// After a disconnect, skip 1-frame warmup and flush queued capture before streaming.
    pub after_reconnect: bool,
    pub machine_extra_prebuffer: i32,
    pub live_machine_extra: Option<Arc<AtomicI32>>,
    pub metrics: Arc<Mutex<StreamMetrics>>,
    pub use_virtual_output: bool,
    pub capture_restart: Option<Arc<AtomicBool>>,
    pub capture_fanout: Option<Arc<CaptureFanout>>,
    pub capture_speaker_id: String,
}

pub struct AirPlaySender;

impl AirPlaySender {
    pub fn run(
        cfg: SenderConfig<'_>,
        pcm_rx: &Receiver<[i16; PCM_FRAME_SAMPLES]>,
        capture_health_rx: &Receiver<String>,
        pin_rx: &Receiver<String>,
        stop: Arc<AtomicBool>,
        on_log: impl FnMut(&str) + Send + 'static,
    ) -> anyhow::Result<()> {
        let credentials = match cfg.credentials.as_ref() {
            None => None,
            Some(c) => Some(to_cidermill_credentials(c)?),
        };
        cidermill_outbound::run(
            OutboundConfig {
                host: cfg.host,
                port: cfg.port,
                name: cfg.name,
                credentials,
                profile: cfg.profile,
                pin: cfg.pin,
                after_reconnect: cfg.after_reconnect,
                machine_extra_prebuffer: cfg.machine_extra_prebuffer,
                live_machine_extra: cfg.live_machine_extra,
                metrics: cfg.metrics,
                use_virtual_output: cfg.use_virtual_output,
                capture_restart: cfg.capture_restart,
                capture_fanout: cfg.capture_fanout,
                capture_speaker_id: cfg.capture_speaker_id,
            },
            pcm_rx,
            capture_health_rx,
            pin_rx,
            stop,
            on_log,
        )
    }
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
        assert_eq!(cred.storage, raw);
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
        assert_eq!(cred.storage, expected.storage);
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
