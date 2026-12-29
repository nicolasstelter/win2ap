//! Maintainer spike: MRP pairing, list Apple TV output devices, route to AirPods UIDs.
//!
//! Not linked into win2ap.exe unless feature `atv-mrp-route` is enabled on win2ap-core.
//!
//! ```text
//! cargo run -p atv_route_spike -- scan
//! cargo run -p atv_route_spike -- pair 192.168.178.117 1234
//! cargo run -p atv_route_spike -- outputs 192.168.178.117
//! cargo run -p atv_route_spike -- route 192.168.178.117 --uids <id>[,<id>]
//! ```

use std::io::Write as _;
use std::net::IpAddr;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use clap::{Parser, Subcommand};
use pyatv::{
    AppleTV, AudioListener, FeatureName, FileStorage, OutputDevice, Protocol, ScanOptions, Storage,
};
use tokio::io::{AsyncBufReadExt, BufReader};

#[derive(Parser)]
#[command(name = "atv_route_spike")]
struct Cli {
    /// Storage file (default `%LOCALAPPDATA%\\win2ap\\atv_mrp.json`)
    #[arg(long, global = true)]
    storage: Option<PathBuf>,

    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Browse LAN / optional host for Apple TV configs.
    Scan {
        #[arg(long)]
        host: Option<String>,
    },
    /// Pair MRP (+ Companion). TV shows a 4-digit PIN; pass it as the second argument or `--pin`.
    ///
    /// Example: `pair 192.168.178.117 4821` or `pair 192.168.178.117 --pin 4821`
    Pair {
        host: String,
        /// PIN from the TV (positional), e.g. `4821` — not a placeholder like ####
        pin_pos: Option<u16>,
        #[arg(long, value_name = "PIN", help = "Same as the positional PIN")]
        pin: Option<u16>,
        /// Pair for MRP output routing (Companion + AirPlay on tvOS 15+; direct MRP if advertised).
        #[arg(long, conflicts_with = "companion_only")]
        mrp_only: bool,
        #[arg(long, conflicts_with = "mrp_only")]
        companion_only: bool,
    },
    /// List current MRP output devices (AirPods show here when paired to TV).
    Outputs {
        host: String,
    },
    /// Wait for playback-group changes and print UIDs (capture AirPods when TV routes to them).
    WatchOutputs {
        host: String,
        #[arg(long, default_value_t = 120)]
        secs: u64,
        #[arg(long, help = "Highlight lines whose name contains this (e.g. AirPods)")]
        name: Option<String>,
    },
    /// Call set_output_devices with the given UIDs (comma-separated).
    Route {
        host: String,
        #[arg(long)]
        uids: String,
    },
}

fn storage_path(cli: &Cli) -> PathBuf {
    cli.storage.clone().unwrap_or_else(default_storage)
}

fn default_storage() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("win2ap")
        .join("atv_mrp.json")
}

fn open_storage(storage_path: &PathBuf) -> anyhow::Result<Arc<dyn Storage>> {
    let storage: Arc<dyn Storage> = Arc::new(FileStorage::new(storage_path.clone()));
    storage
        .load()
        .map_err(|e| anyhow::anyhow!("load {}: {e:?}", storage_path.display()))?;
    Ok(storage)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let store = storage_path(&cli);
    match cli.cmd {
        Command::Scan { host } => cmd_scan(host.as_deref()).await,
        Command::Pair {
            host,
            pin_pos,
            pin,
            mrp_only,
            companion_only,
        } => {
            cmd_pair(
                &host,
                pin_pos.or(pin),
                mrp_only,
                companion_only,
                &store,
            )
            .await
        }
        Command::Outputs { host } => cmd_outputs(&host, &store).await,
        Command::WatchOutputs { host, secs, name } => {
            cmd_watch_outputs(&host, secs, name.as_deref(), &store).await
        }
        Command::Route { host, uids } => {
            let ids: Vec<String> = uids.split(',').map(|s| s.trim().to_string()).collect();
            cmd_route(&host, &ids, &store).await
        }
    }
}

async fn cmd_scan(host: Option<&str>) -> anyhow::Result<()> {
    let mut opts = ScanOptions::default();
    if let Some(h) = host {
        let ip = IpAddr::from_str(h)?;
        opts.hosts = vec![ip];
    }
    let devices = pyatv::scan(opts).await?;
    if devices.is_empty() {
        println!("No Apple TV / AirPlay control targets found.");
        return Ok(());
    }
    for d in devices {
        let id = d.identifier().unwrap_or("?");
        println!(
            "{name}  id={id}  addr={addr}  services={svc}",
            name = d.name,
            addr = d.address,
            svc = d.services.len()
        );
        for s in &d.services {
            println!(
                "    {:?} port={} enabled={} pairing={:?}",
                s.protocol, s.port, s.enabled, s.pairing
            );
        }
    }
    Ok(())
}

async fn find_config(host: &str) -> anyhow::Result<pyatv::BaseConfig> {
    let ip = IpAddr::from_str(host)?;
    let mut opts = ScanOptions::default();
    opts.hosts = vec![ip];
    let mut config = pyatv::scan(opts)
        .await?
        .into_iter()
        .find(|d| d.address == ip)
        .ok_or_else(|| anyhow::anyhow!("no pyatv device at {host}"))?;
    patch_config_for_mrp_tunnel(&mut config);
    Ok(config)
}

/// pyatv gates the AirPlay→MRP tunnel on AirPlay TXT `model`/`osvers`. Scans often only have `am=`
/// on RAOP; without this, `OutputDevices` stays unsupported on tvOS 15+.
fn patch_config_for_mrp_tunnel(config: &mut pyatv::BaseConfig) {
    let needs_model = config
        .get_service(Protocol::AirPlay)
        .is_some_and(|s| s.property("model").is_none());
    let needs_osvers = config
        .get_service(Protocol::AirPlay)
        .is_some_and(|s| s.property("osvers").is_none());
    let model = needs_model.then(|| {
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
    }).flatten();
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

fn pairable(protocol: Protocol, config: &pyatv::BaseConfig) -> bool {
    config.get_service(protocol).is_some_and(|s| {
        s.enabled && !matches!(s.pairing, pyatv::PairingRequirement::Unsupported)
    })
}

/// Protocol order for `--mrp-only` / default pairing on modern Apple TVs (MRP over AirPlay tunnel).
fn pair_protocols(config: &pyatv::BaseConfig, mrp_only: bool, companion_only: bool) -> Vec<Protocol> {
    if companion_only {
        return pairable(Protocol::Companion, config)
            .then_some(vec![Protocol::Companion])
            .unwrap_or_default();
    }

    let routing_stack = || {
        let mut v = Vec::new();
        if pairable(Protocol::Companion, config) {
            v.push(Protocol::Companion);
        }
        if pairable(Protocol::AirPlay, config) {
            v.push(Protocol::AirPlay);
        }
        if v.is_empty() && pairable(Protocol::Mrp, config) {
            v.push(Protocol::Mrp);
        }
        v
    };

    if mrp_only {
        if pairable(Protocol::Mrp, config) {
            return vec![Protocol::Mrp];
        }
        eprintln!(
            "Note: no standalone _mediaremotetv_ service (normal on tvOS 15+). \
             Pairing Companion + AirPlay so MRP runs over the AirPlay tunnel."
        );
        return routing_stack();
    }

    let mut v = routing_stack();
    if pairable(Protocol::Mrp, config) && !v.contains(&Protocol::Mrp) {
        v.push(Protocol::Mrp);
    }
    v
}

fn print_where_to_look_for_pin() {
    eprintln!("Look at the TV screen now:");
    eprintln!("  • Full-screen pairing dialog with 4 digits, or");
    eprintln!("  • Settings → Remotes and Devices → Remote App and Devices");
    eprintln!("Wake the TV if the screen was off. Keep this process running until you enter the PIN.");
}

async fn read_pin_from_stdin() -> anyhow::Result<u32> {
    eprint!("Enter PIN from TV: ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    let read = BufReader::new(tokio::io::stdin())
        .read_line(&mut line)
        .await?;
    if read == 0 {
        anyhow::bail!("no PIN entered (stdin closed)");
    }
    line.trim()
        .parse()
        .map_err(|_| anyhow::anyhow!("{line:?} is not a 4-digit PIN"))
}

async fn cmd_pair(
    host: &str,
    pin: Option<u16>,
    mrp_only: bool,
    companion_only: bool,
    storage_path: &PathBuf,
) -> anyhow::Result<()> {
    if let Some(parent) = storage_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let config = find_config(host).await?;
    let storage = open_storage(storage_path)?;

    let protocols = pair_protocols(&config, mrp_only, companion_only);
    if protocols.is_empty() {
        anyhow::bail!("no pairable Companion/AirPlay/MRP services on {host} — run `scan --host {host}`");
    }

    let mut pin_once = pin;
    for protocol in protocols {
        println!("pairing {protocol:?}…");
        let handler = pyatv::pair(&config, protocol, Arc::clone(&storage)).await?;
        let paired = async {
            print_where_to_look_for_pin();
            handler.begin().await?;
            eprintln!("Pairing session active — PIN should be visible on the TV.");
            let code = match pin_once.take() {
                Some(p) => u32::from(p),
                None => read_pin_from_stdin().await?,
            };
            handler.pin(code)?;
            handler.finish().await?;
            if !handler.has_paired() {
                anyhow::bail!("{protocol:?} pairing failed after PIN entry");
            }
            Ok::<(), anyhow::Error>(())
        }
        .await;
        handler.close().await?;
        paired?;
        println!("{protocol:?} paired; credentials in {}", storage_path.display());
    }
    Ok(())
}

async fn connect_atv(
    host: &str,
    storage_path: &PathBuf,
) -> anyhow::Result<std::sync::Arc<dyn AppleTV>> {
    let config = find_config(host).await?;
    let storage = open_storage(storage_path)?;
    pyatv::connect(&config, None, storage)
        .await
        .map_err(|e| anyhow::anyhow!("{e:?}"))
}

fn print_output_features(atv: &dyn AppleTV) {
    let features = atv.features();
    for name in [
        FeatureName::OutputDevices,
        FeatureName::SetOutputDevices,
        FeatureName::AddOutputDevices,
    ] {
        let info = features.get_feature(name);
        println!("  feature {name:?}: state={:?}", info.state);
    }
}

fn print_device_lines(devices: &[OutputDevice], name_hint: Option<&str>, prefix: &str) {
    for d in devices {
        let name = d.name.as_deref().unwrap_or("(unnamed)");
        let mark = name_hint.is_some_and(|h| name.to_ascii_lowercase().contains(&h.to_ascii_lowercase()))
            .then_some("  <-- for settings.json outputDeviceUids")
            .unwrap_or("");
        println!(
            "{prefix}{id}  {name}  vol={vol:.0}%{mark}",
            id = d.identifier,
            vol = d.volume
        );
    }
}

#[derive(Debug)]
struct OutputWatch {
    name_hint: Option<String>,
}


impl AudioListener for OutputWatch {
    fn outputdevices_update(&self, _old: &[OutputDevice], new_devices: &[OutputDevice]) {
        println!("\n[group change]");
        print_device_lines(new_devices, self.name_hint.as_deref(), "  ");
    }
}

async fn wait_for_output_devices(atv: &dyn AppleTV, wait: Duration) -> Vec<pyatv::OutputDevice> {
    let Some(audio) = atv.audio() else {
        return Vec::new();
    };
    if let Some(push) = atv.push_updater() {
        let _ = push.start(0).await;
    }
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        let devices = audio.output_devices();
        if !devices.is_empty() || tokio::time::Instant::now() >= deadline {
            return devices;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

async fn cmd_outputs(host: &str, storage_path: &PathBuf) -> anyhow::Result<()> {
    let atv = connect_atv(host, storage_path).await?;
    print_output_features(atv.as_ref());

    let Some(_audio) = atv.audio() else {
        anyhow::bail!(
            "no Audio facade (MRP tunnel likely failed). Re-pair Companion + AirPlay, then retry."
        );
    };

    let devices = wait_for_output_devices(atv.as_ref(), Duration::from_secs(5)).await;
    if devices.is_empty() {
        println!();
        println!("0 devices in the MRP **playback group** (this is not the Bluetooth scan list).");
        println!();
        println!("Capture UIDs from the PC without the remote:");
        println!("  cargo run -p atv_route_spike -- watch-outputs {host} --name AirPods");
        println!("  (open the AirPods case near the TV; auto-handoff may add them to the group)");
        println!();
        println!("Or switch TV output to buds once, then run `outputs` again.");
        return Ok(());
    }
    print_device_lines(&devices, None, "");
    Ok(())
}

async fn cmd_watch_outputs(
    host: &str,
    secs: u64,
    name_hint: Option<&str>,
    storage_path: &PathBuf,
) -> anyhow::Result<()> {
    let atv = connect_atv(host, storage_path).await?;
    print_output_features(atv.as_ref());
    let Some(audio) = atv.audio() else {
        anyhow::bail!("no MRP audio (pair Companion + AirPlay, ensure atv_mrp.json loads)");
    };

    let watch = Arc::new(OutputWatch {
        name_hint: name_hint.map(str::to_owned),
    });
    atv.add_audio_listener(&(Arc::clone(&watch) as Arc<dyn AudioListener>));
    if let Some(push) = atv.push_updater() {
        push.start(0).await?;
    }

    println!("Watching MRP output group for {secs}s…");
    if let Some(h) = name_hint {
        println!("Hint: marking names containing {h:?}");
    }
    println!("Try: open AirPods case near the TV while this runs.\n");

    let initial = audio.output_devices();
    println!("[initial]");
    if initial.is_empty() {
        println!("  (empty — waiting for TV to report a group…)");
    } else {
        print_device_lines(&initial, name_hint, "  ");
    }

    let last = Arc::new(Mutex::new(initial));
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    while tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let current = audio.output_devices();
        let changed = {
            let mut guard = last.lock().expect("watch lock");
            if *guard != current {
                *guard = current.clone();
                true
            } else {
                false
            }
        };
        if changed {
            println!("\n[poll: group changed]");
            print_device_lines(&current, name_hint, "  ");
        }
    }

    println!("\nDone. Copy non-TV identifiers into settings.json → atvHeadphoneRoute.outputDeviceUids");
    Ok(())
}

async fn cmd_route(host: &str, uids: &[String], storage_path: &PathBuf) -> anyhow::Result<()> {
    let atv = connect_atv(host, storage_path).await?;
    let Some(audio) = atv.audio() else {
        anyhow::bail!("device has no Audio capability (pair MRP?)");
    };
  audio.set_output_devices(uids).await.map_err(|e| anyhow::anyhow!("{e:?}"))?;
    println!("set_output_devices OK: {uids:?}");
    Ok(())
}