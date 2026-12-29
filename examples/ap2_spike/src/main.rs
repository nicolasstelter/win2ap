//! Manual AirPlay 2 spike — pair and open a media session on a receiver.
//!
//! Usage:
//!   cargo run -p ap2_spike -- <host> [--port 7000] [--pin 1234]

use cidermill_airplay::client::PinKind;
use cidermill_airplay::pairing::HapCredentials;
use cidermill_airplay::{Auth, ControlChannel, OsRng};
use win2ap_core::paths::AppPaths;
use win2ap_core::{load_credentials, parse_stored_credentials, save_credentials};

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let mut args = std::env::args().skip(1);
    let host = args
        .next()
        .ok_or_else(|| anyhow::anyhow!("host required"))?;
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

    let wire_creds: HapCredentials = if let Some(stored) = load_credentials(&host, port) {
        HapCredentials::parse(&stored.storage)?
    } else if let Some(code) = pin {
        let cred = channel.show_and_pair_hap(&code, &mut OsRng)?;
        save_credentials(
            &host,
            port,
            &parse_stored_credentials(&cred.to_storage_string())?,
        )?;
        println!("Paired with supplied PIN.");
        cred
    } else {
        channel.show_pin(PinKind::Hap)?;
        println!("Enter PIN shown on TV:");
        let mut buf = String::new();
        std::io::stdin().read_line(&mut buf)?;
        let cred = channel.pair_hap(buf.trim(), &mut OsRng)?;
        save_credentials(
            &host,
            port,
            &parse_stored_credentials(&cred.to_storage_string())?,
        )?;
        println!("Paired.");
        cred
    };

    channel.authenticate(Auth::Stored(&wire_creds), &mut OsRng)?;
    println!("Pair-verified (encrypted control channel).");

    let _session = channel.start_media_session()?;
    println!(
        "Spike OK: pairing + media session on {host}:{port}. \
         Pairing file: {}",
        AppPaths::pairing_file(&host, port).display()
    );
    println!("Next: cargo run -p win2ap -- stream {host} --port {port}");
    Ok(())
}
