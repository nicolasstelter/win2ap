//! cidermill-airplay adapter: HAP parse, ALAC encode, RTSP session phase.

use cidermill_airplay::audio::alac::AlacConfig;
use cidermill_airplay::audio::RealtimeStats;
use cidermill_airplay::pairing::HapCredentials;
use iopp_ap::alac::Encode;
use iopp_ap::core::Direction;
use iopp_ap::hap::{HapCredential, Verify};
use iopp_ap::rtsp::{SessionControl, SessionPhase};
use iopp_ap::wasapi::FramePcm;

pub fn parse_hap_credential(raw: &str) -> Result<HapCredential, String> {
    let parsed = HapCredentials::parse(raw.trim()).map_err(|e| e.to_string())?;
    HapCredential::parse(&parsed.to_storage_string())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SendReplayStats {
    pub retransmit_requests: u64,
    pub replies_unavailable: u64,
    pub packets_retransmitted: u64,
    pub replies_over_budget: u64,
}

impl From<RealtimeStats> for SendReplayStats {
    fn from(s: RealtimeStats) -> Self {
        Self {
            retransmit_requests: s.retransmit_requests,
            replies_unavailable: s.replies_unavailable,
            packets_retransmitted: s.packets_retransmitted,
            replies_over_budget: s.replies_over_budget,
        }
    }
}

pub fn to_cidermill_credentials(c: &HapCredential) -> anyhow::Result<HapCredentials> {
    HapCredentials::parse(&c.storage).map_err(Into::into)
}

pub fn hap_from_cidermill(c: &HapCredentials) -> anyhow::Result<HapCredential> {
    HapCredential::parse(&c.to_storage_string()).map_err(|e| anyhow::anyhow!(e))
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
    fn encode(&mut self, pcm: &FramePcm) -> Result<Vec<u8>, String> {
        self.config
            .encode_verbatim_i16(pcm)
            .map_err(|e| e.to_string())
    }
}

pub struct StoredHap {
    credential: Option<HapCredential>,
}

impl StoredHap {
    pub fn new() -> Self {
        Self { credential: None }
    }

    pub fn load(&mut self, raw: &str) -> Result<(), String> {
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
    fn verify(&mut self, credential: &HapCredential) -> Result<(), String> {
        parse_hap_credential(&credential.storage)?;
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
    fn setup(&mut self, direction: Direction) -> Result<(), String> {
        if direction != Direction::Push && direction != Direction::Receive {
            return Err("rtsp session is push or receive".into());
        }
        self.phase = SessionPhase::Setup;
        Ok(())
    }

    fn record(&mut self) -> Result<(), String> {
        if self.phase != SessionPhase::Setup && self.phase != SessionPhase::Recording {
            return Err("session is not set up".into());
        }
        self.phase = SessionPhase::Recording;
        Ok(())
    }

    fn answer_command(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn teardown(&mut self) -> Result<(), String> {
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

    #[test]
    fn parse_hap_credential_rejects_garbage() {
        assert!(parse_hap_credential("not-a-credential").is_err());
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
