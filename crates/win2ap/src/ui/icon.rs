use std::sync::Arc;

use egui::IconData;

static WINDOW_ICON: std::sync::OnceLock<Arc<IconData>> = std::sync::OnceLock::new();

/// Tray / taskbar icon for egui windows (same artwork as the notification-area icon).
pub fn window_icon() -> Arc<IconData> {
    WINDOW_ICON
        .get_or_init(|| {
            Arc::new(
                decode_tray_ico(include_bytes!("../../assets/tray.ico"))
                    .expect("embedded tray.ico"),
            )
        })
        .clone()
}

fn decode_tray_ico(bytes: &[u8]) -> Result<IconData, image::ImageError> {
    let img = image::load_from_memory(bytes)?.into_rgba8();
    // winit on Windows uses `CreateIcon`, which is unreliable at 256×256; taskbar-sized is enough.
    let img = image::imageops::resize(
        &img,
        32,
        32,
        image::imageops::FilterType::Lanczos3,
    );
    let (width, height) = img.dimensions();
    Ok(IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}