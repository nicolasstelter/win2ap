use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());
static NAME: &str = "win2ap-SingleInstance-{A3F2C8E1-4B9D-4F6A-9E2C-1D0B7A5E8F44}";

pub fn try_acquire() -> bool {
    use windows::Win32::Foundation::GetLastError;
    use windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::PCWSTR;

    let _guard = LOCK.lock().unwrap();
    let wide: Vec<u16> = NAME.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let h = CreateMutexW(None, true, PCWSTR::from_raw(wide.as_ptr()));
        let Ok(h) = h else {
            return false;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = windows::Win32::Foundation::CloseHandle(h);
            return false;
        }
        let _ = h;
    }
    true
}

pub fn notify_already_running() {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};

    const TEXT: &str = "win2ap is already running. Check the notification area (system tray).";
    let wide: Vec<u16> = TEXT.encode_utf16().chain(std::iter::once(0)).collect();
    let title: Vec<u16> = "win2ap"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR::from_raw(wide.as_ptr()),
            PCWSTR::from_raw(title.as_ptr()),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}