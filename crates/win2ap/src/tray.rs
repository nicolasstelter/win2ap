use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use tokio::runtime::Runtime;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};
use winit::event::Event;
use winit::event_loop::{ControlFlow, EventLoop};
use winit::platform::windows::EventLoopBuilderExtWindows;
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

struct TrayState {
    settings: AppSettings,
    session: Arc<StreamSession>,
    receivers: Vec<RaopReceiver>,
    status: String,
    idle_icon: Icon,
    streaming_icon: Icon,
    tray: Option<TrayIcon>,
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
        .with_tooltip("win2ap")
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
    };

  refresh_receivers(&mut state);
  wire_log_watch(Arc::clone(&session));

    let event_loop = EventLoop::builder()
        .with_any_thread(true)
        .build()
        .context("event loop")?;

    event_loop.run(move |event, elwt| {
        elwt.set_control_flow(ControlFlow::Wait);

        if let Event::WindowEvent { event: e, .. } = event {
            let _ = e;
        }

        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            handle_menu(&ev.id, &mut state);
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::DoubleClick { .. } = ev {
                double_click(&mut state);
            }
        }

        update_tray_icon(&state);
    })?;
    Ok(())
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
        if let Some(s) = ui::settings::open(
            &state.settings,
            state.session.is_active(),
            state.settings.last_receiver_host.as_deref(),
        ) {
            state.settings = s;
            apply_startup_registration(&state.settings);
            let _ = state.settings.save();
        }
        rebuild_tray_menu(state);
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

fn double_click(state: &mut TrayState) {
    if state.session.is_active() {
        let _ = state.session.stop();
        state.status = "Stopped".into();
        rebuild_tray_menu(state);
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
    if state.receivers.len() == 1 {
        let r = &state.receivers[0];
        start_stream(state, r.host.clone(), r.port, r.name.clone());
    }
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
    let short = if state.status.len() > 64 {
        format!("{}…", &state.status[..61])
    } else {
        state.status.clone()
    };
    let _ = tray.set_tooltip(Some(&short));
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