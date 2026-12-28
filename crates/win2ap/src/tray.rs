use std::path::PathBuf;
use std::process::Child;
use std::sync::Arc;

use anyhow::Context;
use tokio::runtime::Runtime;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;
use winit::platform::windows::EventLoopBuilderExtWindows;
#[cfg(windows)]
use winit::platform::windows::{WindowAttributesExtWindows, WindowExtWindows};
use winit::window::Window;
use win2ap_core::RaopReceiver;
use win2ap_core::session::{discover_receivers, StreamPhase, StreamSession};
use win2ap_core::settings::AppSettings;

use crate::ui;
use crate::win32::startup;

const ID_STOP: &str = "win2ap.menu.stop";
const ID_SETTINGS: &str = "win2ap.menu.settings";
const ID_REFRESH: &str = "win2ap.menu.refresh";
const ID_EXIT: &str = "win2ap.menu.exit";
const ID_STREAM_PREFIX: &str = "win2ap.menu.stream.";
const TOOLTIP_IDLE: &str = "Click to start streaming";
const TOOLTIP_CONNECTING: &str = "Connecting...";

struct TrayState {
    settings: AppSettings,
    session: Arc<StreamSession>,
    receivers: Vec<RaopReceiver>,
    status: String,
    idle_icon: Icon,
    streaming_icon: Icon,
    tray: Option<TrayIcon>,
    settings_process: Option<Child>,
    /// Hidden anchor so `show_in_taskbar` can surface a taskbar button on Windows.
    taskbar_window: Option<Window>,
}

struct TrayApp {
    state: TrayState,
}

impl TrayApp {
    fn poll(&mut self, event_loop: &ActiveEventLoop) {
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            handle_menu(&ev.id, &mut self.state);
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            match ev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => quick_start_stream(&mut self.state),
                TrayIconEvent::DoubleClick { .. } => quick_start_stream(&mut self.state),
                _ => {}
            }
        }

        poll_settings_process(&mut self.state);
        ensure_taskbar_window(event_loop, &mut self.state);
        sync_taskbar_window(&mut self.state);
        update_tray_icon(&self.state);
    }
}

impl ApplicationHandler for TrayApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        ensure_taskbar_window(event_loop, &mut self.state);
        self.poll(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(event, WindowEvent::CloseRequested) {
            if let Some(w) = &self.state.taskbar_window {
                let _ = w.set_visible(false);
            }
        }
        self.poll(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        self.poll(event_loop);
    }
}

pub fn run_tray() -> anyhow::Result<()> {
    apply_startup_registration(&AppSettings::load());

    let idle_icon = load_icon("tray.ico")?;
    let streaming_icon = load_icon("tray-streaming.ico")?;
    let session = Arc::new(StreamSession::new());
    let settings = AppSettings::load();

    let menu = build_menu(&settings, &[], "win2ap — starting…", session.is_active());
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip(TOOLTIP_IDLE)
        .with_icon(idle_icon.clone())
        .build()
        .context("tray icon")?;

    let mut state = TrayState {
        settings,
        session: Arc::clone(&session),
        receivers: Vec::new(),
        status: "Scanning for receivers…".into(),
        idle_icon,
        streaming_icon,
        tray: Some(tray),
        settings_process: None,
        taskbar_window: None,
    };

  refresh_receivers(&mut state);
  wire_log_watch(Arc::clone(&session));

    let event_loop = EventLoop::builder()
        .with_any_thread(true)
        .build()
        .context("event loop")?;

    let mut app = TrayApp { state };
    event_loop.run_app(&mut app)?;
    Ok(())
}

fn taskbar_title(state: &TrayState) -> String {
    if state.session.is_active() {
        format!("win2ap — {}", truncate_tooltip(&state.status))
    } else {
        "win2ap".into()
    }
}

#[cfg(windows)]
fn ensure_taskbar_window(elwt: &ActiveEventLoop, state: &mut TrayState) {
    if state.taskbar_window.is_some() {
        return;
    }
    let attrs = Window::default_attributes()
        .with_title(taskbar_title(state))
        .with_visible(false)
        .with_drag_and_drop(false)
        .with_skip_taskbar(!state.settings.show_in_taskbar);
    match elwt.create_window(attrs) {
        Ok(window) => state.taskbar_window = Some(window),
        Err(e) => tracing::warn!("taskbar anchor window: {e}"),
    }
}

#[cfg(not(windows))]
fn ensure_taskbar_window(_elwt: &ActiveEventLoop, _state: &mut TrayState) {}

fn sync_taskbar_window(state: &mut TrayState) {
    let Some(window) = state.taskbar_window.as_ref() else {
        return;
    };
    let title = taskbar_title(state);
    let _ = window.set_title(&title);
    #[cfg(windows)]
    window.set_skip_taskbar(!state.settings.show_in_taskbar);
}

fn poll_settings_process(state: &mut TrayState) {
    let Some(child) = state.settings_process.as_mut() else {
        return;
    };
    match child.try_wait() {
        Ok(Some(_status)) => {
            state.settings_process = None;
            state.settings = AppSettings::load();
            apply_startup_registration(&state.settings);
            sync_taskbar_window(state);
            rebuild_tray_menu(state);
        }
        Ok(None) => {}
        Err(_) => {
            state.settings_process = None;
        }
    }
}

fn settings_running(state: &mut TrayState) -> bool {
    let Some(child) = state.settings_process.as_mut() else {
        return false;
    };
    matches!(child.try_wait(), Ok(None))
}

fn handle_menu(id: &MenuId, state: &mut TrayState) {
    let key = id.0.as_str();
    if key == ID_STOP {
        let _ = state.session.stop();
        state.status = "Stopped".into();
        rebuild_tray_menu(state);
        return;
    }
    if key == ID_SETTINGS {
        if settings_running(state) {
            return;
        }
        state.settings_process = None;
        match ui::settings::spawn_window(
            state.session.is_active(),
            state.settings.last_receiver_host.as_deref(),
        ) {
            Ok(child) => state.settings_process = Some(child),
            Err(e) => crate::win32::dialog::error(
                "win2ap",
                &format!("Could not open settings:\n{e:#}"),
            ),
        }
        return;
    }
    if key == ID_REFRESH {
        refresh_receivers(state);
        return;
    }
    if key == ID_EXIT {
        let _ = state.session.stop();
        std::process::exit(0);
    }
    if let Some(hostport) = key.strip_prefix(ID_STREAM_PREFIX) {
        if let Some(r) = state
            .receivers
            .iter()
            .find(|r| stream_menu_key(r) == hostport)
        {
            start_stream(state, r.host.clone(), r.port, r.name.clone());
        }
    }
}

fn quick_start_stream(state: &mut TrayState) {
    if state.session.is_active() {
        return;
    }

    if state.status.starts_with("Scanning") {
        state.status = "Scanning for receivers… — try again in a moment".into();
        rebuild_tray_menu(state);
        balloon(
            "win2ap",
            "Still scanning for AirPlay receivers. Try left-click again in a moment.",
        );
        return;
    }

    if let Some(host) = state.settings.last_receiver_host.clone() {
        let port = state.settings.last_receiver_port;
        let name = state
            .settings
            .last_receiver_name
            .clone()
            .unwrap_or_else(|| host.clone());
        start_stream(state, host, port, name);
        return;
    }

    if state.receivers.is_empty() {
        state.status = "No AirPlay receivers found — try Refresh".into();
        rebuild_tray_menu(state);
        balloon(
            "win2ap",
            "No AirPlay receivers found. Check your network, then choose Refresh receivers.",
        );
        return;
    }

    if state.receivers.len() == 1 {
        let r = &state.receivers[0];
        start_stream(state, r.host.clone(), r.port, r.name.clone());
        return;
    }

    state.status = "Choose a receiver from Stream to…".into();
    rebuild_tray_menu(state);
    balloon(
        "win2ap",
        "Multiple receivers found. Right-click the tray icon and pick Stream to…",
    );
}

fn start_stream(state: &mut TrayState, host: String, port: u16, name: String) {
    if state.session.is_active() {
        let _ = state.session.stop();
    }
    state.settings.last_receiver_host = Some(host.clone());
    state.settings.last_receiver_port = port;
    state.settings.last_receiver_name = Some(name.clone());
    let _ = state.settings.save();

    let settings = state.settings.clone();
    let session = Arc::clone(&state.session);
    state.status = format!("Connecting to {name}…");
    rebuild_tray_menu(state);

    let name_pin = name.clone();
    let log_session = Arc::clone(&session);
    std::thread::spawn(move || {
        let sub = log_session.subscribe_logs();
        std::thread::spawn(move || {
            while let Ok(line) = sub.recv() {
                if line == "NEED_PIN" {
                    if let Some(pin) = ui::pin_prompt::prompt(&name_pin) {
                        let _ = log_session.submit_pin(pin);
                    }
                }
            }
        });
        let result = session.start(
            host,
            port,
            None,
            name,
            settings.mute_local_speakers,
            settings.use_virtual_output,
            settings.render_device_id.clone(),
            &settings,
            None,
        );
        if let Err(e) = result {
            let _ = session.stop();
            balloon("win2ap", &format!("{e:#}"));
        }
    });
}

fn refresh_receivers(state: &mut TrayState) {
    state.status = "Scanning for receivers…".into();
    rebuild_tray_menu(state);
    let rt = Runtime::new();
    let Ok(rt) = rt else {
        return;
    };
    match rt.block_on(discover_receivers()) {
        Ok(list) => {
            state.receivers = list;
            if state.receivers.is_empty() {
                state.status = "No AirPlay receivers found".into();
            } else if let Some(host) = &state.settings.last_receiver_host {
                let n = state
                    .settings
                    .last_receiver_name
                    .as_deref()
                    .unwrap_or(host);
                state.status = format!("Ready — last: {n}");
            } else {
                state.status = "Ready — pick a receiver".into();
            }
        }
        Err(e) => {
            state.receivers.clear();
            state.status = format!("Scan failed: {e:#}");
        }
    }
    rebuild_tray_menu(state);
}

fn rebuild_tray_menu(state: &mut TrayState) {
    let menu = build_menu(
        &state.settings,
        &state.receivers,
        &state.status,
        state.session.is_active(),
    );
    if let Some(tray) = state.tray.as_mut() {
        let _ = tray.set_menu(Some(Box::new(menu)));
    }
}

fn update_tray_icon(state: &TrayState) {
    let Some(tray) = state.tray.as_ref() else {
        return;
    };
    let phase = state.session.phase();
    let icon = if phase == StreamPhase::Streaming || phase == StreamPhase::Pairing {
        &state.streaming_icon
    } else {
        &state.idle_icon
    };
    let _ = tray.set_icon(Some(icon.clone()));
    let tooltip = match phase {
        StreamPhase::Pairing => TOOLTIP_CONNECTING.to_string(),
        StreamPhase::Streaming => truncate_tooltip(&state.status),
        _ if state.status.starts_with("Connecting") => TOOLTIP_CONNECTING.to_string(),
        _ => TOOLTIP_IDLE.to_string(),
    };
    let _ = tray.set_tooltip(Some(&tooltip));
}

fn truncate_tooltip(text: &str) -> String {
    if text.len() > 64 {
        format!("{}…", &text[..61])
    } else {
        text.to_string()
    }
}

fn menu_item(id: impl Into<MenuId>, text: impl AsRef<str>, enabled: bool) -> MenuItem {
    MenuItem::with_id(id, text, enabled, None)
}

fn build_menu(
    _settings: &AppSettings,
    receivers: &[RaopReceiver],
    status: &str,
    streaming: bool,
) -> Menu {
    let menu = Menu::new();
    let status_item = menu_item("win2ap.menu.status", status, false);
    let _ = menu.append(&status_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let devices = Submenu::new("Stream to…", true);
    if receivers.is_empty() {
        let _ = devices.append(&menu_item("win2ap.menu.none", "(no receivers found)", false));
    } else {
        for r in receivers {
            let label = format!("{}  ({})", r.name, r.host);
            let _ = devices.append(&menu_item(
                format!("{ID_STREAM_PREFIX}{}", stream_menu_key(r)),
                label,
                true,
            ));
        }
    }
    let _ = menu.append(&devices);
    let _ = menu.append(&menu_item(ID_STOP, "Stop streaming", streaming));
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&menu_item(ID_SETTINGS, "Settings…", true));
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&menu_item(ID_REFRESH, "Refresh receivers", true));
    let _ = menu.append(&menu_item(ID_EXIT, "Exit", true));
    menu
}

fn stream_menu_key(r: &RaopReceiver) -> String {
    format!("{}:{}", r.host, r.port)
}

fn load_icon(file: &str) -> anyhow::Result<Icon> {
    if let Ok(icon) = load_icon_embedded(file) {
        return Ok(icon);
    }
    let paths = [
        PathBuf::from("crates/win2ap/assets").join(file),
        PathBuf::from("assets").join(file),
    ];
    if let Some(path) = paths.into_iter().find(|p| p.is_file()) {
        return Icon::from_path(path, None).context("icon from path");
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for sub in ["assets", "Assets"] {
                let path = dir.join(sub).join(file);
                if path.is_file() {
                    return Icon::from_path(path, None).context("icon beside exe");
                }
            }
        }
    }
    anyhow::bail!("missing tray icon {file}");
}

fn load_icon_embedded(file: &str) -> anyhow::Result<Icon> {
    let bytes: &[u8] = match file {
        "tray.ico" => include_bytes!("../assets/tray.ico"),
        "tray-streaming.ico" => include_bytes!("../assets/tray-streaming.ico"),
        _ => anyhow::bail!("unknown icon {file}"),
    };
    let img = image::load_from_memory(bytes)
        .with_context(|| format!("decode {file}"))?
        .into_rgba8();
    let (width, height) = img.dimensions();
    Icon::from_rgba(img.into_raw(), width, height).context("tray Icon::from_rgba")
}

fn apply_startup_registration(settings: &AppSettings) {
    let enabled = settings.start_with_windows;
    if startup::is_enabled() != enabled {
        let _ = startup::set_enabled(enabled);
    }
}

fn wire_log_watch(session: Arc<StreamSession>) {
    std::thread::spawn(move || {
        let sub = session.subscribe_logs();
        let mut was_streaming = false;
        while let Ok(line) = sub.recv() {
            let phase = session.phase();
            if phase == StreamPhase::Streaming && !was_streaming {
                balloon("win2ap", "Streaming PC audio to Apple TV.");
                was_streaming = true;
            }
            if matches!(phase, StreamPhase::Error | StreamPhase::Idle) {
                was_streaming = false;
            }
            if line.contains("Error:") || phase == StreamPhase::Error {
                balloon(
                    "win2ap",
                    "Stream ended — stop, then start again. Try Settings → Smooth preset or higher delay.",
                );
            }
            if line == "NEED_PIN" {
                // handled in start_stream log thread
            }
        }
    });
}

fn balloon(title: &str, text: &str) {
    tracing::info!("{title}: {text}");
}