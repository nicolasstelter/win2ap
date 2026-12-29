//! WASAPI adapter: device listing, capture sessions, and render sessions.

use iopp_ap::wasapi::{CaptureDevice, DeviceList, MixInfo, RenderDevice, SampleKind, WasapiError};
use std::collections::VecDeque;

pub struct WasapiHost;

impl DeviceList for WasapiHost {
    fn list_render_devices(&self) -> Result<Vec<RenderDevice>, WasapiError> {
        list_render_devices().map_err(WasapiError::adapter)
    }

    fn list_capture_devices(&self) -> Result<Vec<CaptureDevice>, WasapiError> {
        list_capture_devices().map_err(WasapiError::adapter)
    }
}

pub fn initialize_mta() {
    #[cfg(windows)]
    {
        let _ = wasapi::initialize_mta();
    }
}

pub fn list_render_devices() -> Result<Vec<RenderDevice>, String> {
    #[cfg(windows)]
    {
        windows_list_render_devices()
    }
    #[cfg(not(windows))]
    {
        Err("WASAPI is Windows-only".into())
    }
}

pub fn list_capture_devices() -> Result<Vec<CaptureDevice>, String> {
    #[cfg(windows)]
    {
        windows_list_capture_devices()
    }
    #[cfg(not(windows))]
    {
        Err("WASAPI is Windows-only".into())
    }
}

pub fn get_default_render_id() -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        windows_default_render_id()
    }
    #[cfg(not(windows))]
    {
        Err("WASAPI is Windows-only".into())
    }
}

pub fn render_device_exists(id: &str) -> Result<bool, String> {
    Ok(list_render_devices()?.iter().any(|d| d.id == id))
}

pub fn capture_device_exists(id: &str) -> Result<bool, String> {
    Ok(list_capture_devices()?.iter().any(|d| d.id == id))
}

pub fn find_capture_device_by_name(
    pred: impl Fn(&str) -> bool,
) -> Result<Option<CaptureDevice>, String> {
    Ok(list_capture_devices()?.into_iter().find(|d| pred(&d.name)))
}

pub struct HostCaptureSession {
    #[cfg(windows)]
    inner: windows_capture::Session,
}

impl HostCaptureSession {
    pub fn open_loopback(render_device_id: Option<&str>) -> Result<(Self, MixInfo), String> {
        #[cfg(windows)]
        {
            let (inner, mix) = windows_capture::Session::open_loopback(render_device_id)?;
            Ok((Self { inner }, mix))
        }
        #[cfg(not(windows))]
        {
            let _ = render_device_id;
            Err("WASAPI is Windows-only".into())
        }
    }

    pub fn open_direct(capture_device_id: &str) -> Result<(Self, MixInfo), String> {
        #[cfg(windows)]
        {
            let (inner, mix) = windows_capture::Session::open_direct(capture_device_id)?;
            Ok((Self { inner }, mix))
        }
        #[cfg(not(windows))]
        {
            let _ = capture_device_id;
            Err("WASAPI is Windows-only".into())
        }
    }

    pub fn read_into(&mut self, queue: &mut VecDeque<u8>) -> Result<(), String> {
        #[cfg(windows)]
        {
            self.inner.read_into(queue)
        }
        #[cfg(not(windows))]
        {
            let _ = queue;
            Err("WASAPI is Windows-only".into())
        }
    }

    pub fn wait_ms(&self, ms: u32) -> bool {
        #[cfg(windows)]
        {
            self.inner.wait_ms(ms)
        }
        #[cfg(not(windows))]
        {
            let _ = ms;
            false
        }
    }

    pub fn stop(&mut self) -> Result<(), String> {
        #[cfg(windows)]
        {
            self.inner.stop()
        }
        #[cfg(not(windows))]
        {
            Ok(())
        }
    }
}

pub struct HostRenderSession {
    #[cfg(windows)]
    inner: windows_render::Session,
    blockalign: usize,
}

impl HostRenderSession {
    pub fn open(device_id: Option<&str>, sample_rate: u32, channels: u8) -> Result<Self, String> {
        #[cfg(windows)]
        {
            let inner = windows_render::Session::open(device_id, sample_rate, channels)?;
            let blockalign = inner.blockalign;
            Ok(Self { inner, blockalign })
        }
        #[cfg(not(windows))]
        {
            let _ = (device_id, sample_rate, channels);
            Err("WASAPI is Windows-only".into())
        }
    }

    pub fn blockalign(&self) -> usize {
        self.blockalign
    }

    pub fn available_frames(&self) -> Result<u32, String> {
        #[cfg(windows)]
        {
            self.inner.available_frames()
        }
        #[cfg(not(windows))]
        {
            Err("WASAPI is Windows-only".into())
        }
    }

    pub fn write_i16(&mut self, samples: &[i16], channels: u8) -> Result<(), String> {
        #[cfg(windows)]
        {
            self.inner.write_i16(samples, channels)
        }
        #[cfg(not(windows))]
        {
            let _ = (samples, channels);
            Err("WASAPI is Windows-only".into())
        }
    }
}

#[cfg(windows)]
fn windows_list_render_devices() -> Result<Vec<RenderDevice>, String> {
    use wasapi::*;
    let _ = initialize_mta();
    let default_id = get_default_device(&Direction::Render)
        .ok()
        .and_then(|d| d.get_id().ok());
    let collection = DeviceCollection::new(&Direction::Render).map_err(|e| e.to_string())?;
    let count = collection.get_nbr_devices().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..count {
        let dev = collection
            .get_device_at_index(i)
            .map_err(|e| e.to_string())?;
        let id = dev.get_id().map_err(|e| e.to_string())?;
        let name = dev.get_friendlyname().unwrap_or_else(|_| id.clone());
        out.push(RenderDevice {
            is_default: default_id.as_deref() == Some(id.as_str()),
            id,
            name,
        });
    }
    Ok(out)
}

#[cfg(windows)]
fn windows_list_capture_devices() -> Result<Vec<CaptureDevice>, String> {
    use wasapi::*;
    let _ = initialize_mta();
    let collection = DeviceCollection::new(&Direction::Capture).map_err(|e| e.to_string())?;
    let count = collection.get_nbr_devices().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..count {
        let dev = collection
            .get_device_at_index(i)
            .map_err(|e| e.to_string())?;
        let id = dev.get_id().map_err(|e| e.to_string())?;
        let name = dev.get_friendlyname().unwrap_or_else(|_| id.clone());
        out.push(CaptureDevice { id, name });
    }
    Ok(out)
}

#[cfg(windows)]
fn windows_default_render_id() -> Result<Option<String>, String> {
    use wasapi::*;
    let _ = initialize_mta();
    let dev = get_default_device(&Direction::Render).map_err(|e| e.to_string())?;
    Ok(Some(dev.get_id().map_err(|e| e.to_string())?))
}

#[cfg(windows)]
fn windows_device_by_id(id: &str, direction: wasapi::Direction) -> Result<wasapi::Device, String> {
    use wasapi::*;
    let collection = DeviceCollection::new(&direction).map_err(|e| e.to_string())?;
    let count = collection.get_nbr_devices().map_err(|e| e.to_string())?;
    for i in 0..count {
        let dev = collection
            .get_device_at_index(i)
            .map_err(|e| e.to_string())?;
        if dev.get_id().map_err(|e| e.to_string())? == id {
            return Ok(dev);
        }
    }
    Err(format!("audio device not found: {id}"))
}

#[cfg(windows)]
mod windows_capture {
    use super::*;
    use wasapi::*;

    pub struct Session {
        audio_client: AudioClient,
        capture_client: AudioCaptureClient,
        event: Handle,
    }

    impl Session {
        pub fn open_loopback(render_device_id: Option<&str>) -> Result<(Self, MixInfo), String> {
            let _ = wasapi::initialize_mta();
            let device = match render_device_id {
                Some(id) => windows_device_by_id(id, Direction::Render)?,
                None => get_default_device(&Direction::Render).map_err(|e| e.to_string())?,
            };
            Self::open_device(device, true)
        }

        pub fn open_direct(capture_device_id: &str) -> Result<(Self, MixInfo), String> {
            let _ = wasapi::initialize_mta();
            let device = windows_device_by_id(capture_device_id, Direction::Capture)?;
            Self::open_device(device, false)
        }

        fn open_device(device: Device, loopback: bool) -> Result<(Self, MixInfo), String> {
            let mut audio_client = device.get_iaudioclient().map_err(|e| e.to_string())?;
            let mix_format = audio_client
                .get_mixformat()
                .unwrap_or_else(|_| WaveFormat::new(32, 32, &SampleType::Float, 48000, 2, None));
            let sample_type = mix_format.get_subformat().unwrap_or(SampleType::Float);
            let (def_period, min_time) = audio_client.get_periods().map_err(|e| e.to_string())?;
            let mix = MixInfo {
                sample_rate: mix_format.get_samplespersec(),
                channels: mix_format.get_nchannels().max(1) as usize,
                blockalign: mix_format.get_blockalign().max(1) as usize,
                sample_kind: match sample_type {
                    SampleType::Float => SampleKind::Float,
                    SampleType::Int => SampleKind::Int,
                },
                default_period_us: def_period,
                min_period_us: min_time,
            };
            audio_client
                .initialize_client(
                    &mix_format,
                    min_time,
                    &Direction::Capture,
                    &ShareMode::Shared,
                    loopback,
                )
                .map_err(|e| e.to_string())?;
            let event = audio_client
                .set_get_eventhandle()
                .map_err(|e| e.to_string())?;
            let capture_client = audio_client
                .get_audiocaptureclient()
                .map_err(|e| e.to_string())?;
            audio_client.start_stream().map_err(|e| e.to_string())?;
            Ok((
                Self {
                    audio_client,
                    capture_client,
                    event,
                },
                mix,
            ))
        }

        pub fn read_into(&mut self, queue: &mut VecDeque<u8>) -> Result<(), String> {
            self.capture_client
                .read_from_device_to_deque(queue)
                .map_err(|e| e.to_string())?;
            Ok(())
        }

        pub fn wait_ms(&self, ms: u32) -> bool {
            self.event.wait_for_event(ms).is_ok()
        }

        pub fn stop(&mut self) -> Result<(), String> {
            self.audio_client.stop_stream().map_err(|e| e.to_string())
        }
    }
}

#[cfg(windows)]
mod windows_render {
    use super::*;
    use wasapi::*;

    pub struct Session {
        audio_client: AudioClient,
        render_client: AudioRenderClient,
        pub blockalign: usize,
    }

    impl Session {
        pub fn open(
            device_id: Option<&str>,
            sample_rate: u32,
            channels: u8,
        ) -> Result<Self, String> {
            let _ = wasapi::initialize_mta();
            let device = match device_id {
                Some(id) => windows_device_by_id(id, Direction::Render)?,
                None => get_default_device(&Direction::Render).map_err(|e| e.to_string())?,
            };
            let mut audio_client = device.get_iaudioclient().map_err(|e| e.to_string())?;
            let ch = channels.max(1) as usize;
            let desired = WaveFormat::new(16, 16, &SampleType::Int, sample_rate as usize, ch, None);
            let (_, min_time) = audio_client.get_periods().map_err(|e| e.to_string())?;
            audio_client
                .initialize_client(
                    &desired,
                    min_time,
                    &Direction::Render,
                    &ShareMode::Shared,
                    true,
                )
                .map_err(|e| e.to_string())?;
            let render_client = audio_client
                .get_audiorenderclient()
                .map_err(|e| e.to_string())?;
            audio_client.start_stream().map_err(|e| e.to_string())?;
            let blockalign = desired.get_blockalign() as usize;
            Ok(Self {
                audio_client,
                render_client,
                blockalign,
            })
        }

        pub fn available_frames(&self) -> Result<u32, String> {
            self.audio_client
                .get_available_space_in_frames()
                .map_err(|e| e.to_string())
        }

        pub fn write_i16(&mut self, samples: &[i16], channels: u8) -> Result<(), String> {
            if samples.is_empty() {
                return Ok(());
            }
            let ch = usize::from(channels.max(1));
            let total_frames = samples.len() / ch;
            let buffer_frame_count = self.available_frames()?;
            if buffer_frame_count == 0 {
                return Ok(());
            }
            let to_write = total_frames.min(buffer_frame_count as usize);
            let mut bytes = vec![0u8; to_write * self.blockalign];
            for (frame, chunk) in samples.chunks(ch).take(to_write).enumerate() {
                let base = frame * self.blockalign;
                for (c, sample) in chunk.iter().enumerate() {
                    let off = base + c * 2;
                    if off + 1 < bytes.len() {
                        bytes[off] = *sample as u8;
                        bytes[off + 1] = (*sample >> 8) as u8;
                    }
                }
            }
            self.render_client
                .write_to_device(to_write, &bytes, None)
                .map_err(|e| e.to_string())?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_render_devices_on_windows_returns_ok_or_empty() {
        let result = WasapiHost.list_render_devices();
        #[cfg(windows)]
        assert!(result.is_ok());
        #[cfg(not(windows))]
        assert!(result.is_err());
    }
}
