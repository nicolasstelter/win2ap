//! Manual AirPlay 2 spike — pair and open a media session on a receiver.
//!
//! Usage:
//!   cargo run -p ap2_spike -- <host> [--port 7000] [--pin 1234]
//!
//! For a full PCM stream test, use `win2ap stream <host>` after pairing here.

use cidermill_airplay::client::PinKind;
use cidermill_airplay::pairing::HapCredentials;
use cidermill_airplay::{Auth, ControlChannel, OsRng};
use win2ap_core::paths::AppPaths;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let mut args = std::env::args().skip(1);
    let host = args.next().ok_or_else(|| anyhow::anyhow!("host required"))?;
    let mut port: u16 = 7000;
    let mut pin: Option<String> = None;
    let mut rest: Vec<String> = args.collect();
    while let Some(a) = rest.first() {
        if a == "--port" {
            rest.remove(0);
            port = rest.remove(0).parse()?;
        } else if a == "--pin" {
            rest.remove(0);
            pin = Some(rest.remove(0));
        } else {
            break;
        }
    }

    let mut channel = ControlChannel::builder(&host)
        .port(port)
        .connect()
        .map_err(|e| anyhow::anyhow!("connect: {e}"))?;

    if let Some(creds) = load_pairing(&host, port) {
        channel.authenticate(Auth::Stored(&creds), &mut OsRng)?;
        println!("Using saved pairing.");
    } else if let Some(code) = pin {
        let cred = channel.show_and_pair_hap(&code, &mut OsRng)?;
        save_pairing(&host, port, &cred)?;
        println!("Paired with supplied PIN.");
    } else {
        channel.show_pin(PinKind::Hap)?;
        println!("Enter PIN shown on TV:");
        let mut buf = String::new();
        std::io::stdin().read_line(&mut buf)?;
        let cred = channel.pair_hap(buf.trim(), &mut OsRng)?;
        save_pairing(&host, port, &cred)?;
        println!("Paired.");
    }

    let _session = channel.start_media_session()?;
    println!(
        "Spike OK: pairing + media session on {host}:{port}. \
         Pairing file: {}",
        AppPaths::pairing_file(&host, port).display()
    );
    println!("Next: cargo run -p win2ap -- stream {host} --port {port}");
    Ok(())
}

fn load_pairing(host: &str, port: u16) -> Option<HapCredentials> {
    let path = AppPaths::pairing_file(host, port);
    let text = std::fs::read_to_string(path).ok()?;
    #[derive(serde::Deserialize)]
    struct Stored {
        credentials: String,
    }
    let stored: Stored = serde_json::from_str(&text).ok()?;
    HapCredentials::parse(&stored.credentials).ok()
}

fn save_pairing(host: &str, port: u16, cred: &HapCredentials) -> anyhow::Result<()> {
    let path = AppPaths::pairing_file(host, port);
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let j = serde_json::json!({ "credentials": cred.to_storage_string() });
    std::fs::write(path, serde_json::to_string_pretty(&j)?)?;
    Ok(())
}