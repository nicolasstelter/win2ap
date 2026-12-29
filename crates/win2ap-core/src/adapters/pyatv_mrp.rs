//! Apple TV **MRP** control (output device routing) via [pyatv-rs](https://github.com/SkrOYC/pyatv-rs).
//!
//! Only compiled with feature `atv-mrp-route`.

use std::net::IpAddr;
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;

use pyatv::{FileStorage, Protocol, ScanOptions, Storage};

fn patch_config_for_mrp_tunnel(config: &mut pyatv::BaseConfig) {
    let needs_model = config
        .get_service(Protocol::AirPlay)
        .is_some_and(|s| s.property("model").is_none());
    let needs_osvers = config
        .get_service(Protocol::AirPlay)
        .is_some_and(|s| s.property("osvers").is_none());
    let model = needs_model
        .then(|| {
            config
                .device_info
                .raw_model()
                .map(str::to_owned)
                .or_else(|| {
                    config
                        .get_service(Protocol::Raop)
                        .and_then(|s| s.property("am"))
                        .map(str::to_owned)
                })
        })
        .flatten();
    let osvers = needs_osvers.then(|| {
        config
            .device_info
            .version()
            .and_then(|v| v.split('.').next().map(str::to_owned))
            .unwrap_or_else(|| "18".to_owned())
    });
    let Some(airplay) = config.get_service_mut(Protocol::AirPlay) else {
        return;
    };
    if let Some(model) = model {
        airplay.properties.insert("model".into(), model);
    }
    if let Some(major) = osvers {
        airplay.properties.insert("osvers".into(), major);
    }
}

fn open_storage(storage_path: &Path) -> anyhow::Result<Arc<dyn Storage>> {
    let storage: Arc<dyn Storage> = Arc::new(FileStorage::new(storage_path));
    storage
        .load()
        .map_err(|e| anyhow::anyhow!("load MRP storage {}: {e:?}", storage_path.display()))?;
    Ok(storage)
}

async fn scan_config(host: &str) -> anyhow::Result<pyatv::BaseConfig> {
    let ip = IpAddr::from_str(host)?;
    let mut opts = ScanOptions::default();
    opts.hosts = vec![ip];
    let mut config = pyatv::scan(opts)
        .await?
        .into_iter()
        .find(|d| d.address == ip)
        .ok_or_else(|| anyhow::anyhow!("no Apple TV control services at {host}"))?;
    patch_config_for_mrp_tunnel(&mut config);
    Ok(config)
}

/// Set the Apple TV's active audio outputs (e.g. Bluetooth AirPods UIDs from `output_devices`).
pub async fn set_output_devices(
    host: &str,
    storage_path: &Path,
    device_uids: &[String],
) -> anyhow::Result<()> {
    if device_uids.is_empty() {
        anyhow::bail!("no output device UIDs configured");
    }
    let config = scan_config(host).await?;

    let storage = open_storage(storage_path)?;
    let atv = pyatv::connect(&config, None, storage)
        .await
        .map_err(|e| anyhow::anyhow!("atv connect: {e:?}"))?;

    let Some(audio) = atv.audio() else {
        anyhow::bail!("Apple TV has no MRP audio (pair Companion + AirPlay first)");
    };

    audio
        .set_output_devices(device_uids)
        .await
        .map_err(|e| anyhow::anyhow!("set_output_devices: {e:?}"))?;
    Ok(())
}

/// List routable output devices (identifier + name).
pub async fn list_output_devices(
    host: &str,
    storage_path: &Path,
) -> anyhow::Result<Vec<(String, Option<String>)>> {
    let config = scan_config(host).await?;

    let storage = open_storage(storage_path)?;
    let atv = pyatv::connect(&config, None, storage)
        .await
        .map_err(|e| anyhow::anyhow!("atv connect: {e:?}"))?;
    let Some(audio) = atv.audio() else {
        anyhow::bail!("no MRP audio");
    };
    Ok(audio
        .output_devices()
        .into_iter()
        .map(|d| (d.identifier, d.name))
        .collect())
}