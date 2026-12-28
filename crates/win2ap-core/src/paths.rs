use std::path::PathBuf;

pub struct AppPaths;

impl AppPaths {
    /// When `WIN2AP_DATA_DIR` is set, use that directory instead of `%LOCALAPPDATA%/win2ap`.
    pub fn data_dir() -> PathBuf {
        if let Ok(override_dir) = std::env::var("WIN2AP_DATA_DIR") {
            if !override_dir.is_empty() {
                return PathBuf::from(override_dir);
            }
        }
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("win2ap")
    }

    pub fn settings_file() -> PathBuf {
        Self::data_dir().join("settings.json")
    }

    pub fn log_file() -> PathBuf {
        Self::data_dir().join("stream.log")
    }

    pub fn pairings_dir() -> PathBuf {
        Self::data_dir().join("pairings")
    }

    pub fn pairing_file(host: &str, port: u16) -> PathBuf {
        let safe = format!("{host}_{port}")
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>();
        Self::pairings_dir().join(format!("{safe}.json"))
    }

    pub fn firewall_script(exe_dir: &std::path::Path) -> PathBuf {
        let beside = exe_dir.join("scripts").join("setup-firewall.ps1");
        if beside.is_file() {
            return beside;
        }
        exe_dir
            .join("..")
            .join("..")
            .join("..")
            .join("scripts")
            .join("setup-firewall.ps1")
    }
}