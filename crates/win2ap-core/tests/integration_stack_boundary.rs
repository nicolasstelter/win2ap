//! Constitution 012: orchestration modules must not import the wire-stack crate.
//!
//! Crate id matches `cidermill-airplay` in the workspace manifest (`cidermill_airplay`).

use std::fs;
use std::path::{Path, PathBuf};

const WIRE_CRATE: &str = "cidermill_airplay";

const ORCHESTRATION_PATHS: &[&str] = &[
    "session.rs",
    "sender.rs",
    "receive/service.rs",
    "receive/mod.rs",
    "discovery.rs",
    "profile.rs",
    "calibration.rs",
    "stability.rs",
    "health.rs",
    "health_supervisor.rs",
    "network_stats.rs",
    "stream_metrics.rs",
    "speaker.rs",
    "settings.rs",
    "capture_hub.rs",
    "firewall.rs",
    "updater/mod.rs",
    "paths.rs",
    "audio/capture.rs",
    "audio/devices.rs",
    "audio/default_device.rs",
    "audio/mute.rs",
    "audio/render_playback.rs",
    "audio/playout.rs",
    "audio/virtual_output.rs",
    "audio/resample.rs",
    "audio/mod.rs",
];

fn core_src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn wire_import_violations(contents: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    for (idx, line) in contents.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        if trimmed.contains(&format!("use {WIRE_CRATE}")) {
            lines.push(idx + 1);
            continue;
        }
        if trimmed.contains(&format!("extern crate {WIRE_CRATE}")) {
            lines.push(idx + 1);
        }
    }
    lines
}

#[test]
fn orchestration_modules_do_not_import_wire_stack() {
    let root = core_src_root();
    let mut violations = Vec::new();
    for rel in ORCHESTRATION_PATHS {
        let path = root.join(rel);
        if !path.is_file() {
            violations.push(format!("missing orchestration file: {}", path.display()));
            continue;
        }
        let contents = fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!("read {}: {e}", path.display());
        });
        let bad = wire_import_violations(&contents);
        if !bad.is_empty() {
            violations.push(format!(
                "{}: wire crate on line(s) {:?}",
                path.display(),
                bad
            ));
        }
    }
    assert!(
        violations.is_empty(),
        "integration stack boundary violations:\n{}",
        violations.join("\n")
    );
}
