use super::devices::{list_render_devices, RenderDevice};

pub const INSTALL_URL: &str = "https://vb-audio.com/Cable/";

pub struct VirtualOutput;

impl VirtualOutput {
    pub fn find_virtual_cable() -> anyhow::Result<Option<RenderDevice>> {
        let devices = list_render_devices()?;
        Ok(devices
            .into_iter()
            .find(|d| is_virtual_cable(&d.name))
            .map(|d| RenderDevice {
                is_default: false,
                ..d
            }))
    }
}

pub(crate) fn is_virtual_cable(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("cable input") || n.contains("vb-audio virtual cable")
}

#[cfg(test)]
mod tests {
    use super::is_virtual_cable;

    #[test]
    fn detects_vb_cable_names() {
        assert!(is_virtual_cable("CABLE Input (VB-Audio Virtual Cable)"));
        assert!(is_virtual_cable("VB-Audio Virtual Cable"));
        assert!(!is_virtual_cable("Speakers (Realtek)"));
    }
}
