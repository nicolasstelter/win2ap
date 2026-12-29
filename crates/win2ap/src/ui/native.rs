use eframe::NativeOptions;
use egui::ViewportBuilder;

/// Windows: allow a second winit loop while the tray already runs one on another thread.
/// Drag-and-drop is off so winit does not call `OleInitialize` (conflicts with WASAPI MTA COM).
pub fn options(viewport: ViewportBuilder) -> NativeOptions {
    let viewport = viewport
        .with_drag_and_drop(false)
        .with_icon(crate::ui::icon::window_icon());
    let mut options = NativeOptions {
        viewport,
        ..Default::default()
    };
    options.event_loop_builder = Some(Box::new(|builder| {
        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        }
        #[cfg(target_os = "linux")]
        {
            use winit::platform::wayland::EventLoopBuilderExtWayland;
            builder.with_any_thread(true);
        }
    }));
    options
}
