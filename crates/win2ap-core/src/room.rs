use serde::{Deserialize, Serialize};

pub const DEFAULT_MAX_CONCURRENT_ROOMS: usize = 8;
pub const ROOM_MAX_RECONNECT_ATTEMPTS: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoomPrefs {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub selected: bool,
    #[serde(default = "default_volume")]
    pub volume_percent: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality_preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback_delay_ms: Option<i32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_connected_at: Option<String>,
}

fn default_volume() -> u8 {
    50
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl RoomPrefs {
    pub fn new(id: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            selected: false,
            volume_percent: default_volume(),
            quality_preset: None,
            playback_delay_ms: None,
            hidden: false,
            last_connected_at: None,
        }
    }
}

pub fn room_id(host: &str, port: u16) -> String {
    format!("{host}:{port}")
}

pub fn log_room_tag(display_name: &str, line: &str) -> String {
    if line.starts_with("[health]") {
        let rest = line.strip_prefix("[health]").unwrap_or(line).trim_start();
        format!("[health] room={display_name} {rest}")
    } else {
        format!("[{display_name}] {line}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_id_format() {
        assert_eq!(room_id("10.0.0.1", 7000), "10.0.0.1:7000");
    }

    #[test]
    fn health_tag_inserted() {
        let t = log_room_tag("Kitchen", "[health] episode=disconnect");
        assert!(t.contains("room=Kitchen"));
        assert!(t.contains("episode=disconnect"));
    }
}