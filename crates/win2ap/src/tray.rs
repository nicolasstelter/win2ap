use std::path::PathBuf;
use std::process::Child;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent, TrayIconId,
};

use std::collections::HashMap;
use win2ap_core::health::tray_message_for_health;
use win2ap_core::RaopReceiver;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
#[cfg(windows)]
use winit::platform::windows::{
    EventLoopBuilderExtWindows, WindowAttributesExtWindows, WindowExtWindows,
};
use winit::window::Window;
use winit::window::WindowId;

use win2ap_core::firewall::{
    launch_firewall_for_receive, launch_firewall_for_receiver, receive_has_inbound_rule,
};
use win2ap_core::session::{
    discover_receivers, test_connection_timeout, StreamPhase, StreamSession, StreamTarget,
};
use win2ap_core::settings::AppSettings;
use win2ap_core::speaker_id;
use win2ap_core::updater::{
    apply_update, check_for_update, is_newer_version, running_version, should_run_automatic_check,
    update_check_result_display, updater_available, UpdateCheckResult,
};
use win2ap_core::UpdateCheckStatus;
use win2ap_core::VirtualOutput;
use win2ap_core::{receive_is_active, ReceiveService};

use crate::ui;
use crate::win32::startup;

const ID_STOP: &str = "win2ap.menu.stop";
const ID_FIREWALL_HELP: &str = "win2ap.menu.firewall";
const ID_SETTINGS: &str = "win2ap.menu.settings";
const ID_REFRESH: &str = "win2ap.menu.refresh";
const ID_EXIT: &str = "win2ap.menu.exit";
const ID_CHECK_UPDATES: &str = "win2ap.menu.check_updates";
const ID_INSTALL_UPDATE: &str = "win2ap.menu.install_update";
const ID_STREAM_PREFIX: &str = "win2ap.menu.stream.";
const ID_STREAM_SELECTED: &str = "win2ap.menu.stream_selected";
const ID_RECEIVE_TOGGLE: &str = "win2ap.menu.receive_toggle";
const TOOLTIP_IDLE: &str = "Click to start streaming";
const TOOLTIP_CONNECTING: &str = "Connecting...";

pub(crate) struct TrayState {
    settings: AppSettings,
    session: Arc<StreamSession>,
    receivers: Vec<RaopReceiver>,
    status: String,
    idle_icon: Icon,
    streaming_icon: Icon,
    tray: Option<TrayIcon>,
    settings_process: Option<Child>,
    /// Hidden window (not on taskbar) so winit keeps pumping Win32 messages for the tray HWND.
    pump_window: Option<Window>,
    pending_update_check: Arc<Mutex<Option<(AppSettings, UpdateCheckResult)>>>,
    last_update_notified: Option<String>,
    active_stream_host: Arc<Mutex<Option<String>>>,
    receive: Arc<ReceiveService>,
}

#[derive(Debug)]
enum TrayWake {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
}

struct TrayApp {
    state: TrayState,
    log_wired: bool,
    pump_ready: bool,
}

impl TrayApp {
    fn tick(&mut self, _event_loop: &ActiveEventLoop) {
        poll_settings_process(&mut self.state);
        poll_pending_update_check(&mut self.state);
        sync_status_after_connect_attempt(&mut self.state);
        update_tray_icon(&mut self.state);
    }

    fn ensure_pump_window(&mut self, event_loop: &ActiveEventLoop) {
        if self.pump_ready {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title("win2ap")
            .with_inner_size(LogicalSize::new(1.0, 1.0))
            .with_visible(false)
            .with_active(false)
            .with_drag_and_drop(false);
        #[cfg(windows)]
        {
            attrs = attrs.with_skip_taskbar(true);
        }
        match event_loop.create_window(attrs) {
            Ok(w) => {
                #[cfg(windows)]
                w.set_skip_taskbar(true);
                self.state.pump_window = Some(w);
                self.pump_ready = true;
            }
            Err(e) => tracing::warn!("tray message pump window: {e}"),
        }
    }

    fn ensure_tray(&mut self) -> anyhow::Result<()> {
        if self.state.tray.is_some() {
            return Ok(());
        }
        let menu = build_menu(
            &self.state.settings,
            &self.state.receivers,
            &self.state.status,
            self.state.session.is_active(),
            receive_is_active(),
        );
        let tray = TrayIconBuilder::new()
            .with_id(TrayIconId::new("win2ap.main"))
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(TOOLTIP_IDLE)
            .with_icon(self.state.idle_icon.clone())
            .build()
            .context("tray icon")?;
        let _ = tray.set_visible(true);
        self.state.tray = Some(tray);
        Ok(())
    }

    fn handle_tray_event(&mut self, ev: TrayIconEvent) {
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
}

impl ApplicationHandler<TrayWake> for TrayApp {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if cause != StartCause::Init {
            return;
        }
        self.ensure_pump_window(event_loop);
        if let Err(e) = self.ensure_tray() {
            tracing::error!("tray icon: {e:#}");
        }
        refresh_receivers(&mut self.state);
        if !self.log_wired {
            wire_log_watch(
                Arc::clone(&self.state.session),
                Arc::clone(&self.state.active_stream_host),
            );
            self.log_wired = true;
        }
        maybe_start_automatic_update_check(&mut self.state);
        self.tick(event_loop);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.tick(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.tick(event_loop);
        let next = Instant::now() + Duration::from_millis(400);
        event_loop.set_control_flow(ControlFlow::WaitUntil(next));
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: TrayWake) {
        match event {
            TrayWake::Menu(ev) => handle_menu(&ev.id, &mut self.state),
            TrayWake::Tray(ev) => self.handle_tray_event(ev),
        }
        self.tick(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        _event: WindowEvent,
    ) {
        self.tick(event_loop);
    }
}

pub fn run_tray() -> anyhow::Result<()> {
    let mut settings = AppSettings::load();
    apply_startup_registration(&settings);
    maybe_audio_routing_onboarding(&mut settings);

    let active_stream_host = Arc::new(Mutex::new(None::<String>));

    let idle_icon = load_icon("tray.ico")?;
    let streaming_icon = load_icon("tray-streaming.ico")?;
    let session = Arc::new(StreamSession::new());
    let state = TrayState {
        settings,
        session: Arc::clone(&session),
        receivers: Vec::new(),
        status: "Scanning for receivers…".into(),
        idle_icon,
        streaming_icon,
        tray: None,
        settings_process: None,
        pump_window: None,
        pending_update_check: Arc::new(Mutex::new(None)),
        last_update_notified: None,
        active_stream_host: Arc::clone(&active_stream_host),
        receive: Arc::new(ReceiveService::new()),
    };

    let event_loop = EventLoop::<TrayWake>::with_user_event()
        .with_any_thread(true)
        .build()
        .context("event loop")?;

    let proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |event| {
        let _ = proxy.send_event(TrayWake::Tray(event));
    }));
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = proxy.send_event(TrayWake::Menu(event));
    }));

    let mut app = TrayApp {
        state,
        log_wired: false,
        pump_ready: false,
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

fn ensure_tray_icon_visible(state: &mut TrayState) {
    if let Some(tray) = state.tray.as_mut() {
        let _ = tray.set_visible(true);
    }
}

fn poll_settings_process(state: &mut TrayState) {
    let Some(child) = state.settings_process.as_mut() else {
        return;
    };
    match child.try_wait() {
        Ok(Some(_status)) => {
            state.settings_process = None;
            let was_streaming = state.session.is_active();
            state.settings = AppSettings::load();
            apply_startup_registration(&state.settings);
            if was_streaming {
                balloon(
                    "win2ap",
                    "Settings saved. Stop streaming, then start again so quality and delay apply.",
                );
            }
            ensure_tray_icon_visible(state);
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
        *state.active_stream_host.lock().unwrap() = None;
        state.status = "Stopped".into();
        rebuild_tray_menu(state);
        return;
    }
    if key == ID_FIREWALL_HELP {
        if let Some(host) = firewall_menu_host(state) {
            run_tray_firewall_setup(&host);
        }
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
            Err(e) => {
                crate::win32::dialog::error("win2ap", &format!("Could not open settings:\n{e:#}"))
            }
        }
        return;
    }
    if key == ID_CHECK_UPDATES {
        run_manual_update_check(state);
        return;
    }
    if key == ID_INSTALL_UPDATE {
        try_install_offered_update(state);
        return;
    }
    if key == ID_REFRESH {
        refresh_receivers(state);
        return;
    }
    if key == ID_RECEIVE_TOGGLE {
        toggle_receive(state);
        return;
    }
    if key == ID_EXIT {
        state.receive.stop();
        let _ = state.session.stop();
        std::process::exit(0);
    }
    if key == ID_STREAM_SELECTED {
        start_selected_streams(state);
        return;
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
    if state.session.is_active() || state.status.starts_with("Connecting") {
        return;
    }

    if state.status.starts_with("Scanning") {
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(400));
            if !state.status.starts_with("Scanning") {
                break;
            }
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
    }

    if let (Some(host), port) = (
        state.settings.last_receiver_host.as_deref(),
        state.settings.last_receiver_port,
    ) {
        if let Some(r) = state
            .receivers
            .iter()
            .find(|r| r.host == host && r.port == port)
        {
            start_stream(state, r.host.clone(), r.port, r.name.clone());
            return;
        }
        if let Ok(true) = test_connection_timeout(host, port, Duration::from_secs(3)) {
            let name = state
                .settings
                .last_receiver_name
                .clone()
                .unwrap_or_else(|| host.to_string());
            tracing::info!(
                "Quick-start: receiver not in mDNS scan, connecting to saved address {host}:{port}"
            );
            start_stream(state, host.to_string(), port, name);
            return;
        }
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

fn start_selected_streams(state: &mut TrayState) {
    state.settings = AppSettings::load();
    let picked = state.settings.selected_stream_targets(&state.receivers);
    if picked.len() < 2 {
        balloon(
            "win2ap",
            "Select at least two speakers in Settings → Multi-speaker, then try again.",
        );
        return;
    }
    if state.session.is_active() {
        let _ = state.session.stop();
    }
    *state.active_stream_host.lock().unwrap() = None;
    state.status = format!("Connecting to {} speakers…", picked.len());
    rebuild_tray_menu(state);

    let settings = state.settings.clone();
    let session = Arc::clone(&state.session);
    let discovery_hint = state.receivers.clone();
    std::thread::spawn(move || {
        wire_multi_pin_prompts(&session);
        let mut targets = Vec::new();
        let pins = HashMap::new();
        for (speaker, host, port) in picked {
            targets.push(StreamTarget {
                speaker_id: speaker.id.clone(),
                host: host.clone(),
                port,
                name: speaker.display_name.clone(),
                profile: settings.profile_for_speaker(&speaker),
            });
        }
        let hint = discovery_hint.as_slice();
        if let Err(e) = session.start_multi(
            targets,
            pins,
            settings.mute_local_speakers,
            settings.use_virtual_output,
            settings.render_device_id.clone(),
            &settings,
            Some(hint),
        ) {
            let _ = session.stop();
            balloon("win2ap", &format!("{e:#}"));
        }
    });
}

fn wire_multi_pin_prompts(session: &Arc<StreamSession>) {
    let sub = session.subscribe_logs();
    let session_c = Arc::clone(session);
    std::thread::spawn(move || {
        while let Ok(line) = sub.recv() {
            if line.contains("NEED_PIN") {
                let (speaker_label, speaker_id_opt) = parse_output_from_log(&line);
                if let Some(pin) = ui::pin_prompt::prompt(&speaker_label) {
                    let settings = AppSettings::load();
                    let id = speaker_id_opt.or_else(|| {
                        settings
                            .speakers
                            .iter()
                            .find(|r| r.display_name == speaker_label)
                            .map(|r| r.id.clone())
                    });
                    if let Some(id) = id {
                        let _ = session_c.submit_pin_for_speaker(&id, pin);
                    } else {
                        let _ = session_c.submit_pin(pin);
                    }
                } else {
                    let _ = session_c.stop();
                }
            }
        }
    });
}

fn parse_output_from_log(line: &str) -> (String, Option<String>) {
    if let Some(rest) = line.strip_prefix('[') {
        if let Some((name, _)) = rest.split_once(']') {
            if let Some(hostport) = name.split_once(" @ ") {
                return (hostport.0.to_string(), Some(hostport.1.to_string()));
            }
            return (name.to_string(), None);
        }
    }
    let tag = line
        .find("output=")
        .map(|i| (i, "output="))
        .or_else(|| line.find("speaker=").map(|i| (i, "speaker=")))
        .or_else(|| line.find("room=").map(|i| (i, "room=")));
    if let Some((idx, prefix)) = tag {
        let tail = &line[idx + prefix.len()..];
        let name = tail
            .split_whitespace()
            .next()
            .unwrap_or("Receiver")
            .to_string();
        return (name, None);
    }
    ("Receiver".into(), None)
}

fn start_stream(state: &mut TrayState, host: String, port: u16, name: String) {
    if state.session.is_active() {
        let _ = state.session.stop();
    }
    *state.active_stream_host.lock().unwrap() = Some(host.clone());
    state.settings = AppSettings::load();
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
    let discovery_hint = state.receivers.clone();
    std::thread::spawn(move || {
        let sub = log_session.subscribe_logs();
        std::thread::spawn(move || {
            while let Ok(line) = sub.recv() {
                if line.contains("NEED_PIN") {
                    if let Some(pin) = ui::pin_prompt::prompt(&name_pin) {
                        let _ = log_session.submit_pin(pin);
                    } else {
                        let _ = log_session.stop();
                    }
                }
            }
        });
        let hint = discovery_hint.as_slice();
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
            Some(hint),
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
            state.settings.merge_discovered_receivers(&state.receivers);
            if let Some(dupes) = state.settings.duplicate_display_names().first() {
                state.status =
                    format!("Warning: duplicate receiver name “{dupes}” — rename in the Home app");
            }
            let _ = state.settings.save();
            set_idle_ready_status(state);
        }
        Err(e) => {
            state.receivers.clear();
            state.status = format!("Scan failed: {e:#}");
        }
    }
    rebuild_tray_menu(state);
}

fn set_idle_ready_status(state: &mut TrayState) {
    if state.receivers.is_empty() {
        state.status = "No AirPlay receivers found".into();
    } else if let Some(host) = &state.settings.last_receiver_host {
        let n = state.settings.last_receiver_name.as_deref().unwrap_or(host);
        state.status = format!("Ready — last: {n}");
    } else {
        state.status = "Ready — pick a receiver".into();
    }
}

fn sync_status_after_connect_attempt(state: &mut TrayState) {
    if !state.status.starts_with("Connecting") || state.session.is_active() {
        return;
    }
    let phase = state.session.phase();
    if matches!(phase, StreamPhase::Idle | StreamPhase::Error) {
        set_idle_ready_status(state);
        rebuild_tray_menu(state);
    }
}

fn toggle_receive(state: &mut TrayState) {
    state.settings = AppSettings::load();
    if receive_is_active() {
        state.receive.stop();
        state.status = "Receive mode off".into();
        balloon("win2ap", "Stopped receiving from iPhone.");
    } else if state.session.is_active() {
        balloon(
            "win2ap",
            "Stop streaming to speakers/TV before receiving from iPhone.",
        );
    } else {
        match state
            .receive
            .try_start_when_outbound_idle(&state.settings, false)
        {
            Ok(()) => {
                let name = state.receive.status().display_name;
                state.status = format!("Receiving as \"{name}\"");
                if !receive_has_inbound_rule() {
                    let _ = launch_firewall_for_receive();
                }
                balloon(
                    "win2ap",
                    "Receive on — pick this PC from AirPlay on your iPhone. \
                     Allow win2ap in Firewall if prompted. PIN may appear in stream.log.",
                );
            }
            Err(e) => balloon("win2ap", &format!("{e:#}")),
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
        receive_is_active(),
    );
    if let Some(tray) = state.tray.as_mut() {
        let _ = tray.set_menu(Some(Box::new(menu)));
    }
}

fn update_tray_icon(state: &mut TrayState) {
    ensure_tray_icon_visible(state);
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
        _ if idle_status_tooltip(&state.status) => truncate_tooltip(&state.status),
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

fn idle_status_tooltip(status: &str) -> bool {
    !status.starts_with("Ready —") && status != "Stopped"
}

fn menu_item(id: impl Into<MenuId>, text: impl AsRef<str>, enabled: bool) -> MenuItem {
    MenuItem::with_id(id, text, enabled, None)
}

fn build_menu(
    settings: &AppSettings,
    receivers: &[RaopReceiver],
    status: &str,
    streaming: bool,
    receiving: bool,
) -> Menu {
    let menu = Menu::new();
    let status_item = menu_item("win2ap.menu.status", status, false);
    let _ = menu.append(&status_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let devices = Submenu::new("Stream to…", true);
    let selected_count = settings
        .speakers
        .iter()
        .filter(|r| r.selected && !r.hidden)
        .count();
    if selected_count >= 2 {
        let _ = devices.append(&menu_item(
            ID_STREAM_SELECTED,
            format!("Play selected speakers ({selected_count})"),
            !streaming,
        ));
        let _ = devices.append(&PredefinedMenuItem::separator());
    }
    if receivers.is_empty() {
        let _ = devices.append(&menu_item(
            "win2ap.menu.none",
            "(no receivers found)",
            false,
        ));
    } else {
        for r in receivers {
            let id = speaker_id(&r.host, r.port);
            let selected = settings.speakers.iter().any(|x| x.id == id && x.selected);
            let prefix = if selected { "✓ " } else { "" };
            let label = format!("{prefix}{}  ({})", r.name, r.host);
            let _ = devices.append(&menu_item(
                format!("{ID_STREAM_PREFIX}{}", stream_menu_key(r)),
                label,
                true,
            ));
        }
    }
    let _ = menu.append(&devices);
    let receive_label = if receiving {
        "Stop receiving from iPhone"
    } else {
        "Receive from iPhone…"
    };
    let _ = menu.append(&menu_item(
        ID_RECEIVE_TOGGLE,
        receive_label,
        !streaming || receiving,
    ));
    let _ = menu.append(&menu_item(ID_STOP, "Stop streaming", streaming));
    let firewall_host = streaming
        .then(|| settings.last_receiver_host.as_deref())
        .flatten();
    let _ = menu.append(&menu_item(
        ID_FIREWALL_HELP,
        "No sound on TV? Allow in Windows Firewall…",
        firewall_host.is_some(),
    ));
    let _ = menu.append(&PredefinedMenuItem::separator());
    if updater_available() {
        let _ = menu.append(&menu_item(ID_CHECK_UPDATES, "Check for updates…", true));
        let install_label = settings
            .update_offered_version
            .as_ref()
            .filter(|v| is_newer_version(v, &running_version()))
            .map(|v| format!("Install update {v}…"))
            .unwrap_or_else(|| "Install update…".into());
        let _ = menu.append(&menu_item(
            ID_INSTALL_UPDATE,
            install_label,
            update_offer_available(settings),
        ));
        let _ = menu.append(&PredefinedMenuItem::separator());
    }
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

fn update_offer_available(settings: &AppSettings) -> bool {
    settings
        .update_offered_version
        .as_ref()
        .is_some_and(|v| is_newer_version(v, &running_version()))
}

fn maybe_start_automatic_update_check(state: &mut TrayState) {
    if !updater_available() || !should_run_automatic_check(&state.settings) {
        return;
    }
    if state.pending_update_check.lock().unwrap().is_some() {
        return;
    }
    let pending = Arc::clone(&state.pending_update_check);
    let mut settings = state.settings.clone();
    std::thread::spawn(move || {
        let result = check_for_update(&mut settings);
        *pending.lock().unwrap() = Some((settings, result));
    });
}

fn poll_pending_update_check(state: &mut TrayState) {
    let done = state.pending_update_check.lock().unwrap().take();
    let Some((settings, result)) = done else {
        return;
    };
    state.settings = settings;
    process_update_check_result(state, &result, true);
}

fn run_manual_update_check(state: &mut TrayState) {
    if !updater_available() {
        crate::win32::dialog::info("win2ap", "Updates are available for the installed app.");
        return;
    }
    let mut settings = state.settings.clone();
    let result = check_for_update(&mut settings);
    state.settings = settings;
    process_update_check_result(state, &result, false);
    crate::win32::dialog::info("win2ap", &update_check_result_display(&result));
}

fn process_update_check_result(state: &mut TrayState, result: &UpdateCheckResult, from_auto: bool) {
    if result.status != UpdateCheckStatus::UpdateAvailable {
        if !from_auto {
            rebuild_tray_menu(state);
        }
        return;
    }
    let Some(ver) = result.latest_version.as_ref() else {
        return;
    };
    if state.last_update_notified.as_deref() == Some(ver.as_str()) {
        rebuild_tray_menu(state);
        return;
    }
    state.last_update_notified = Some(ver.clone());
    balloon(
        "win2ap",
        &format!(
            "Update {ver} is available. Right-click the tray icon → Install update, or open Settings → Updates."
        ),
    );
    rebuild_tray_menu(state);
}

fn try_install_offered_update(state: &mut TrayState) {
    if !updater_available() {
        return;
    }
    if state.session.is_active() {
        crate::win32::dialog::error(
            "win2ap",
            "Stop streaming before installing an update.\n\nChoose Stop streaming from the menu, then try again.",
        );
        return;
    }
    if !update_offer_available(&state.settings) {
        let mut settings = state.settings.clone();
        let result = check_for_update(&mut settings);
        state.settings = settings;
        if result.status != UpdateCheckStatus::UpdateAvailable {
            crate::win32::dialog::info("win2ap", &update_check_result_display(&result));
            return;
        }
    }
    let offered = state
        .settings
        .update_offered_version
        .clone()
        .unwrap_or_default();
    let body = format!(
        "Install win2ap {offered} now?\n\nThe app will close briefly while the update installs, then restart."
    );
    if !crate::win32::dialog::confirm("win2ap — Install update", &body) {
        return;
    }
    let mut settings = state.settings.clone();
    let result = check_for_update(&mut settings);
    state.settings = settings;
    let Some(manifest) = result.manifest else {
        crate::win32::dialog::error("win2ap", &update_check_result_display(&result));
        return;
    };
    if let Err(e) = apply_update(&manifest) {
        crate::win32::dialog::error("win2ap", &format!("Update failed:\n{e:#}"));
    }
}

fn apply_startup_registration(settings: &AppSettings) {
    let enabled = settings.start_with_windows;
    if startup::is_enabled() != enabled {
        let _ = startup::set_enabled(enabled);
    }
}

fn firewall_menu_host(state: &TrayState) -> Option<String> {
    state
        .active_stream_host
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .or_else(|| state.settings.last_receiver_host.clone())
}

fn run_tray_firewall_setup(host: &str) {
    match launch_firewall_for_receiver(host) {
        Ok(()) => {
            let mut settings = AppSettings::load();
            settings.note_firewall_allowed(host);
            let _ = settings.save();
            crate::win32::dialog::info(
                "win2ap",
                "If Windows asked for permission, choose Yes.\r\n\r\n\
                 Your TV sends timing data back to this PC; Windows Firewall must allow that UDP traffic for sound.",
            );
        }
        Err(e) => {
            crate::win32::dialog::error("win2ap", &format!("Could not start firewall setup:\n{e}"))
        }
    }
}

fn offer_firewall_prompt(host: &str) {
    let mut settings = AppSettings::load();
    if !settings.should_offer_firewall(host) {
        return;
    }
    let label = settings
        .last_receiver_name
        .as_deref()
        .filter(|n| !n.is_empty())
        .unwrap_or(host);
    let body = format!(
        "Windows may block audio from {label} until win2ap can receive timing data back from it.\r\n\r\n\
         Allow this once? (Administrator approval may be required.)"
    );
    if crate::win32::dialog::confirm("win2ap — Windows Firewall", &body) {
        match launch_firewall_for_receiver(host) {
            Ok(()) => settings.note_firewall_allowed(host),
            Err(e) => tracing::warn!("firewall setup: {e}"),
        }
    } else {
        settings.decline_firewall_for(host);
    }
    let _ = settings.save();
}

fn wire_log_watch(session: Arc<StreamSession>, active_stream_host: Arc<Mutex<Option<String>>>) {
    std::thread::spawn(move || {
        let sub = session.subscribe_logs();
        let mut was_streaming = false;
        while let Ok(line) = sub.recv() {
            let phase = session.phase();
            if phase == StreamPhase::Streaming && !was_streaming {
                if let Ok(guard) = active_stream_host.lock() {
                    if let Some(host) = guard.as_deref() {
                        offer_firewall_prompt(host);
                    }
                }
                balloon("win2ap", "Streaming PC audio to Apple TV.");
                was_streaming = true;
            }
            if matches!(phase, StreamPhase::Error | StreamPhase::Idle) {
                was_streaming = false;
                if let Ok(mut guard) = active_stream_host.lock() {
                    *guard = None;
                }
            }
            if let Some(msg) = tray_message_for_health(&line) {
                balloon("win2ap", &msg);
            }
            if line.contains("Error:") || phase == StreamPhase::Error {
                balloon(
                    "win2ap",
                    "Stream ended — stop, then start again (like toggling AirPlay). \
                     If it keeps failing, try Settings → Smooth preset or a slightly higher delay.",
                );
            }
            if line.contains("NEED_PIN") {
                // handled in start_stream log thread
            }
        }
    });
}

fn balloon(title: &str, text: &str) {
    tracing::info!("{title}: {text}");
}

fn maybe_audio_routing_onboarding(settings: &mut AppSettings) {
    if settings.audio_routing_onboarding_dismissed || !settings.use_virtual_output {
        return;
    }
    let cable_ok = VirtualOutput::find_virtual_cable().ok().flatten().is_some();
    if cable_ok {
        return;
    }
    balloon(
        "win2ap",
        "Install VB-Audio Virtual Cable for system audio routing (Settings has the download link).",
    );
    crate::win32::dialog::info(
        "Recommended: VB-Audio Virtual Cable",
        "win2ap routes PC audio best through VB-Audio Virtual Cable (free, separate install from vb-audio.com/Cable).\r\n\r\n\
         You can also switch to loopback mode in Settings if you prefer not to install it.\r\n\r\n\
         OK dismisses this message.",
    );
    settings.audio_routing_onboarding_dismissed = true;
    let _ = settings.save();
}
