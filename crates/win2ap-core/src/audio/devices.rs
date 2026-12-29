use crate::adapters::wasapi as host;
use iopp_ap::wasapi::{CaptureDevice as KitCaptureDevice, RenderDevice as KitRenderDevice};

#[derive(Debug, Clone)]
pub struct RenderDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

impl From<KitRenderDevice> for RenderDevice {
    fn from(value: KitRenderDevice) -> Self {
        Self {
            id: value.id,
            name: value.name,
            is_default: value.is_default,
        }
    }
}

pub fn list_render_devices() -> anyhow::Result<Vec<RenderDevice>> {
    Ok(host::list_render_devices()
        .map_err(anyhow::Error::msg)?
        .into_iter()
        .map(RenderDevice::from)
        .collect())
}

pub fn device_by_id(id: &str) -> anyhow::Result<()> {
    if host::render_device_exists(id).map_err(anyhow::Error::msg)? {
        Ok(())
    } else {
        anyhow::bail!("audio device not found: {id}")
    }
}

#[derive(Debug, Clone)]
pub struct CaptureDevice {
    pub id: String,
    pub name: String,
}

impl From<KitCaptureDevice> for CaptureDevice {
    fn from(value: KitCaptureDevice) -> Self {
        Self {
            id: value.id,
            name: value.name,
        }
    }
}

pub fn capture_device_by_id(id: &str) -> anyhow::Result<()> {
    if host::capture_device_exists(id).map_err(anyhow::Error::msg)? {
        Ok(())
    } else {
        anyhow::bail!("capture device not found: {id}")
    }
}

pub fn find_capture_device_by_name(
    pred: impl Fn(&str) -> bool,
) -> anyhow::Result<Option<CaptureDevice>> {
    Ok(host::find_capture_device_by_name(pred)
        .map_err(anyhow::Error::msg)?
        .map(CaptureDevice::from))
}
