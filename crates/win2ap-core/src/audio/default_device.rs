use super::devices::list_render_devices;
use windows::core::{IUnknown, Interface, GUID, HRESULT, PCWSTR};
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia, ERole};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

#[allow(non_upper_case_globals)]
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[allow(non_upper_case_globals)]
const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

/// Undocumented `IPolicyConfig`; `SetDefaultEndpoint` is the 11th method after `IUnknown`.
#[repr(C)]
struct PolicyConfigVtbl {
    _iunknown: [usize; 3],
    _before: [usize; 10],
    set_default_endpoint:
        unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}

pub fn get_default_render_id() -> anyhow::Result<Option<String>> {
    crate::adapters::wasapi::get_default_render_id().map_err(anyhow::Error::msg)
}

pub fn try_set_default_render(device_id: &str) -> anyhow::Result<()> {
    crate::adapters::wasapi::initialize_mta();
    unsafe {
        let unk: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)
            .map_err(|e| anyhow::anyhow!("PolicyConfig: {e}"))?;
        let mut raw: *mut core::ffi::c_void = core::ptr::null_mut();
        let hr = unk.query(&IID_POLICY_CONFIG, &mut raw);
        if hr.is_err() {
            anyhow::bail!("PolicyConfig query failed ({hr})");
        }
        if raw.is_null() {
            anyhow::bail!("PolicyConfig query returned null");
        }
        let wide: Vec<u16> = device_id
            .encode_utf16()
            .chain(core::iter::once(0))
            .collect();
        let pcw = PCWSTR::from_raw(wide.as_ptr());
        let vtbl = &**(raw as *const *const PolicyConfigVtbl);
        for role in [eConsole, eMultimedia, eCommunications] {
            let hr = (vtbl.set_default_endpoint)(raw, pcw, role);
            if hr.is_err() {
                return Err(anyhow::anyhow!(
                    "SetDefaultEndpoint role={role:?}: {}",
                    hr.message()
                ));
            }
        }
    }
    Ok(())
}

pub fn describe_device(id: &str) -> String {
    if let Ok(devices) = list_render_devices() {
        if let Some(dev) = devices.into_iter().find(|d| d.id == id) {
            return dev.name;
        }
    }
    id.to_string()
}
