use cidermill_airplay::receiver::ReceiverAdvertisement;
use mdns_sd::{ServiceDaemon, ServiceInfo};
pub struct MdnsRegistrar {
    daemon: ServiceDaemon,
    fullnames: Vec<String>,
}

impl MdnsRegistrar {
    pub fn register(ad: ReceiverAdvertisement, host_label: &str) -> anyhow::Result<Self> {
        let daemon = ServiceDaemon::new()?;
        let hostname = format!("{host_label}.local.");
        let mut fullnames = Vec::new();

        let airplay_props: Vec<(&str, &str)> = ad
            .airplay_txt
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let airplay = ServiceInfo::new(
            "_airplay._tcp.local.",
            &ad.airplay_instance,
            &hostname,
            "",
            ad.port,
            &airplay_props[..],
        )?
        .enable_addr_auto();
        fullnames.push(airplay.get_fullname().to_string());
        daemon.register(airplay)?;

        let raop_props: Vec<(&str, &str)> = ad
            .raop_txt
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let raop = ServiceInfo::new(
            "_raop._tcp.local.",
            &ad.raop_instance,
            &hostname,
            "",
            ad.port,
            &raop_props[..],
        )?
        .enable_addr_auto();
        fullnames.push(raop.get_fullname().to_string());
        daemon.register(raop)?;

        Ok(Self { daemon, fullnames })
    }
}

impl Drop for MdnsRegistrar {
    fn drop(&mut self) {
        for name in &self.fullnames {
            let _ = self.daemon.unregister(name);
        }
    }
}

pub fn host_label() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .to_lowercase()
        })
        .unwrap_or_else(|| "win2ap".into())
}