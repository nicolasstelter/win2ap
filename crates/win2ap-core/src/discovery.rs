use crate::adapters::mdns::MdnsSd;
use iopp_ap::mdns::{Browse, BrowseDeadline, RAOP_SERVICE};
use iopp_ap::{ErrorKind, ProtocolError};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct RaopReceiver {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub txt: Vec<String>,
}

impl RaopReceiver {
    pub fn display(&self) -> String {
        format!("{}  ({})", self.name, self.host)
    }

    pub fn to_peer_record(&self) -> iopp_ap::mdns::PeerRecord {
        iopp_ap::mdns::PeerRecord {
            name: self.name.clone(),
            host: self.host.clone(),
            port: self.port,
            txt: self.txt.clone(),
        }
    }
}

pub fn normalize_txt_line(line: &str) -> String {
    let Some(eq) = line.find('=') else {
        return line.to_string();
    };
    let key = &line[..eq];
    let val = &line[eq + 1..];
    if (key == "sf" || key == "flags") && (val.starts_with("0x") || val.starts_with("0X")) {
        if let Ok(n) = i64::from_str_radix(&val[2..], 16) {
            return format!("{key}={n}");
        }
    }
    format!("{key}={val}")
}

pub fn normalize_txt(records: &[String]) -> Vec<String> {
    records.iter().map(|l| normalize_txt_line(l)).collect()
}

pub async fn discover(timeout: Duration) -> anyhow::Result<Vec<RaopReceiver>> {
    let timeout_copy = timeout;
    let peers = tokio::task::spawn_blocking(move || {
        let mut mdns = MdnsSd::new().map_err(anyhow::Error::msg)?;
        match mdns.browse_for(RAOP_SERVICE, BrowseDeadline::new(timeout_copy)) {
            Ok(peers) => Ok(peers),
            Err(err) if err.kind() == ErrorKind::Timeout => Ok(Vec::new()),
            Err(err) => Err(anyhow::anyhow!(err)),
        }
    })
    .await??;
    let mut list: Vec<_> = peers
        .into_iter()
        .map(|peer| RaopReceiver {
            name: friendly_name(&peer.name),
            host: peer.host,
            port: peer.port,
            txt: peer.txt,
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}

pub fn txt_for_host(receivers: &[RaopReceiver], host: &str, port: u16) -> Vec<String> {
    let exact = receivers
        .iter()
        .find(|r| r.host.eq_ignore_ascii_case(host) && r.port == port);
    let fallback = receivers.iter().find(|r| r.host.eq_ignore_ascii_case(host));
    let rec = exact.or(fallback);
    rec.map(|r| normalize_txt(&r.txt)).unwrap_or_default()
}

pub(crate) fn friendly_name(full: &str) -> String {
    if let Some(at) = full.find('@') {
        let rest = &full[at + 1..];
        let end = rest.find("._raop").unwrap_or(rest.len());
        return rest[..end].replace("\\032", " ");
    }
    full.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_hex_flags() {
        assert_eq!(normalize_txt_line("sf=0x44"), "sf=68");
        assert_eq!(normalize_txt_line("flags=0x4"), "flags=4");
    }

    #[test]
    fn normalize_txt_batch_and_non_hex() {
        let raw = vec![
            "sf=0x44".into(),
            "cn=0,1,2,3".into(),
            "flags=0X10".into(),
            "invalidhex=0xZZ".into(),
        ];
        let out = normalize_txt(&raw);
        assert_eq!(out[0], "sf=68");
        assert_eq!(out[1], "cn=0,1,2,3");
        assert_eq!(out[2], "flags=16");
        assert_eq!(out[3], "invalidhex=0xZZ");
        assert_eq!(normalize_txt_line("noequals"), "noequals");
    }

    #[test]
    fn txt_for_host_exact_and_fallback() {
        let receivers = vec![
            RaopReceiver {
                name: "Living Room".into(),
                host: "192.168.1.10".into(),
                port: 7000,
                txt: vec!["sf=0x44".into()],
            },
            RaopReceiver {
                name: "Bedroom".into(),
                host: "192.168.1.20".into(),
                port: 5000,
                txt: vec!["pk=abc".into()],
            },
        ];
        assert_eq!(
            txt_for_host(&receivers, "192.168.1.10", 7000),
            vec!["sf=68"]
        );
        assert_eq!(
            txt_for_host(&receivers, "192.168.1.10", 9999),
            vec!["sf=68"]
        );
        assert_eq!(
            txt_for_host(&receivers, "192.168.1.20", 5000),
            vec!["pk=abc"]
        );
        assert!(txt_for_host(&receivers, "10.0.0.1", 7000).is_empty());
    }

    #[test]
    fn friendly_name_raop_decoding() {
        assert_eq!(
            friendly_name("deadbeef@Living\\032Room._raop._tcp.local."),
            "Living Room"
        );
        assert_eq!(
            friendly_name("x@Apple\\032TV._raop._tcp.local."),
            "Apple TV"
        );
        assert_eq!(friendly_name("no_at_sign"), "no_at_sign");
        assert_eq!(friendly_name("id@DeviceOnly"), "DeviceOnly");
    }
}
