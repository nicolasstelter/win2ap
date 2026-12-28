pub fn info(title: &str, text: &str) {
    message(title, text, true);
}

pub fn error(title: &str, text: &str) {
    message(title, text, false);
}

fn message(title: &str, text: &str, info: bool) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK};

    let text_wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let title_wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR::from_raw(text_wide.as_ptr()),
            PCWSTR::from_raw(title_wide.as_ptr()),
            MB_OK | if info { MB_ICONINFORMATION } else { MB_ICONERROR },
        );
    }
}