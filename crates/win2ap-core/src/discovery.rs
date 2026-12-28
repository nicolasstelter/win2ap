use mdns_sd::{ServiceDaemon, ServiceEvent};
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

const RAOP: &str = "_raop._tcp.local.";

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
    let mdns = ServiceDaemon::new()?;
    let receiver = mdns.browse(RAOP)?;
    let mut map: HashMap<String, RaopReceiver> = HashMap::new();
    let deadline = tokio::time::Instant::now() + timeout;

    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        match receiver.recv_timeout(remaining.min(Duration::from_millis(200))) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                let host = ipv4(&info.get_addresses());
                let Some(host) = host else { continue };
                let port = info.get_port();
                let txt: Vec<String> = info
                    .get_properties()
                    .iter()
                    .map(|p| format!("{}={}", p.key(), p.val_str()))
                    .collect();
                let name = friendly_name(&info.get_fullname());
                let key = format!("{host}:{port}");
                map.insert(
                    key,
                    RaopReceiver {
                        name,
                        host,
                        port,
                        txt,
                    },
                );
            }
            Ok(ServiceEvent::SearchStopped(_)) => break,
            Ok(_) => {}
            Err(_) => continue,
        }
    }
    let mut list: Vec<_> = map.into_values().collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}

pub fn txt_for_host(receivers: &[RaopReceiver], host: &str, port: u16) -> Vec<String> {
    let exact = receivers
        .iter()
        .find(|r| r.host.eq_ignore_ascii_case(host) && r.port == port);
    let fallback = receivers
        .iter()
        .find(|r| r.host.eq_ignore_ascii_case(host));
    let rec = exact.or(fallback);
    rec.map(|r| normalize_txt(&r.txt)).unwrap_or_default()
}

fn ipv4(addrs: &std::collections::HashSet<IpAddr>) -> Option<String> {
    addrs.iter().find(|a| a.is_ipv4()).map(|a| a.to_string())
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
}