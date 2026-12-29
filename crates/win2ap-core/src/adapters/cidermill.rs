//! cidermill-airplay adapter: HAP parse, ALAC encode, RTSP session phase.

use cidermill_airplay::audio::alac::AlacConfig;
use cidermill_airplay::client::PinKind;
use cidermill_airplay::pairing::constants::{HKP_PIN, HKP_VERIFY};
use cidermill_airplay::pairing::{
    HapCredentials, PairSetup, PairSetupStep, PairVerify, SetupMode, SetupSecrets, Step,
};
use cidermill_airplay::tlv8::tag;
use cidermill_airplay::{AirPlayError, ControlChannel, OsRng};
use iopp_ap::alac::{AlacError, Encode};
use iopp_ap::core::Direction;
use iopp_ap::hap::{HapCredential, HapError, Pair, PairingError, Verify};
use iopp_ap::rtsp::{RtspError, SessionControl, SessionPhase};
use iopp_ap::wasapi::FramePcm;
use std::time::Duration;

#[derive(Clone, Copy)]
enum HapOp {
    Setup,
    Verify,
}

pub fn hap_from_airplay(error: AirPlayError, verify: bool) -> HapError {
    let op = if verify { HapOp::Verify } else { HapOp::Setup };
    match error {
        AirPlayError::Pairing(pairing) => {
            let mapped = PairingError::from_code(pairing.code());
            if mapped == PairingError::Backoff {
                let delay = mapped.retry_after().unwrap_or(iopp_ap::hap::BACKOFF_BASE);
                return match op {
                    HapOp::Setup => HapError::pairing_backoff(delay),
                    HapOp::Verify => HapError::verify_backoff(delay),
                };
            }
            match op {
                HapOp::Setup => HapError::Pairing(mapped),
                HapOp::Verify => HapError::Verify(mapped),
            }
        }
        AirPlayError::PeerUnauthenticated(detail) => match op {
            HapOp::Setup => HapError::Pairing(PairingError::Authentication),
            HapOp::Verify => HapError::unpaired(detail),
        },
        AirPlayError::Decrypt => HapError::integrity("a frame did not authenticate"),
        AirPlayError::Io(source)
            if matches!(
                source.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) =>
        {
            HapError::timeout(source.to_string())
        }
        AirPlayError::Connect { source, .. }
            if matches!(
                source.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) =>
        {
            HapError::timeout(source.to_string())
        }
        AirPlayError::Io(source) => HapError::adapter(source.to_string()),
        AirPlayError::Connect { addr, source } => {
            HapError::adapter(format!("could not connect to {addr}: {source}"))
        }
        AirPlayError::ConnectionRetired { reason } => HapError::adapter(reason),
        AirPlayError::Protocol(detail)
        | AirPlayError::Credentials(detail)
        | AirPlayError::InvalidState(detail)
        | AirPlayError::UnexpectedPairingStep(detail) => HapError::malformed(detail),
        AirPlayError::Status { code: 470, .. } => match op {
            HapOp::Setup => HapError::Pairing(PairingError::Unavailable),
            HapOp::Verify => HapError::Verify(PairingError::Unavailable),
        },
        other => HapError::adapter(other.to_string()),
    }
}

/// Map worker/send `anyhow` errors to contract classification (orchestration entry point).
pub fn classify_send_error(err: &anyhow::Error) -> iopp_ap::ClassifiedError {
    use iopp_ap::hap::HapError;
    use iopp_ap::rtsp::RtspError;
    use iopp_ap::ProtocolError;
    if let Some(hap) = err.downcast_ref::<HapError>() {
        return hap.classified();
    }
    if let Some(rtsp) = err.downcast_ref::<RtspError>() {
        return rtsp.classified();
    }
    if let Some(rtp) = err.downcast_ref::<iopp_ap::rtp::RtpError>() {
        return rtp.classified();
    }
    if let Some(wasapi) = err.downcast_ref::<iopp_ap::wasapi::WasapiError>() {
        return wasapi.classified();
    }
    if let Some(air) = err.downcast_ref::<AirPlayError>() {
        return classify_airplay_ref(air, true);
    }
    let message = format!("{err:#}");
    if message.contains("PIN cancelled") {
        return iopp_ap::ClassifiedError::new(
            iopp_ap::Protocol::HAP,
            iopp_ap::ErrorKind::Permanent,
            message,
        );
    }
    iopp_ap::ClassifiedError::new(
        iopp_ap::Protocol::RTSP,
        iopp_ap::ErrorKind::Transient,
        message,
    )
}

pub fn classify_airplay_ref(error: &AirPlayError, verify: bool) -> iopp_ap::ClassifiedError {
    use iopp_ap::ProtocolError;
    match error {
        AirPlayError::Pairing(pairing) => {
            let mapped = PairingError::from_code(pairing.code());
            if mapped == PairingError::Backoff {
                let delay = mapped.retry_after().unwrap_or(iopp_ap::hap::BACKOFF_BASE);
                return if verify {
                    HapError::verify_backoff(delay).classified()
                } else {
                    HapError::pairing_backoff(delay).classified()
                };
            }
            if verify {
                HapError::Verify(mapped).classified()
            } else {
                HapError::Pairing(mapped).classified()
            }
        }
        AirPlayError::PeerUnauthenticated(detail) => {
            if verify {
                HapError::unpaired(detail.clone()).classified()
            } else {
                HapError::Pairing(PairingError::Authentication).classified()
            }
        }
        AirPlayError::Decrypt => HapError::integrity("a frame did not authenticate").classified(),
        AirPlayError::Io(source)
            if matches!(
                source.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) =>
        {
            HapError::timeout(source.to_string()).classified()
        }
        AirPlayError::Connect { source, .. }
            if matches!(
                source.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) =>
        {
            HapError::timeout(source.to_string()).classified()
        }
        AirPlayError::Protocol(detail)
        | AirPlayError::Credentials(detail)
        | AirPlayError::InvalidState(detail)
        | AirPlayError::UnexpectedPairingStep(detail) => {
            HapError::malformed(detail.clone()).classified()
        }
        AirPlayError::Status { code: 470, .. } => {
            if verify {
                HapError::Verify(PairingError::Unavailable).classified()
            } else {
                HapError::Pairing(PairingError::Unavailable).classified()
            }
        }
        other => iopp_ap::rtsp::RtspError::transient(other.to_string()).classified(),
    }
}

fn hap_from_pairing_tlv(reply: &cidermill_airplay::Tlv8, verify: bool) -> Option<HapError> {
    let code = reply.get_byte(tag::ERROR)?;
    let mapped = PairingError::from_code(code);
    if mapped == PairingError::Backoff {
        let delay = reply
            .get_u32(tag::RETRY_DELAY)
            .map(|seconds| Duration::from_secs(u64::from(seconds.max(1))))
            .unwrap_or(iopp_ap::hap::BACKOFF_BASE);
        return Some(if verify {
            HapError::verify_backoff(delay)
        } else {
            HapError::pairing_backoff(delay)
        });
    }
    Some(if verify {
        HapError::Verify(mapped)
    } else {
        HapError::Pairing(mapped)
    })
}

fn pair_hap_keeping_delay(
    channel: &mut ControlChannel,
    pin: &str,
    rng: &mut OsRng,
) -> Result<HapCredentials, HapError> {
    let mut setup = PairSetup::new(SetupMode::Pin, rng);
    setup.set_pin(pin);
    let mut message = setup.start().map_err(|e| hap_from_airplay(e, false))?;
    loop {
        let reply = channel
            .post_tlv("/pair-setup", &message, HKP_PIN)
            .map_err(|e| hap_from_airplay(e, false))?;
        if let Some(error) = hap_from_pairing_tlv(&reply, false) {
            return Err(error);
        }
        match setup
            .handle(&reply)
            .map_err(|e| hap_from_airplay(e, false))?
        {
            PairSetupStep::Send(next) => message = next,
            PairSetupStep::Done(SetupSecrets::Paired(credentials)) => return Ok(credentials),
            PairSetupStep::Done(_) => {
                return Err(HapError::malformed(
                    "a PIN pair-setup ended without leaving a pairing behind",
                ))
            }
            PairSetupStep::NeedPin => {
                return Err(HapError::malformed(
                    "the receiver asked for a PIN that was already supplied",
                ))
            }
            _ => {
                return Err(HapError::malformed(
                    "pair-setup returned an unexpected step",
                ))
            }
        }
    }
}

fn verify_stored_keeping_delay(
    channel: &mut ControlChannel,
    credentials: &HapCredentials,
    rng: &mut OsRng,
) -> Result<cidermill_airplay::pairing::SessionKeys, HapError> {
    let mut verify =
        PairVerify::with_credentials(credentials, rng).map_err(|e| hap_from_airplay(e, true))?;
    let mut message = verify.start().map_err(|e| hap_from_airplay(e, true))?;
    loop {
        let reply = channel
            .post_tlv("/pair-verify", &message, HKP_VERIFY)
            .map_err(|e| hap_from_airplay(e, true))?;
        if let Some(error) = hap_from_pairing_tlv(&reply, true) {
            return Err(error);
        }
        match verify
            .handle(&reply)
            .map_err(|e| hap_from_airplay(e, true))?
        {
            Step::Send(next) => message = next,
            Step::Done(keys) => return Ok(keys),
            _ => {
                return Err(HapError::malformed(
                    "pair-verify returned an unexpected step",
                ))
            }
        }
    }
}

pub fn parse_hap_credential(raw: &str) -> Result<HapCredential, HapError> {
    let parsed =
        HapCredentials::parse(raw.trim()).map_err(|e| HapError::malformed(e.to_string()))?;
    HapCredential::parse(&parsed.to_storage_string())
}

pub fn to_cidermill_credentials(c: &HapCredential) -> Result<HapCredentials, HapError> {
    HapCredentials::parse(&c.storage).map_err(|e| HapError::malformed(e.to_string()))
}

pub fn hap_from_cidermill(c: &HapCredentials) -> Result<HapCredential, HapError> {
    HapCredential::parse(&c.to_storage_string())
}

/// Supports cidermill `to_storage_string()` and legacy Node sender (`label:4×hex`).
pub fn parse_stored_credentials(raw: &str) -> anyhow::Result<HapCredential> {
    let trimmed = raw.trim();
    if let Ok(kit) = parse_hap_credential(trimmed) {
        return Ok(kit);
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() == 5 {
        let hap = parts[1..].join(":");
        return parse_hap_credential(&hap).map_err(|e| anyhow::anyhow!(e));
    }
    anyhow::bail!("unrecognized pairing credentials format")
}

pub fn load_credentials(host: &str, port: u16) -> Option<HapCredential> {
    let path = crate::paths::AppPaths::pairing_file(host, port);
    let text = std::fs::read_to_string(path).ok()?;
    #[derive(serde::Deserialize)]
    struct Stored {
        credentials: String,
    }
    let stored: Stored = serde_json::from_str(&text).ok()?;
    parse_stored_credentials(&stored.credentials).ok()
}

/// HAP pairing and stored auth on a cidermill control channel.
pub struct CidermillHap<'a> {
    channel: &'a mut ControlChannel,
    rng: &'a mut OsRng,
}

impl<'a> CidermillHap<'a> {
    pub fn new(channel: &'a mut ControlChannel, rng: &'a mut OsRng) -> Self {
        Self { channel, rng }
    }

    pub fn authenticate_saved(&mut self, credential: &HapCredential) -> Result<(), HapError> {
        let wire = to_cidermill_credentials(credential)?;
        let keys = verify_stored_keeping_delay(self.channel, &wire, self.rng)?;
        self.channel
            .enable_encryption(&keys)
            .map_err(|e| hap_from_airplay(e, true))
    }

    /// Receiver displays PIN; caller already knows the code (cidermill one-shot API).
    pub fn pair_when_pin_known(&mut self, pin: &str) -> Result<HapCredential, HapError> {
        self.show_pin()?;
        self.pair_with_pin(pin)
    }
}

impl Pair for CidermillHap<'_> {
    fn show_pin(&mut self) -> Result<(), HapError> {
        self.channel
            .show_pin(PinKind::Hap)
            .map_err(|e| hap_from_airplay(e, false))
    }

    fn pair_with_pin(&mut self, pin: &str) -> Result<HapCredential, HapError> {
        let wire = pair_hap_keeping_delay(self.channel, pin.trim(), self.rng)?;
        hap_from_cidermill(&wire)
    }
}

pub fn clear_credentials(host: &str, port: u16) {
    let _ = std::fs::remove_file(crate::paths::AppPaths::pairing_file(host, port));
}

pub fn save_credentials(host: &str, port: u16, cred: &HapCredential) -> anyhow::Result<()> {
    let dir = crate::paths::AppPaths::pairings_dir();
    std::fs::create_dir_all(&dir)?;
    let body = serde_json::json!({
        "credentials": cred.storage,
    });
    std::fs::write(
        crate::paths::AppPaths::pairing_file(host, port),
        body.to_string(),
    )?;
    Ok(())
}

pub struct CidermillAlac {
    config: AlacConfig,
}

impl CidermillAlac {
    pub fn new() -> Result<Self, String> {
        let config = AlacConfig::new(352, 16, 2, 44100).map_err(|e| e.to_string())?;
        Ok(Self { config })
    }
}

impl Encode for CidermillAlac {
    fn encode(&mut self, pcm: &FramePcm) -> Result<Vec<u8>, AlacError> {
        self.config
            .encode_verbatim_i16(pcm)
            .map_err(|e| AlacError::adapter(e.to_string()))
    }
}

pub struct StoredHap {
    credential: Option<HapCredential>,
}

impl StoredHap {
    pub fn new() -> Self {
        Self { credential: None }
    }

    pub fn load(&mut self, raw: &str) -> Result<(), HapError> {
        self.credential = Some(parse_hap_credential(raw)?);
        Ok(())
    }
}

impl Default for StoredHap {
    fn default() -> Self {
        Self::new()
    }
}

impl Verify for StoredHap {
    fn verify(&mut self, credential: &HapCredential) -> Result<(), HapError> {
        HapCredential::parse(&credential.storage)?;
        self.credential = Some(credential.clone());
        Ok(())
    }
}

pub struct CidermillSession {
    phase: SessionPhase,
}

impl CidermillSession {
    pub fn new() -> Self {
        Self {
            phase: SessionPhase::Idle,
        }
    }
}

impl Default for CidermillSession {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionControl for CidermillSession {
    fn setup(&mut self, direction: Direction) -> Result<(), RtspError> {
        if direction != Direction::Push && direction != Direction::Receive {
            return Err(RtspError::Direction);
        }
        self.phase = SessionPhase::Setup;
        Ok(())
    }

    fn record(&mut self) -> Result<(), RtspError> {
        if self.phase != SessionPhase::Setup && self.phase != SessionPhase::Recording {
            return Err(RtspError::NotSetup);
        }
        self.phase = SessionPhase::Recording;
        Ok(())
    }

    fn answer_command(&mut self) -> Result<(), RtspError> {
        Ok(())
    }

    fn teardown(&mut self) -> Result<(), RtspError> {
        self.phase = SessionPhase::Teardown;
        Ok(())
    }

    fn phase(&self) -> SessionPhase {
        self.phase
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iopp_ap::ProtocolError;

    #[test]
    fn classify_send_error_maps_pin_cancelled_to_permanent_hap() {
        let err = anyhow::anyhow!("PIN cancelled by user");
        let c = classify_send_error(&err);
        assert_eq!(c.protocol(), iopp_ap::Protocol::HAP);
        assert_eq!(c.kind(), iopp_ap::ErrorKind::Permanent);
    }

    #[test]
    fn classify_send_error_downcasts_hap_errors() {
        let inner = HapError::unpaired("test");
        let err = anyhow::Error::new(inner);
        assert_eq!(
            classify_send_error(&err).kind(),
            iopp_ap::ErrorKind::Unpaired
        );
    }

    #[test]
    fn parse_hap_credential_rejects_garbage() {
        let err = parse_hap_credential("not-a-credential").unwrap_err();
        assert_eq!(err.kind(), iopp_ap::ErrorKind::Validation);
    }

    #[test]
    fn verify_auth_failure_maps_to_unpaired() {
        let err = hap_from_airplay(
            AirPlayError::Pairing(cidermill_airplay::PairingError::Authentication),
            true,
        );
        assert_eq!(err.kind(), iopp_ap::ErrorKind::Unpaired);
    }

    #[test]
    fn setup_auth_failure_maps_to_authentication() {
        let err = hap_from_airplay(
            AirPlayError::Pairing(cidermill_airplay::PairingError::Authentication),
            false,
        );
        assert_eq!(err.kind(), iopp_ap::ErrorKind::Authentication);
    }

    #[test]
    fn pairing_backoff_keeps_retry_after() {
        let err = hap_from_airplay(
            AirPlayError::Pairing(cidermill_airplay::PairingError::Backoff),
            false,
        );
        assert_eq!(err.kind(), iopp_ap::ErrorKind::RateLimited);
        assert_eq!(err.retry_after(), Some(iopp_ap::hap::BACKOFF_BASE));
    }

    #[test]
    fn alac_encode_pcm_frame_returns_bytes() {
        let mut codec = CidermillAlac::new().unwrap();
        let pcm = [0i16; iopp_ap::wasapi::PCM_FRAME_SAMPLES];
        let bytes = codec.encode(&pcm).unwrap();
        assert!(!bytes.is_empty());
    }

    #[test]
    fn session_setup_push_then_record_sets_recording_phase() {
        let mut session = CidermillSession::new();
        session.setup(Direction::Push).unwrap();
        session.record().unwrap();
        assert_eq!(session.phase(), SessionPhase::Recording);
    }
}
