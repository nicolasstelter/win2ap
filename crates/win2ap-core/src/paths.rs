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

    pub fn receive_identity_file() -> PathBuf {
        Self::data_dir().join("receive_identity.json")
    }

    pub fn receive_controllers_file() -> PathBuf {
        Self::data_dir().join("receive_controllers.json")
    }

    /// pyatv-compatible JSON store for Apple TV MRP / Companion credentials (013).
    pub fn atv_mrp_storage_file() -> PathBuf {
        Self::data_dir().join("atv_mrp.json")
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

    pub fn firewall_receive_script(exe_dir: &std::path::Path) -> PathBuf {
        Self::resolve_firewall_script(exe_dir, "setup-firewall-receive.ps1")
    }

    pub fn firewall_script(exe_dir: &std::path::Path) -> PathBuf {
        Self::resolve_firewall_script(exe_dir, "setup-firewall.ps1")
    }

    /// Installed layout: `{exe_dir}/scripts/<name>`. Dev builds walk up from the exe (e.g.
    /// `target/debug` or `target/debug/deps`) until `scripts/<name>` exists.
    fn resolve_firewall_script(exe_dir: &std::path::Path, script_name: &str) -> PathBuf {
        let beside = exe_dir.join("scripts").join(script_name);
        if beside.is_file() {
            return beside;
        }
        let mut dir = exe_dir.to_path_buf();
        for _ in 0..8 {
            let candidate = dir.join("scripts").join(script_name);
            if candidate.is_file() {
                return candidate;
            }
            if !dir.pop() {
                break;
            }
        }
        beside
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_file_sanitizes_host() {
        let p = AppPaths::pairing_file("192.168.1.1", 7000);
        assert!(p.ends_with("192.168.1.1_7000.json"));
        assert!(p.components().any(|c| c.as_os_str() == "pairings"));

        let hostile = AppPaths::pairing_file("evil host:7000/../x", 1234);
        let file = hostile.file_name().unwrap().to_string_lossy().into_owned();
        assert!(!file.contains(' '));
        assert!(!file.contains(':'));
        assert!(file.ends_with(".json"));
        assert!(file.contains("1234"));

        let symbols = AppPaths::pairing_file("a@b#c$d%", 80);
        let sym_name = symbols.file_name().unwrap().to_string_lossy();
        assert_eq!(sym_name, "a_b_c_d__80.json");
    }
}
