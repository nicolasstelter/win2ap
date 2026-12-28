use std::path::PathBuf;
use std::sync::Arc;
use win2ap_core::firewall::request_firewall_rule;
use win2ap_core::paths::AppPaths;
use win2ap_core::profile::{StreamProfileOverrides, StreamingProfileResolver};
use win2ap_core::session::{discover_receivers, test_connection, StreamSession};
use win2ap_core::settings::AppSettings;

pub fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        return usage();
    }
    match args[0].to_lowercase().as_str() {
        "tray" => {
            crate::win32::app_id::set_app_user_model_id();
            if !crate::win32::single_instance::try_acquire() {
                return 0;
            }
            match crate::tray::run_tray() {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e:#}");
                    1
                }
            }
        }
        "discover" | "scan" => {
            let rt = tokio::runtime::Runtime::new().unwrap();
            match rt.block_on(discover_receivers()) {
                Ok(list) if list.is_empty() => {
                    println!("No receivers found.");
                    1
                }
                Ok(list) => {
                    println!("Found {} receiver(s):", list.len());
                    for r in list {
                        println!("  [{}:{}] {}  (txt: {} records)", r.host, r.port, r.name, r.txt.len());
                    }
                    0
                }
                Err(e) => {
                    eprintln!("{e:#}");
                    1
                }
            }
        }
        "test" => test_cmd(args),
        "stream" => {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(stream_cmd(&args[1..]))
        }
        "firewall" => firewall_cmd(args.get(1)),
        "settings" => {
            crate::win32::app_id::set_app_user_model_id();
            crate::ui::settings::run_main(&args[1..])
        }
        "help" | "-h" | "--help" => usage(),
        _ => {
            eprintln!("Unknown command: {}", args[0]);
            usage()
        }
    }
}

async fn stream_cmd(args: &[String]) -> i32 {
    if args.first().map(|s| s.as_str()) == Some("--pick") {
        return pick_and_stream(&args[1..]).await;
    }
    stream_with_args(args).await
}

async fn stream_with_args(args: &[String]) -> i32 {
    let Some(opts) = parse_stream_args(args) else {
        return usage();
    };
    let Some(host) = opts.host else {
        return usage();
    };

    let settings = AppSettings::load();
    let profile = StreamingProfileResolver::resolve(&settings, opts.overrides.as_ref());
    let session = Arc::new(StreamSession::new());
    let sub = session.subscribe_logs();
    std::thread::spawn(move || {
        while let Ok(line) = sub.recv() {
            println!("{line}");
        }
    });

    println!("Streaming to {host}:{} (AirPlay 2 + pairing).", opts.port);
    println!("{}", profile.summary_line());
    println!("If you hear nothing on the TV, run: win2ap firewall {host}");

    if let Err(e) = session.start(
        host.clone(),
        opts.port,
        opts.pin,
        opts.name,
        false,
        false,
        None,
        &settings,
        opts.overrides,
        None,
    ) {
        eprintln!("{e:#}");
        return 1;
    }

    tokio::signal::ctrl_c().await.ok();
    println!("Stopping…");
    let _ = session.stop();
    0
}

async fn pick_and_stream(rest: &[String]) -> i32 {
    let receivers = match discover_receivers().await {
        Ok(r) if r.is_empty() => {
            println!("No receivers found.");
            return 1;
        }
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e:#}");
            return 1;
        }
    };
    println!("Pick a receiver:");
    for (i, r) in receivers.iter().enumerate() {
        println!("  {}. {}", i + 1, r.display());
    }
    use std::io::{self, Write};
    print!("Enter number: ");
    let _ = io::stdout().flush();
    let mut buf = String::new();
    if io::stdin().read_line(&mut buf).is_err() {
        return 1;
    }
    let pick: usize = match buf.trim().parse() {
        Ok(n) if n >= 1 && n <= receivers.len() => n,
        _ => {
            println!("Invalid choice.");
            return 1;
        }
    };
    let r = &receivers[pick - 1];
    let mut args = vec![
        r.host.clone(),
        "--port".into(),
        r.port.to_string(),
        "--name".into(),
        r.name.clone(),
    ];
    args.extend_from_slice(rest);
    stream_with_args(&args).await
}

pub(crate) struct StreamOpts {
    host: Option<String>,
    port: u16,
    pin: Option<String>,
    name: String,
    overrides: Option<StreamProfileOverrides>,
}

pub(crate) fn parse_stream_args(args: &[String]) -> Option<StreamOpts> {
    let mut opts = StreamOpts {
        host: None,
        port: 7000,
        pin: None,
        name: "win2ap".into(),
        overrides: None,
    };
    let mut delay: Option<i32> = None;
    let mut quality: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" if i + 1 < args.len() => {
                opts.port = args[i + 1].parse().ok()?;
                i += 2;
            }
            "--pin" if i + 1 < args.len() => {
                opts.pin = Some(args[i + 1].clone());
                i += 2;
            }
            "--name" if i + 1 < args.len() => {
                opts.name = args[i + 1].clone();
                i += 2;
            }
            "--delay-ms" if i + 1 < args.len() => {
                delay = args[i + 1].parse().ok();
                i += 2;
            }
            "--quality" if i + 1 < args.len() => {
                quality = Some(args[i + 1].clone());
                i += 2;
            }
            a if !a.starts_with('-') => {
                opts.host = Some(a.to_string());
                i += 1;
            }
            _ => {
                eprintln!("Unknown or incomplete flag: {}", args[i]);
                return None;
            }
        }
    }
    if let Some(d) = delay {
        if !StreamingProfileResolver::is_valid_delay(d) {
            eprintln!(
                "--delay-ms must be between {} and {}.",
                StreamingProfileResolver::MIN_DELAY_MS,
                StreamingProfileResolver::MAX_DELAY_MS
            );
            return None;
        }
    }
    if let Some(ref q) = quality {
        if !StreamingProfileResolver::is_valid_preset(q) {
            eprintln!("--quality must be balanced, fidelity, or stable.");
            return None;
        }
    }
    if delay.is_some() || quality.is_some() {
        opts.overrides = Some(StreamProfileOverrides {
            delay_ms: delay,
            quality_preset: quality,
        });
    }
    Some(opts)
}

fn test_cmd(args: &[String]) -> i32 {
    if args.len() < 2 {
        return usage();
    }
    let mut port = 5000u16;
    if args.len() >= 4 && args[2] == "--port" {
        port = args[3].parse().unwrap_or(5000);
    } else if args.len() >= 3 {
        port = args[2].parse().unwrap_or(5000);
    }
    let host = &args[1];
    println!("Testing connection to {host}:{port}…");
    match test_connection(host, port) {
        Ok(true) => {
            println!("OK — TCP connected.");
            0
        }
        Ok(false) => {
            println!("FAIL — could not connect.");
            1
        }
        Err(e) => {
            println!("FAIL — {e:#}");
            1
        }
    }
}

fn firewall_cmd(host: Option<&String>) -> i32 {
    let Some(host) = host else {
        return usage();
    };
    let script = firewall_script_path();
    if !script.is_file() {
        eprintln!("Firewall script not found: {}", script.display());
        return 1;
    }
    if let Err(e) = request_firewall_rule(&script, host) {
        eprintln!("{e:#}");
        return 1;
    }
    println!("Firewall setup launched (UAC). Approve the prompt if shown.");
    0
}

fn firewall_script_path() -> PathBuf {
    let exe = std::env::current_exe().ok();
    let dir = exe
        .as_ref()
        .and_then(|p| p.parent())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    AppPaths::firewall_script(&dir)
}

fn usage() -> i32 {
    println!(
        r"win2ap — stream Windows system audio to AirPlay receivers (Apple TV, HomePod, …)

Usage:
  win2ap                     Open system tray (default)
  win2ap tray                Open system tray
  win2ap discover            Scan the LAN for AirPlay audio receivers
  win2ap test <host> [--port N]   Test TCP connection
  win2ap stream <host> [--port N] [--pin CODE] [--name LABEL] [--delay-ms MS] [--quality PRESET]
  win2ap stream --pick         Discover, pick a receiver, then stream
  win2ap firewall <host>       Add inbound UDP firewall rule for receiver
  win2ap settings              Open settings window (also launched from tray)

Notes:
  • Install VB-Audio Virtual Cable for virtual-output mode (tray settings).
  • Settings: %LOCALAPPDATA%\win2ap\settings.json
  • Logs: %LOCALAPPDATA%\win2ap\stream.log
  • After upgrading from C#/Node builds, re-pair receivers once.
"
    );
    1
}

#[cfg(test)]
mod parse_stream_args_tests {
    use super::parse_stream_args;
    use win2ap_core::profile::{StreamProfileOverrides, StreamingProfileResolver};

    fn args(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn host_positional_and_defaults() {
        let o = parse_stream_args(&args(&["192.168.1.10"])).expect("parse");
        assert_eq!(o.host.as_deref(), Some("192.168.1.10"));
        assert_eq!(o.port, 7000);
        assert!(o.pin.is_none());
        assert_eq!(o.name, "win2ap");
        assert!(o.overrides.is_none());
    }

    #[test]
    fn port_pin_name_flags() {
        let o = parse_stream_args(&args(&[
            "tv.local",
            "--port",
            "5000",
            "--pin",
            "1234",
            "--name",
            "Office",
        ]))
        .expect("parse");
        assert_eq!(o.host.as_deref(), Some("tv.local"));
        assert_eq!(o.port, 5000);
        assert_eq!(o.pin.as_deref(), Some("1234"));
        assert_eq!(o.name, "Office");
    }

    #[test]
    fn delay_and_quality_populate_overrides() {
        let o = parse_stream_args(&args(&[
            "h",
            "--delay-ms",
            "120",
            "--quality",
            "fidelity",
        ]))
        .expect("parse");
        let ov = o.overrides.expect("overrides");
        assert_eq!(ov.delay_ms, Some(120));
        assert_eq!(ov.quality_preset.as_deref(), Some("fidelity"));
    }

    #[test]
    fn delay_ms_valid_boundaries() {
        let min = StreamingProfileResolver::MIN_DELAY_MS;
        let max = StreamingProfileResolver::MAX_DELAY_MS;
        assert!(parse_stream_args(&args(&["h", "--delay-ms", &min.to_string()])).is_some());
        assert!(parse_stream_args(&args(&["h", "--delay-ms", &max.to_string()])).is_some());
    }

    #[test]
    fn delay_ms_invalid_out_of_range() {
        let below = (StreamingProfileResolver::MIN_DELAY_MS - 1).to_string();
        let above = (StreamingProfileResolver::MAX_DELAY_MS + 1).to_string();
        assert!(parse_stream_args(&args(&["h", "--delay-ms", &below])).is_none());
        assert!(parse_stream_args(&args(&["h", "--delay-ms", &above])).is_none());
    }

    #[test]
    fn quality_invalid_preset() {
        assert!(parse_stream_args(&args(&["h", "--quality", "turbo"])).is_none());
    }

    #[test]
    fn quality_valid_presets() {
        for p in ["balanced", "fidelity", "stable", "Balanced"] {
            let o = parse_stream_args(&args(&["h", "--quality", p])).expect("parse");
            let ov = o.overrides.expect("overrides");
            assert_eq!(ov.quality_preset.as_deref(), Some(p));
        }
    }

    #[test]
    fn unknown_flag_returns_none() {
        assert!(parse_stream_args(&args(&["h", "--bogus"])).is_none());
    }

    #[test]
    fn incomplete_flag_returns_none() {
        assert!(parse_stream_args(&args(&["h", "--port"])).is_none());
    }

    #[test]
    fn invalid_port_returns_none() {
        assert!(parse_stream_args(&args(&["h", "--port", "nope"])).is_none());
    }

    #[test]
    fn delay_only_sets_overrides_without_quality() {
        let o = parse_stream_args(&args(&["h", "--delay-ms", "80"])).expect("parse");
        let ov = o.overrides.expect("overrides");
        assert_eq!(ov.delay_ms, Some(80));
        assert!(ov.quality_preset.is_none());
    }

    #[test]
    fn quality_only_sets_overrides_without_delay() {
        let o = parse_stream_args(&args(&["h", "--quality", "stable"])).expect("parse");
        let ov = o.overrides.expect("overrides");
        assert!(ov.delay_ms.is_none());
        assert_eq!(ov.quality_preset.as_deref(), Some("stable"));
    }

    #[test]
    fn overrides_type_matches_stream_profile_overrides() {
        let o = parse_stream_args(&args(&["h", "--delay-ms", "100", "--quality", "balanced"]))
            .expect("parse");
        let ov: StreamProfileOverrides = o.overrides.unwrap();
        assert_eq!(ov.delay_ms, Some(100));
        assert_eq!(ov.quality_preset.as_deref(), Some("balanced"));
    }
}