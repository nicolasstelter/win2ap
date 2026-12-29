use std::path::{Path, PathBuf};
use std::process::Command;

use crate::paths::AppPaths;

pub const LEGACY_RULE_NAME: &str = "win2ap-AirPlay-inbound-UDP";
/// Inbound application rule for receive mode (iPhone → PC).
pub const RECEIVE_RULE_NAME: &str = "win2ap-AirPlay-Receive";
const RULE_PREFIX: &str = "win2ap-AirPlay-";

/// Display name for the inbound UDP rule scoped to one receiver (matches `setup-firewall.ps1`).
pub fn rule_display_name(host: &str) -> String {
    format!("{RULE_PREFIX}{host}")
}

pub fn request_firewall_rule(script: &Path, host: &str) -> std::io::Result<()> {
    request_firewall_rule_for_host(script, host)
}

pub fn request_firewall_rule_for_host(script: &Path, host: &str) -> std::io::Result<()> {
    let rule = rule_display_name(host);
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script.to_string_lossy(),
            "-ReceiverAddress",
            host,
            "-RuleName",
            &rule,
        ])
        .spawn()?;
    Ok(())
}

/// True when `Get-NetFirewallRule` finds a per-host win2ap rule. Errors/timeouts return false (offer help again).
pub fn receiver_has_inbound_rule(host: &str) -> bool {
    let name = rule_display_name(host);
    let ps_name = name.replace('\'', "''");
    let cmd = format!(
        "if (Get-NetFirewallRule -DisplayName '{ps_name}' -ErrorAction SilentlyContinue) {{ exit 0 }} else {{ exit 1 }}"
    );
    let Ok(status) = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &cmd,
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
    else {
        return false;
    };
    status.success()
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn resolve_firewall_script() -> PathBuf {
    AppPaths::firewall_script(&exe_dir())
}

/// Spawns the setup script for `host`. Returns an error when the script path is missing or spawn fails.
pub fn launch_firewall_for_receiver(host: &str) -> Result<(), String> {
    let script = resolve_firewall_script();
    if !script.is_file() {
        return Err(format!("Firewall script not found: {}", script.display()));
    }
    request_firewall_rule_for_host(&script, host).map_err(|e| e.to_string())
}

fn receive_firewall_script() -> PathBuf {
    let exe_dir = exe_dir();
    let beside = exe_dir.join("scripts").join("setup-firewall-receive.ps1");
    if beside.is_file() {
        return beside;
    }
    exe_dir
        .join("..")
        .join("..")
        .join("..")
        .join("scripts")
        .join("setup-firewall-receive.ps1")
}

pub fn receive_has_inbound_rule() -> bool {
    firewall_rule_exists(RECEIVE_RULE_NAME)
}

fn firewall_rule_exists(name: &str) -> bool {
    let ps_name = name.replace('\'', "''");
    let cmd = format!(
        "if (Get-NetFirewallRule -DisplayName '{ps_name}' -ErrorAction SilentlyContinue) {{ exit 0 }} else {{ exit 1 }}"
    );
    let Ok(status) = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &cmd,
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
    else {
        return false;
    };
    status.success()
}

/// Spawns elevated receive-mode firewall setup (application rule, Private profile).
pub fn launch_firewall_for_receive() -> Result<(), String> {
    let script = receive_firewall_script();
    if !script.is_file() {
        return Err(format!(
            "Receive firewall script not found: {}",
            script.display()
        ));
    }
    let exe = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .into_owned();
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script.to_string_lossy(),
            "-ExePath",
            &exe,
        ])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_display_name_uses_host() {
        assert_eq!(
            rule_display_name("192.168.1.10"),
            "win2ap-AirPlay-192.168.1.10"
        );
    }

    #[test]
    fn rule_display_name_legacy_differs() {
        assert_ne!(
            rule_display_name("10.0.0.1").as_str(),
            LEGACY_RULE_NAME
        );
    }

    #[test]
    fn receive_rule_name_constant() {
        assert_eq!(RECEIVE_RULE_NAME, "win2ap-AirPlay-Receive");
    }
}