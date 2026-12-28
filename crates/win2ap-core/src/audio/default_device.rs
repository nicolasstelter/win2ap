use super::devices::device_by_id;
use wasapi::*;
use windows::core::{Interface, GUID, HRESULT, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

#[allow(non_upper_case_globals)]
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[allow(non_upper_case_globals)]
const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

const E_ROLE_CONSOLE: u32 = 0;
const E_ROLE_MULTIMEDIA: u32 = 1;
const E_ROLE_COMMUNICATIONS: u32 = 2;

#[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows::core::IUnknown {
    fn SetDefaultEndpoint(&self, device_id: PCWSTR, role: u32) -> HRESULT;
}

pub fn get_default_render_id() -> anyhow::Result<Option<String>> {
    let _ = initialize_mta();
    let dev = get_default_device(&Direction::Render)?;
    Ok(Some(dev.get_id()?))
}

pub fn try_set_default_render(device_id: &str) -> anyhow::Result<()> {
    unsafe {
        let policy: IPolicyConfig = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)
            .map_err(|e| anyhow::anyhow!("PolicyConfig: {e}"))?;
        let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
        let pcw = PCWSTR::from_raw(wide.as_ptr());
        for role in [E_ROLE_CONSOLE, E_ROLE_MULTIMEDIA, E_ROLE_COMMUNICATIONS] {
            policy.SetDefaultEndpoint(pcw, role).ok()?;
        }
    }
    Ok(())
}

pub fn describe_device(id: &str) -> String {
    if let Ok(dev) = device_by_id(id) {
        if let Ok(name) = dev.get_friendlyname() {
            return name;
        }
    }
    id.to_string()
}