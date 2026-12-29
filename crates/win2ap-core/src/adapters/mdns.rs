use iopp_ap::mdns::{Advertise, AdvertiseSpec, Browse, PeerRecord};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub struct MdnsSd {
    daemon: ServiceDaemon,
}

impl MdnsSd {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            daemon: ServiceDaemon::new().map_err(|e| e.to_string())?,
        })
    }
}

impl Browse for MdnsSd {
    fn browse_for(
        &mut self,
        service_type: &str,
        timeout: Duration,
    ) -> Result<Vec<PeerRecord>, String> {
        let receiver = self
            .daemon
            .browse(service_type)
            .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + timeout;
        let mut map = HashMap::new();
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining.min(Duration::from_millis(200))) {
                Ok(ServiceEvent::ServiceResolved(info)) => {
                    let host = info
                        .get_addresses()
                        .iter()
                        .find(|a| a.is_ipv4())
                        .map(|a| a.to_string())
                        .unwrap_or_default();
                    if host.is_empty() {
                        continue;
                    }
                    let txt = info
                        .get_properties()
                        .iter()
                        .map(|p| format!("{}={}", p.key(), p.val_str()))
                        .collect();
                    let record = PeerRecord {
                        name: info.get_fullname().to_string(),
                        host: host.clone(),
                        port: info.get_port(),
                        txt,
                    };
                    map.insert(format!("{host}:{}", record.port), record);
                }
                Ok(ServiceEvent::SearchStopped(_)) => break,
                Ok(_) => {}
                Err(_) => continue,
            }
        }
        let _ = self.daemon.stop_browse(service_type);
        Ok(map.into_values().collect())
    }
}

impl Advertise for MdnsSd {
    fn advertise_spec(&mut self, spec: &AdvertiseSpec) -> Result<String, String> {
        let props: Vec<(&str, &str)> = spec
            .txt
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let host = if spec.host.is_empty() {
            ""
        } else {
            spec.host.as_str()
        };
        let mut info = ServiceInfo::new(
            &spec.service_type,
            &spec.instance,
            &spec.hostname,
            host,
            spec.port,
            &props[..],
        )
        .map_err(|e| e.to_string())?;
        if spec.addr_auto {
            info = info.enable_addr_auto();
        }
        let fullname = info.get_fullname().to_string();
        self.daemon.register(info).map_err(|e| e.to_string())?;
        Ok(fullname)
    }

    fn unregister(&mut self, fullname: &str) -> Result<(), String> {
        self.daemon
            .unregister(fullname)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn stop(&mut self) -> Result<(), String> {
        Ok(())
    }
}
