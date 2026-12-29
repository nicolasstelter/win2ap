/// One AppUserModelID for all runs so Windows 11 does not list duplicate tray entries
/// (`target\release\win2ap.exe` vs `release\win2ap.exe`).
pub fn set_app_user_model_id() {
    use windows::core::w;
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(w!("win2ap.AudioStream"));
    }
}
