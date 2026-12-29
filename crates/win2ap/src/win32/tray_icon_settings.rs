//! Windows 11 notification-area visibility (`Other system tray icons` → On/Off).

use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_ENUMERATE_SUB_KEYS, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_SZ,
};

const NOTIFY_KEY: &str = "Control Panel\\NotifyIconSettings";
const EXECUTABLE_PATH: &str = "ExecutablePath";
const IS_PROMOTED: &str = "IsPromoted";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayIconVisibility {
    /// Windows created a NotifyIconSettings entry for this executable.
    pub registered: bool,
    /// `IsPromoted == 1` (icon shown in ^, not only in overflow).
    pub promoted: bool,
}

pub fn read_visibility() -> TrayIconVisibility {
    let Ok(current) = std::env::current_exe() else {
        return TrayIconVisibility {
            registered: false,
            promoted: false,
        };
    };
    let keys = matching_subkeys(&current);
    if keys.is_empty() {
        return TrayIconVisibility {
            registered: false,
            promoted: false,
        };
    }
    let promoted = keys.iter().any(|sub| {
        open_subkey(sub, KEY_READ)
            .and_then(|h| query_dword(h, IS_PROMOTED))
            .map(|v| v != 0)
            .unwrap_or(false)
    });
    TrayIconVisibility {
        registered: true,
        promoted,
    }
}

pub fn set_promoted(promoted: bool) -> Result<(), String> {
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    let keys = matching_subkeys(&current);
    if keys.is_empty() {
        return Err(
            "Windows has not registered the tray icon for this executable yet. \
             Leave win2ap running in the background, then open Settings again."
                .into(),
        );
    }
    let value = u32::from(promoted);
    for sub in keys {
        let Some(hkey) = open_subkey(&sub, KEY_SET_VALUE) else {
            return Err("Could not open tray icon registry key.".into());
        };
        if !set_dword(hkey, IS_PROMOTED, value) {
            unsafe {
                let _ = RegCloseKey(hkey);
            }
            return Err("Could not update tray icon visibility.".into());
        }
        unsafe {
            let _ = RegCloseKey(hkey);
        }
    }
    Ok(())
}

fn matching_subkeys(current_exe: &Path) -> Vec<String> {
    let Some(parent) = open_notify_key(KEY_READ | KEY_ENUMERATE_SUB_KEYS) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut index = 0u32;
    loop {
        let mut name = vec![0u16; 512];
        let mut name_len = name.len() as u32;
        let err = unsafe {
            RegEnumKeyExW(
                parent,
                index,
                Some(windows::core::PWSTR(name.as_mut_ptr())),
                &mut name_len,
                None,
                None,
                None,
                None,
            )
        };
        if err == WIN32_ERROR(259) {
            break;
        }
        if err.is_err() {
            break;
        }
        index += 1;
        let sub = String::from_utf16_lossy(&name[..name_len as usize]);
        let Some(hsub) = open_subkey(&sub, KEY_READ) else {
            continue;
        };
        let path = query_string(hsub, EXECUTABLE_PATH);
        unsafe {
            let _ = RegCloseKey(hsub);
        }
        let Some(path) = path else {
            continue;
        };
        if paths_match(&path, current_exe) {
            out.push(sub);
        }
    }
    unsafe {
        let _ = RegCloseKey(parent);
    }
    out
}

fn open_notify_key(access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<HKEY> {
    let mut hkey = HKEY::default();
    let path: Vec<u16> = NOTIFY_KEY
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR::from_raw(path.as_ptr()),
            Some(0),
            access,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
    }
    Some(hkey)
}

fn open_subkey(
    name: &str,
    access: windows::Win32::System::Registry::REG_SAM_FLAGS,
) -> Option<HKEY> {
    let mut hkey = HKEY::default();
    let sub = format!("{NOTIFY_KEY}\\{name}");
    let path: Vec<u16> = sub.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR::from_raw(path.as_ptr()),
            Some(0),
            access,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
    }
    Some(hkey)
}

fn query_string(hkey: HKEY, name: &str) -> Option<String> {
    unsafe {
        let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut ty = REG_SZ;
        let mut nbytes = 0u32;
        if RegQueryValueExW(
            hkey,
            PCWSTR::from_raw(wide_name.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut nbytes),
        )
        .is_err()
            || nbytes == 0
        {
            return None;
        }
        let mut buf = vec![0u8; nbytes as usize];
        if RegQueryValueExW(
            hkey,
            PCWSTR::from_raw(wide_name.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut nbytes),
        )
        .is_err()
        {
            return None;
        }
        let wide: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&c| c != 0)
            .collect();
        String::from_utf16(&wide).ok()
    }
}

fn query_dword(hkey: HKEY, name: &str) -> Option<u32> {
    unsafe {
        let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut ty = REG_DWORD;
        let mut nbytes = 0u32;
        if RegQueryValueExW(
            hkey,
            PCWSTR::from_raw(wide_name.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut nbytes),
        )
        .is_err()
            || nbytes < 4
        {
            return None;
        }
        let mut buf = [0u8; 4];
        if RegQueryValueExW(
            hkey,
            PCWSTR::from_raw(wide_name.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut nbytes),
        )
        .is_err()
        {
            return None;
        }
        Some(u32::from_le_bytes(buf))
    }
}

fn set_dword(hkey: HKEY, name: &str, value: u32) -> bool {
    unsafe {
        let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = value.to_le_bytes();
        RegSetValueExW(
            hkey,
            PCWSTR::from_raw(wide_name.as_ptr()),
            Some(0),
            REG_DWORD,
            Some(&bytes),
        )
        .is_ok()
    }
}

fn paths_match(registered: &str, current: &Path) -> bool {
    let reg = unquote(registered.trim());
    let reg = Path::new(&reg);
    reg.canonicalize()
        .ok()
        .zip(current.canonicalize().ok())
        .map(|(a, b)| a == b)
        .unwrap_or_else(|| {
            reg.to_string_lossy()
                .eq_ignore_ascii_case(&current.to_string_lossy())
        })
}

fn unquote(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}
