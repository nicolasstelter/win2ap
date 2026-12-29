use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_OPEN_CREATE_OPTIONS, REG_SZ,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE: &str = "win2ap";

pub fn is_enabled() -> bool {
    let Ok(current) = std::env::current_exe() else {
        return false;
    };
    let Some(reg) = read_run_value() else {
        return false;
    };
    paths_match(&reg, &current)
}

pub fn set_enabled(enabled: bool) -> bool {
    if enabled {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let quoted = format!("\"{}\"", exe.display());
        write_run_value(&quoted)
    } else {
        delete_run_value()
    }
}

fn read_run_value() -> Option<String> {
    unsafe {
        let mut hkey = HKEY::default();
        let path: Vec<u16> = RUN_KEY.encode_utf16().chain(std::iter::once(0)).collect();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR::from_raw(path.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
        let name: Vec<u16> = VALUE.encode_utf16().chain(std::iter::once(0)).collect();
        let mut ty = REG_SZ;
        let mut nbytes = 0u32;
        let _ = RegQueryValueExW(
            hkey,
            PCWSTR::from_raw(name.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut nbytes),
        );
        if nbytes == 0 {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; nbytes as usize];
        if RegQueryValueExW(
            hkey,
            PCWSTR::from_raw(name.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut nbytes),
        )
        .is_ok()
        {
            let _ = RegCloseKey(hkey);
            let wide: Vec<u16> = buf
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&c| c != 0)
                .collect();
            return String::from_utf16(&wide).ok();
        }
        let _ = RegCloseKey(hkey);
        None
    }
}

fn write_run_value(data: &str) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let path: Vec<u16> = RUN_KEY.encode_utf16().chain(std::iter::once(0)).collect();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR::from_raw(path.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPEN_CREATE_OPTIONS(0),
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return false;
        }
        let name: Vec<u16> = VALUE.encode_utf16().chain(std::iter::once(0)).collect();
        let wide: Vec<u16> = data.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes: Vec<u8> = wide.iter().flat_map(|w| w.to_le_bytes()).collect();
        let ok = windows::Win32::System::Registry::RegSetValueExW(
            hkey,
            PCWSTR::from_raw(name.as_ptr()),
            Some(0),
            REG_SZ,
            Some(&bytes),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
}

fn delete_run_value() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let path: Vec<u16> = RUN_KEY.encode_utf16().chain(std::iter::once(0)).collect();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR::from_raw(path.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let name: Vec<u16> = VALUE.encode_utf16().chain(std::iter::once(0)).collect();
        let ok = RegDeleteValueW(hkey, PCWSTR::from_raw(name.as_ptr())).is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
}

pub(crate) fn paths_match(registered: &str, current: &Path) -> bool {
    let reg = unquote(registered.trim());
    let reg = std::path::Path::new(&reg);
    reg.canonicalize()
        .ok()
        .zip(current.canonicalize().ok())
        .map(|(a, b)| a == b)
        .unwrap_or(false)
}

pub(crate) fn unquote(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod startup_path_tests {
    use super::{paths_match, unquote};
    use std::io::Write;
    use std::path::Path;

    #[test]
    fn unquote_strips_surrounding_double_quotes() {
        assert_eq!(
            unquote(r#""C:\Program Files\win2ap.exe""#),
            r"C:\Program Files\win2ap.exe"
        );
    }

    #[test]
    fn unquote_leaves_unquoted_unchanged() {
        assert_eq!(unquote(r"C:\win2ap\win2ap.exe"), r"C:\win2ap\win2ap.exe");
    }

    #[test]
    fn unquote_single_quote_only_is_not_stripped() {
        assert_eq!(unquote("\"only"), "\"only");
        assert_eq!(unquote("only\""), "only\"");
    }

    #[test]
    fn paths_match_same_file_quoted_registration() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("win2ap.exe");
        {
            let mut f = std::fs::File::create(&file).expect("create");
            writeln!(f, "stub").expect("write");
        }
        let current = Path::new(&file);
        let canon = current.canonicalize().ok();
        if canon.is_none() {
            return;
        }
        let quoted = format!("\"{}\"", canon.unwrap().display());
        assert!(paths_match(&quoted, current));
    }

    #[test]
    fn paths_match_different_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = dir.path().join("a.exe");
        let b = dir.path().join("b.exe");
        std::fs::File::create(&a).expect("create a");
        std::fs::File::create(&b).expect("create b");
        let ca = a.canonicalize().ok();
        let cb = b.canonicalize().ok();
        if ca.is_none() || cb.is_none() {
            return;
        }
        assert!(!paths_match(&ca.unwrap().to_string_lossy(), Path::new(&b)));
    }

    #[test]
    fn paths_match_nonexistent_registered_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("real.exe");
        std::fs::File::create(&file).expect("create");
        if file.canonicalize().is_err() {
            return;
        }
        assert!(!paths_match(r"C:\no\such\win2ap.exe", Path::new(&file)));
    }
}
