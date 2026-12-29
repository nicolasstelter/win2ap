use wasapi::*;

#[derive(Debug, Clone)]
pub struct RenderDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

pub fn list_render_devices() -> anyhow::Result<Vec<RenderDevice>> {
    let _ = initialize_mta();
    let default_id = get_default_device(&Direction::Render)
        .ok()
        .and_then(|d| d.get_id().ok());
    let collection = DeviceCollection::new(&Direction::Render)?;
    let count = collection.get_nbr_devices()?;
    let mut out = Vec::new();
    for i in 0..count {
        let dev = collection.get_device_at_index(i)?;
        let id = dev.get_id()?;
        let name = dev.get_friendlyname().unwrap_or_else(|_| id.clone());
        out.push(RenderDevice {
            is_default: default_id.as_deref() == Some(id.as_str()),
            id,
            name,
        });
    }
    Ok(out)
}

pub fn device_by_id(id: &str) -> anyhow::Result<Device> {
    let collection = DeviceCollection::new(&Direction::Render)?;
    let count = collection.get_nbr_devices()?;
    for i in 0..count {
        let dev = collection.get_device_at_index(i)?;
        if dev.get_id()? == id {
            return Ok(dev);
        }
    }
    anyhow::bail!("audio device not found: {id}")
}

#[derive(Debug, Clone)]
pub struct CaptureDevice {
    pub id: String,
    pub name: String,
}

pub fn capture_device_by_id(id: &str) -> anyhow::Result<Device> {
    let collection = DeviceCollection::new(&Direction::Capture)?;
    let count = collection.get_nbr_devices()?;
    for i in 0..count {
        let dev = collection.get_device_at_index(i)?;
        if dev.get_id()? == id {
            return Ok(dev);
        }
    }
    anyhow::bail!("capture device not found: {id}")
}

pub fn find_capture_device_by_name(pred: impl Fn(&str) -> bool) -> anyhow::Result<Option<CaptureDevice>> {
    let collection = DeviceCollection::new(&Direction::Capture)?;
    let count = collection.get_nbr_devices()?;
    for i in 0..count {
        let dev = collection.get_device_at_index(i)?;
        let id = dev.get_id()?;
        let name = dev.get_friendlyname().unwrap_or_else(|_| id.clone());
        if pred(&name) {
            return Ok(Some(CaptureDevice { id, name }));
        }
    }
    Ok(None)
}