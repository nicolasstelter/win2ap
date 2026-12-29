use iopp_ap::mdns::{Advertise, AdvertiseSpec, Browse, BrowseDeadline, MdnsError, PeerRecord};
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
        timeout: BrowseDeadline,
    ) -> Result<Vec<PeerRecord>, MdnsError> {
        if timeout.deadline.expired(Duration::ZERO) {
            return Err(MdnsError::timeout("browse deadline is zero"));
        }
        let receiver = self
            .daemon
            .browse(service_type)
            .map_err(|e| MdnsError::adapter(e.to_string()))?;
        let started = Instant::now();
        let mut map = HashMap::new();
        while !timeout.deadline.expired(started.elapsed()) {
            let remaining = timeout.deadline.remaining(started.elapsed());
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
                Ok(ServiceEvent::SearchStopped(_)) => {
                    if map.is_empty() {
                        let _ = self.daemon.stop_browse(service_type);
                        return Err(MdnsError::timeout("browse stopped with no peers"));
                    }
                    break;
                }
                Ok(_) => {}
                Err(_) => continue,
            }
        }
        let _ = self.daemon.stop_browse(service_type);
        if map.is_empty() && timeout.deadline.expired(started.elapsed()) {
            return Err(MdnsError::timeout("browse window elapsed with no peers"));
        }
        Ok(map.into_values().collect())
    }
}

impl Advertise for MdnsSd {
    fn advertise_spec(&mut self, spec: &AdvertiseSpec) -> Result<String, MdnsError> {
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
        .map_err(|e| MdnsError::adapter(e.to_string()))?;
        if spec.addr_auto {
            info = info.enable_addr_auto();
        }
        let fullname = info.get_fullname().to_string();
        self.daemon
            .register(info)
            .map_err(|e| MdnsError::adapter(e.to_string()))?;
        Ok(fullname)
    }

    fn unregister(&mut self, fullname: &str) -> Result<(), MdnsError> {
        self.daemon
            .unregister(fullname)
            .map_err(|e| MdnsError::adapter(e.to_string()))?;
        Ok(())
    }

    fn stop(&mut self) -> Result<(), MdnsError> {
        Ok(())
    }
}
