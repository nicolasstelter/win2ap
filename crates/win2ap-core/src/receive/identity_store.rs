use cidermill_airplay::receiver::ReceiverIdentity;
use cidermill_airplay::OsRng;
use cidermill_airplay::SigningKey;
use serde::{Deserialize, Serialize};
use std::fs;

use crate::paths::AppPaths;
use crate::receive::hex::{decode_hex, encode_hex};

#[derive(Debug, Serialize, Deserialize)]
struct IdentityFile {
    device_id: String,
    pairing_id: String,
    signing_key_hex: String,
}

pub fn load_or_create_identity(display_name: &str) -> anyhow::Result<ReceiverIdentity> {
    let path = AppPaths::receive_identity_file();
    let mut identity = if path.is_file() {
        let text = fs::read_to_string(&path)?;
        let file: IdentityFile = serde_json::from_str(&text)?;
        let key_bytes: [u8; 32] = decode_hex(&file.signing_key_hex)
            .map_err(|()| anyhow::anyhow!("bad signing key hex"))?
            .try_into()
            .map_err(|_| anyhow::anyhow!("bad signing key length"))?;
        ReceiverIdentity::new(
            display_name,
            file.device_id,
            file.pairing_id,
            SigningKey::from_bytes(&key_bytes),
        )
    } else {
        ReceiverIdentity::generate(display_name, &mut OsRng)
    };
    identity.name = display_name.to_owned();
    persist_identity(&identity)?;
    Ok(identity)
}

pub fn persist_identity(identity: &ReceiverIdentity) -> anyhow::Result<()> {
    let path = AppPaths::receive_identity_file();
    let file = IdentityFile {
        device_id: identity.device_id.clone(),
        pairing_id: identity.pairing_id.clone(),
        signing_key_hex: encode_hex(identity.signing_key.to_bytes()),
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_string_pretty(&file)?)?;
    Ok(())
}

pub fn default_display_name() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "win2ap".into())
}