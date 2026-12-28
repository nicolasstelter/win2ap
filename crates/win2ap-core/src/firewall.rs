use std::path::Path;
use std::process::Command;

pub fn request_firewall_rule(script: &Path, host: &str) -> std::io::Result<()> {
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
        ])
        .spawn()?;
    Ok(())
}