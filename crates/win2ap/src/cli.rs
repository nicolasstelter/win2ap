use std::collections::HashMap;
use std::sync::Arc;
use win2ap_core::firewall::{
    launch_firewall_for_receive, launch_firewall_for_receiver, receive_has_inbound_rule,
};
use win2ap_core::profile::{StreamProfileOverrides, StreamingProfileResolver};
use win2ap_core::session::{
    discover_receivers, test_connection, StreamPhase, StreamSession, StreamTarget,
};
use win2ap_core::settings::AppSettings;
use win2ap_core::speaker_id;
use win2ap_core::{receive_is_active, ReceiveService};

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
                        println!(
                            "  [{}:{}] {}  (txt: {} records)",
                            r.host,
                            r.port,
                            r.name,
                            r.txt.len()
                        );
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
        "stream" => stream_cmd(&args[1..]),
        "firewall" => firewall_cmd(&args[1..]),
        "receive" => receive_cmd(&args[1..]),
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

fn stream_cmd(args: &[String]) -> i32 {
    if args.first().map(|s| s.as_str()) == Some("--pick") {
        let rt = tokio::runtime::Runtime::new().unwrap();
        return rt.block_on(pick_and_stream(&args[1..]));
    }
    stream_with_args(args)
}

fn stream_with_args(args: &[String]) -> i32 {
    let Some(opts) = parse_stream_args(args) else {
        return usage();
    };
    if opts.targets.is_empty() {
        return usage();
    }

    let settings = AppSettings::load();
    let session = Arc::new(StreamSession::new());
    let sub = session.subscribe_logs();
    let session_pin = Arc::clone(&session);
    std::thread::spawn(move || {
        while let Ok(line) = sub.recv() {
            println!("{line}");
            if line.contains("NEED_PIN") {
                match read_cli_pin() {
                    Some(pin) => {
                        if session_pin.submit_pin(pin.clone()).is_err() {
                            let speaker = line
                                .strip_prefix('[')
                                .and_then(|rest| rest.split_once(']'))
                                .map(|(name, _)| name.to_string());
                            if let Some(name) = speaker {
                                let settings = AppSettings::load();
                                if let Some(id) = settings
                                    .speakers
                                    .iter()
                                    .find(|r| r.display_name == name)
                                    .map(|r| r.id.clone())
                                {
                                    let _ = session_pin.submit_pin_for_speaker(&id, pin);
                                }
                            }
                        }
                    }
                    None => {
                        let _ = session_pin.stop();
                    }
                }
            }
        }
    });

    for t in &opts.targets {
        println!(
            "Streaming to {}:{} ({}) — AirPlay 2 + pairing.",
            t.host, t.port, t.name
        );
    }
    println!(
        "If you hear nothing on the TV, use the tray menu: No sound on TV? Allow in Windows Firewall…"
    );

    let use_virtual_output = settings.use_virtual_output;
    let mute_local = settings.mute_local_speakers;
    let mut pins = HashMap::new();
    let mut targets = Vec::new();
    for t in &opts.targets {
        let id = speaker_id(&t.host, t.port);
        if let Some(p) = &t.pin {
            pins.insert(id.clone(), p.clone());
        }
        let profile = settings
            .speakers
            .iter()
            .find(|r| r.id == id)
            .map(|r| settings.profile_for_speaker(r))
            .unwrap_or_else(|| {
                StreamingProfileResolver::resolve(&settings, opts.overrides.as_ref())
            });
        println!("{}", profile.summary_line());
        targets.push(StreamTarget {
            speaker_id: id,
            host: t.host.clone(),
            port: t.port,
            name: t.name.clone(),
            profile,
        });
    }

    let start_result = if targets.len() == 1 {
        let t = &targets[0];
        session.start(
            t.host.clone(),
            t.port,
            pins.remove(&t.speaker_id),
            t.name.clone(),
            mute_local,
            use_virtual_output,
            settings.render_device_id.clone(),
            &settings,
            opts.overrides,
            None,
        )
    } else {
        session.start_multi(
            targets,
            pins,
            mute_local,
            use_virtual_output,
            settings.render_device_id.clone(),
            &settings,
            None,
        )
    };
    if let Err(e) = start_result {
        eprintln!("{e:#}");
        return 1;
    }

    // Keep the process alive until the session ends (Windows GUI builds often miss ctrl_c).
    let session_arc = Arc::clone(&session);
    while matches!(
        session_arc.phase(),
        StreamPhase::Pairing | StreamPhase::Streaming
    ) {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    println!("Stream ended.");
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
    stream_with_args(&args)
}

pub(crate) struct StreamTargetOpts {
    pub host: String,
    pub port: u16,
    pub pin: Option<String>,
    pub name: String,
}

pub(crate) struct StreamOpts {
    pub targets: Vec<StreamTargetOpts>,
    pub overrides: Option<StreamProfileOverrides>,
}

fn parse_stream_args(args: &[String]) -> Option<StreamOpts> {
    let mut opts = StreamOpts {
        targets: Vec::new(),
        overrides: None,
    };
    let mut delay: Option<i32> = None;
    let mut quality: Option<String> = None;
    let mut pending_port = 7000u16;
    let mut pending_name: Option<String> = None;
    let mut pending_pin: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" if i + 1 < args.len() => {
                let port: u16 = args[i + 1].parse().ok()?;
                if let Some(last) = opts.targets.last_mut() {
                    last.port = port;
                } else {
                    pending_port = port;
                }
                i += 2;
            }
            "--pin" if i + 1 < args.len() => {
                let pin = args[i + 1].clone();
                if let Some(last) = opts.targets.last_mut() {
                    last.pin = Some(pin);
                } else {
                    pending_pin = Some(pin);
                }
                i += 2;
            }
            "--name" if i + 1 < args.len() => {
                let name = args[i + 1].clone();
                if let Some(last) = opts.targets.last_mut() {
                    last.name = name;
                } else {
                    pending_name = Some(name);
                }
                i += 2;
            }
            "--receiver" if i + 1 < args.len() => {
                let host = args[i + 1].clone();
                let name = pending_name.take().unwrap_or_else(|| host.clone());
                opts.targets.push(StreamTargetOpts {
                    host,
                    port: pending_port,
                    pin: pending_pin.take(),
                    name,
                });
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
                let host = a.to_string();
                let name = pending_name.take().unwrap_or_else(|| host.clone());
                opts.targets.push(StreamTargetOpts {
                    host,
                    port: pending_port,
                    pin: pending_pin.take(),
                    name,
                });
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

fn receive_cmd(args: &[String]) -> i32 {
    if args.first().map(|s| s.as_str()) == Some("--status") {
        let svc = ReceiveService::new();
        let st = svc.status();
        if receive_is_active() {
            println!("Receiving as \"{}\" on port {}", st.display_name, st.port);
        } else {
            println!("Receive mode: off");
        }
        return 0;
    }
    if args.first().map(|s| s.as_str()) == Some("--stop") {
        ReceiveService::new().stop();
        println!("Receive mode stopped.");
        return 0;
    }
    let settings = AppSettings::load();
    let svc = ReceiveService::new();
    match svc.try_start_when_outbound_idle(&settings, false) {
        Ok(()) => {
            if !receive_has_inbound_rule() {
                let _ = launch_firewall_for_receive();
                println!(
                    "Tip: approve the firewall prompt if Windows shows one (Private network)."
                );
            }
            let st = svc.status();
            println!(
                "Receiving as \"{}\" on port {}. Press Ctrl+C to stop. Pairing PIN may appear in stream.log.",
                st.display_name, st.port
            );
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
        Err(e) => {
            eprintln!("{e:#}");
            1
        }
    }
}

fn firewall_cmd(args: &[String]) -> i32 {
    if args.first().map(|s| s.as_str()) == Some("receive") {
        return match launch_firewall_for_receive() {
            Ok(()) => {
                println!("Receive firewall setup launched (UAC). Approve the prompt if shown.");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }
    let Some(host) = args.first() else {
        return usage();
    };
    match launch_firewall_for_receiver(host) {
        Ok(()) => {
            println!("Firewall setup launched (UAC). Approve the prompt if shown.");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn read_cli_pin() -> Option<String> {
    use std::io::{self, Write};
    loop {
        print!("Enter the 4-digit code shown on the Apple TV (empty to cancel): ");
        let _ = io::stdout().flush();
        let mut buf = String::new();
        if io::stdin().read_line(&mut buf).is_err() {
            return None;
        }
        let pin = buf.trim().to_string();
        if pin.is_empty() {
            return None;
        }
        if pin.len() == 4 && pin.chars().all(|c| c.is_ascii_digit()) {
            return Some(pin);
        }
        eprintln!("PIN must be 4 digits.");
    }
}

fn usage() -> i32 {
    println!(
        r"win2ap — stream Windows system audio to AirPlay receivers (Apple TV, HomePod, …)

Usage:
  win2ap                     Open system tray (default)
  win2ap tray                Open system tray
  win2ap discover            Scan the LAN for AirPlay audio receivers
  win2ap test <host> [--port N]   Test TCP connection
  win2ap stream <host> [host2 ...] [--receiver HOST ...] [--port N] [--pin CODE] [--name LABEL] [--delay-ms MS] [--quality PRESET]
  win2ap stream --pick         Discover, pick a receiver, then stream
  win2ap firewall <host>       Allow inbound UDP from TV/speaker (outbound stream)
  win2ap firewall receive      Allow inbound connections for iPhone → PC receive mode
  win2ap receive [--status|--stop]  Receive AirPlay audio from iPhone (blocks until Ctrl+C)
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
        assert_eq!(o.targets.len(), 1);
        assert_eq!(o.targets[0].host, "192.168.1.10");
        assert_eq!(o.targets[0].port, 7000);
        assert!(o.targets[0].pin.is_none());
        assert_eq!(o.targets[0].name, "192.168.1.10");
        assert!(o.overrides.is_none());
    }

    #[test]
    fn port_pin_name_flags() {
        let o = parse_stream_args(&args(&[
            "tv.local", "--port", "5000", "--pin", "1234", "--name", "Office",
        ]))
        .expect("parse");
        assert_eq!(o.targets[0].host, "tv.local");
        assert_eq!(o.targets[0].port, 5000);
        assert_eq!(o.targets[0].pin.as_deref(), Some("1234"));
        assert_eq!(o.targets[0].name, "Office");
    }

    #[test]
    fn multiple_hosts_and_receivers() {
        let o = parse_stream_args(&args(&[
            "10.0.0.1",
            "--receiver",
            "10.0.0.2",
            "--port",
            "7001",
        ]))
        .expect("parse");
        assert_eq!(o.targets.len(), 2);
        assert_eq!(o.targets[1].port, 7001);
    }

    #[test]
    fn delay_and_quality_populate_overrides() {
        let o = parse_stream_args(&args(&["h", "--delay-ms", "120", "--quality", "fidelity"]))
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
