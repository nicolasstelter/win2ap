//! Taskbar / title-bar icon for HWND-backed windows (Settings, PIN prompt).
//!
//! eframe's default path uses `GetActiveWindow` and often misses child processes;
//! we bind the executable's embedded `1 ICON` resource directly.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HANDLE, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, WM_SETICON,
};

/// Application icon resource id from `win2ap-manifest.rc` (`1 ICON ...`).
const APP_ICON_ID: *const u16 = 1 as *const u16;

pub fn hwnd_from_raw(handle: RawWindowHandle) -> Option<HWND> {
    match handle {
        RawWindowHandle::Win32(win32) => Some(HWND(win32.hwnd.get() as _)),
        _ => None,
    }
}

/// Set `ICON_BIG` and `ICON_SMALL` from the module's primary `.ico` resource.
pub fn apply_taskbar_icon(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }

    unsafe {
        let instance: HINSTANCE = match GetModuleHandleW(None) {
            Ok(h) => h.into(),
            Err(_) => return false,
        };
        let icon: HANDLE = match LoadImageW(
            Some(instance),
            windows::core::PCWSTR(APP_ICON_ID),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE,
        ) {
            Ok(h) => h,
            Err(_) => return false,
        };
        if icon.is_invalid() {
            return false;
        }
        let handle = icon.0 as isize;
        let _ = SendMessageW(
            hwnd,
            WM_SETICON,
            Some(WPARAM(ICON_BIG as usize)),
            Some(LPARAM(handle)),
        );
        let _ = SendMessageW(
            hwnd,
            WM_SETICON,
            Some(WPARAM(ICON_SMALL as usize)),
            Some(LPARAM(handle)),
        );
        true
    }
}

pub fn apply_to_eframe_frame(frame: &eframe::Frame) -> bool {
    let Ok(wh) = frame.window_handle() else {
        return false;
    };
    let Some(hwnd) = hwnd_from_raw(wh.as_raw()) else {
        return false;
    };
    apply_taskbar_icon(hwnd)
}

pub fn apply_to_creation_context(cc: &eframe::CreationContext<'_>) -> bool {
    let Ok(wh) = cc.window_handle() else {
        return false;
    };
    let Some(hwnd) = hwnd_from_raw(wh.as_raw()) else {
        return false;
    };
    apply_taskbar_icon(hwnd)
}
