use crate::adapters::mdns::MdnsSd;
use cidermill_airplay::receiver::ReceiverAdvertisement;
use iopp_ap::mdns::{Advertise, AdvertiseSpec, AIRPLAY_SERVICE, RAOP_SERVICE};

pub struct MdnsRegistrar {
    daemon: MdnsSd,
    fullnames: Vec<String>,
}

impl MdnsRegistrar {
    pub fn register(ad: ReceiverAdvertisement, host_label: &str) -> anyhow::Result<Self> {
        let mut daemon = MdnsSd::new().map_err(anyhow::Error::msg)?;
        let hostname = format!("{host_label}.local.");
        let mut fullnames = Vec::new();

        let airplay = AdvertiseSpec {
            service_type: AIRPLAY_SERVICE.to_string(),
            instance: ad.airplay_instance.clone(),
            hostname: hostname.clone(),
            host: String::new(),
            port: ad.port,
            txt: ad.airplay_txt.clone(),
            addr_auto: true,
        };
        fullnames.push(
            daemon
                .advertise_spec(&airplay)
                .map_err(anyhow::Error::msg)?,
        );

        let raop = AdvertiseSpec {
            service_type: RAOP_SERVICE.to_string(),
            instance: ad.raop_instance.clone(),
            hostname,
            host: String::new(),
            port: ad.port,
            txt: ad.raop_txt.clone(),
            addr_auto: true,
        };
        fullnames.push(daemon.advertise_spec(&raop).map_err(anyhow::Error::msg)?);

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
