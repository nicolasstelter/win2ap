use std::process::{Child, Command};
use std::sync::mpsc;

use win2ap_core::firewall::{
    launch_firewall_for_receive, launch_firewall_for_receiver, receive_has_inbound_rule,
};
use win2ap_core::list_render_devices;
use win2ap_core::paths::AppPaths;
use win2ap_core::profile::StreamingProfileResolver;
use win2ap_core::settings::{AppSettings, UpdateCheckMode};
use win2ap_core::updater::{
    apply_update, check_for_update, is_newer_version, running_version, update_check_result_display,
    updater_available, UpdateManifest,
};
use win2ap_core::FirewallHostStatus;
use win2ap_core::ReceiveService;
use win2ap_core::UpdateCheckStatus;
use win2ap_core::VirtualOutput;

/// Runs the settings UI on this process's main thread (`win2ap settings` CLI).
pub fn run_main(args: &[String]) -> i32 {
    crate::win32::app_id::set_app_user_model_id();

    let mut streaming_active = false;
    let mut firewall_host = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--streaming" => streaming_active = true,
            "--firewall-host" if i + 1 < args.len() => {
                i += 1;
                firewall_host = Some(args[i].clone());
            }
            other => {
                eprintln!("Unknown option: {other}");
                return 1;
            }
        }
        i += 1;
    }

    let (tx, rx) = mpsc::channel();
    let draft = AppSettings::load();
    let options = super::native::options(
        egui::ViewportBuilder::default()
            .with_inner_size([440.0, 560.0])
            .with_taskbar(true),
    );

    if let Err(e) = eframe::run_native(
        "win2ap — Settings",
        options,
        Box::new(move |cc| {
            #[cfg(windows)]
            crate::win32::window_icon::apply_to_creation_context(cc);
            let tray = crate::win32::tray_icon_settings::read_visibility();
            Ok(Box::new(SettingsApp {
                draft,
                streaming_active,
                firewall_host,
                tx: Some(tx),
                devices: None,
                cable_ok: None,
                tray_icon_registered: tray.registered,
                tray_icon_promoted: tray.promoted,
                tray_icon_message: None,
                taskbar_icon_applied: false,
                update_status: None,
                update_manifest: None,
                update_busy: false,
                firewall_message: None,
                firewall_status: None,
                firewall_status_checked_for: None,
            }))
        }),
    ) {
        eprintln!("settings window failed: {e:#}");
        return 1;
    }

    match rx.recv() {
        Ok(Some(saved)) => saved.save().map(|()| 0).unwrap_or(1),
        Ok(None) | Err(_) => 0,
    }
}

/// Opens settings in a new process so egui/winit own the main thread (tray keeps its loop).
pub fn spawn_window(streaming_active: bool, firewall_host: Option<&str>) -> Result<Child, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(exe);
    cmd.arg("settings");
    if streaming_active {
        cmd.arg("--streaming");
    }
    if let Some(host) = firewall_host {
        cmd.arg("--firewall-host").arg(host);
    }
    cmd.spawn().map_err(|e| e.to_string())
}

struct SettingsApp {
    draft: AppSettings,
    streaming_active: bool,
    firewall_host: Option<String>,
    devices: Option<Vec<win2ap_core::RenderDevice>>,
    cable_ok: Option<bool>,
    tx: Option<mpsc::Sender<Option<AppSettings>>>,
    tray_icon_registered: bool,
    tray_icon_promoted: bool,
    tray_icon_message: Option<String>,
    taskbar_icon_applied: bool,
    update_status: Option<String>,
    update_manifest: Option<UpdateManifest>,
    update_busy: bool,
    firewall_message: Option<(egui::Color32, String)>,
    firewall_status: Option<FirewallHostStatus>,
    firewall_status_checked_for: Option<String>,
}

impl SettingsApp {
    fn effective_firewall_host(&self) -> Option<&str> {
        self.firewall_host
            .as_deref()
            .or(self.draft.last_receiver_host.as_deref())
    }

    fn ensure_firewall_status(&mut self) {
        let Some(host) = self.effective_firewall_host().map(|h| h.to_string()) else {
            return;
        };
        if self.firewall_status_checked_for.as_deref() == Some(host.as_str()) {
            return;
        }
        self.firewall_status = Some(self.draft.firewall_status_for_host(&host));
        self.firewall_status_checked_for = Some(host);
    }

    fn ensure_audio_lists(&mut self) {
        if self.devices.is_some() {
            return;
        }
        self.devices = Some(list_render_devices().unwrap_or_default());
        self.cable_ok = Some(VirtualOutput::find_virtual_cable().ok().flatten().is_some());
    }

    fn refresh_tray_icon_visibility(&mut self) {
        let tray = crate::win32::tray_icon_settings::read_visibility();
        self.tray_icon_registered = tray.registered;
        self.tray_icon_promoted = tray.promoted;
    }

    fn apply_tray_icon_promoted(&mut self, promoted: bool) -> bool {
        match crate::win32::tray_icon_settings::set_promoted(promoted) {
            Ok(()) => {
                self.tray_icon_promoted = promoted;
                self.tray_icon_message = None;
                true
            }
            Err(e) => {
                self.tray_icon_message = Some(e);
                false
            }
        }
    }

    fn run_update_check(&mut self) {
        self.update_busy = true;
        let result = check_for_update(&mut self.draft);
        let _ = self.draft.save();
        self.update_manifest = result.manifest.clone();
        self.update_status = Some(update_check_result_display(&result));
        self.update_busy = false;
    }

    fn try_install_update(&mut self) {
        if self.streaming_active {
            self.update_status =
                Some("Stop streaming from the tray, then install the update.".into());
            return;
        }
        if !crate::win32::dialog::confirm(
            "Install update",
            "Install the offered update now?\n\nwin2ap will close briefly, then restart.",
        ) {
            return;
        }
        self.update_busy = true;
        let result = check_for_update(&mut self.draft);
        let _ = self.draft.save();
        if result.status != UpdateCheckStatus::UpdateAvailable {
            self.update_status = Some(update_check_result_display(&result));
            self.update_busy = false;
            return;
        }
        let Some(manifest) = result.manifest else {
            self.update_status = Some("Update information is unavailable.".into());
            self.update_busy = false;
            return;
        };
        if let Err(e) = apply_update(&manifest) {
            self.update_status = Some(format!("Update failed: {e:#}"));
            self.update_busy = false;
        }
    }
}

impl SettingsApp {
    fn finish(&mut self, ctx: &egui::Context, value: Option<AppSettings>) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(value);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl Drop for SettingsApp {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(None);
        }
    }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if !self.taskbar_icon_applied {
            self.taskbar_icon_applied = crate::win32::window_icon::apply_to_eframe_frame(frame);
        }

        self.ensure_audio_lists();
        let cable_ok = self.cable_ok.unwrap_or(false);
        let devices = self.devices.clone().unwrap_or_default();
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Streaming");
                ui.horizontal(|ui| {
                    ui.label("Quality preset");
                    egui::ComboBox::from_id_salt("preset")
                        .selected_text(&self.draft.streaming_quality_preset)
                        .show_ui(ui, |ui| {
                            for p in ["balanced", "fidelity", "stable"] {
                                ui.selectable_value(
                                    &mut self.draft.streaming_quality_preset,
                                    p.to_string(),
                                    preset_label(p),
                                );
                            }
                        });
                });
                ui.add(
                    egui::Slider::new(
                        &mut self.draft.playback_delay_ms,
                        StreamingProfileResolver::MIN_DELAY_MS
                            ..=StreamingProfileResolver::MAX_DELAY_MS,
                    )
                    .text("Playback delay (ms)"),
                );
                ui.label(
                    egui::RichText::new(preset_help(&self.draft.streaming_quality_preset))
                        .small()
                        .weak(),
                );
                ui.label(
                    egui::RichText::new(
                        "Playback delay helps lip-sync with TV video. \
                     win2ap auto-tunes buffering for this PC in the background — \
                     you usually do not need to change these.",
                    )
                    .small()
                    .weak(),
                );

                ui.separator();
                ui.heading("Multi-speaker");
                ui.label(
                    egui::RichText::new(
                        "Playing to multiple speakers at once may be slightly out of sync. \
                     Use Apple Home stereo pairs as one speaker when you need matched channels.",
                    )
                    .small()
                    .weak(),
                );
                if self.draft.speakers.is_empty() {
                    ui.label("Refresh receivers in the tray menu to list speakers here.");
                } else {
                    for speaker in &mut self.draft.speakers {
                        if speaker.hidden {
                            continue;
                        }
                        ui.checkbox(&mut speaker.selected, &speaker.display_name);
                    }
                }

                ui.separator();
                ui.heading("Audio");
                ui.checkbox(
                    &mut self.draft.mute_local_speakers,
                    "Mute local speakers while streaming",
                );
                ui.radio_value(
                    &mut self.draft.use_virtual_output,
                    true,
                    "Virtual output (VB-Cable)",
                );
                ui.radio_value(
                    &mut self.draft.use_virtual_output,
                    false,
                    "Direct loopback capture",
                );
                if self.draft.use_virtual_output {
                    if cable_ok {
                        ui.label("VB-Audio Virtual Cable detected.");
                    } else {
                        ui.colored_label(
                            egui::Color32::YELLOW,
                            "VB-Cable not found — install from vb-audio.com/Cable",
                        );
                        if ui.link("Open VB-Cable download").clicked() {
                            let _ = open::that("https://vb-audio.com/Cable/");
                        }
                    }
                }
                ui.label("Capture device (direct mode only):");
                egui::ScrollArea::vertical()
                    .max_height(120.0)
                    .show(ui, |ui| {
                        if ui
                            .selectable_label(
                                self.draft.render_device_id.is_none(),
                                "Windows default output",
                            )
                            .clicked()
                        {
                            self.draft.render_device_id = None;
                        }
                        for d in &devices {
                            let selected =
                                self.draft.render_device_id.as_deref() == Some(d.id.as_str());
                            if ui.selectable_label(selected, &d.name).clicked() {
                                self.draft.render_device_id = Some(d.id.clone());
                            }
                        }
                    });

                ui.separator();
                ui.heading("Receive from iPhone");
                ui.label(
                egui::RichText::new(
                    "Audio only in v1 — not screen mirroring. Exposes this PC on your home Wi‑Fi; \
                     use the tray menu to start or stop. Cannot run while streaming to a TV.",
                )
                .small()
                .weak(),
            );
                let mut name_buf = self.draft.receive.display_name.clone().unwrap_or_default();
                ui.label("AirPlay display name");
                if ui.text_edit_singleline(&mut name_buf).changed() {
                    self.draft.receive.display_name = if name_buf.trim().is_empty() {
                        None
                    } else {
                        Some(name_buf.trim().to_owned())
                    };
                }
                if let Ok(devices) = list_render_devices() {
                    let selected = self
                        .draft
                        .receive
                        .output_device_id
                        .as_deref()
                        .and_then(|id| devices.iter().find(|d| d.id == id).map(|d| d.name.as_str()))
                        .unwrap_or("Windows default output");
                    egui::ComboBox::from_label("Playback output while receiving")
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_value(
                                    &mut self.draft.receive.output_device_id,
                                    None,
                                    "Windows default output",
                                )
                                .clicked()
                            {}
                            for d in &devices {
                                ui.selectable_value(
                                    &mut self.draft.receive.output_device_id,
                                    Some(d.id.clone()),
                                    &d.name,
                                );
                            }
                        });
                }
                let receive_fw = if receive_has_inbound_rule() {
                    "Windows Firewall: receive rule present (Private network)"
                } else {
                    "Windows Firewall: receive rule not set — allow below if iPhone cannot connect"
                };
                ui.label(egui::RichText::new(receive_fw).small().weak());
                if ui
                    .button("Allow receive mode in Windows Firewall…")
                    .clicked()
                {
                    match launch_firewall_for_receive() {
                        Ok(()) => {
                            self.firewall_message = Some((
                                egui::Color32::GREEN,
                                "If Windows asked for permission, choose Yes (Private network)."
                                    .into(),
                            ));
                        }
                        Err(e) => {
                            self.firewall_message = Some((egui::Color32::LIGHT_RED, e));
                        }
                    }
                }
                if ui.button("Clear paired iPhones / senders").clicked() {
                    if let Err(e) = ReceiveService::new().clear_pairings() {
                        self.firewall_message = Some((egui::Color32::LIGHT_RED, format!("{e:#}")));
                    } else {
                        self.firewall_message = Some((
                            egui::Color32::GREEN,
                            "Cleared receive pairings — next connection will pair again.".into(),
                        ));
                    }
                }

                ui.separator();
                ui.heading("App");
                ui.checkbox(
                    &mut self.draft.start_with_windows,
                    "Start win2ap with Windows",
                );
                ui.label("Notification area (^):");
                if !self.tray_icon_registered {
                    ui.label(
                        "Start win2ap from the tray once using this same win2ap.exe, then reopen \
                     Settings to enable the icon here.",
                    );
                    if ui.small_button("Refresh tray icon status").clicked() {
                        self.refresh_tray_icon_visibility();
                    }
                } else if ui
                    .checkbox(
                        &mut self.tray_icon_promoted,
                        "Show win2ap icon in the notification area (^)",
                    )
                    .changed()
                {
                    let want = self.tray_icon_promoted;
                    if !self.apply_tray_icon_promoted(want) {
                        self.tray_icon_promoted = !want;
                    }
                }
                if let Some(msg) = &self.tray_icon_message {
                    ui.colored_label(egui::Color32::LIGHT_RED, msg);
                }
                if ui
                    .link("Open Windows taskbar / tray icon settings")
                    .clicked()
                {
                    let _ = open::that("ms-settings:taskbar");
                }

                if updater_available() {
                    ui.separator();
                    ui.heading("Updates");
                    ui.label(format!("Installed version {}", env!("CARGO_PKG_VERSION")));
                    let automatic = self.draft.update_check_mode == UpdateCheckMode::Automatic;
                    let mut auto = automatic;
                    if ui
                        .checkbox(&mut auto, "Check for updates automatically")
                        .changed()
                    {
                        self.draft.update_check_mode = if auto {
                            UpdateCheckMode::Automatic
                        } else {
                            UpdateCheckMode::Manual
                        };
                    }
                    if let Some(at) = &self.draft.update_last_check_at {
                        ui.label(
                            egui::RichText::new(format!("Last check: {at}"))
                                .small()
                                .weak(),
                        );
                    }
                    if let Some(msg) = &self.update_status {
                        ui.label(msg);
                    }
                    ui.horizontal(|ui| {
                        let can_check = !self.update_busy;
                        ui.add_enabled_ui(can_check, |ui| {
                            if ui.button("Check now").clicked() {
                                self.run_update_check();
                            }
                        });
                        let offer = self
                            .draft
                            .update_offered_version
                            .as_ref()
                            .is_some_and(|v| is_newer_version(v, &running_version()));
                        ui.add_enabled_ui(
                            offer && !self.update_busy && !self.streaming_active,
                            |ui| {
                                if ui.button("Install update").clicked() {
                                    self.try_install_update();
                                }
                            },
                        );
                        if let Some(m) = &self.update_manifest {
                            if ui.link("Release notes").clicked() {
                                let _ = open::that(&m.release_notes_url);
                            }
                        }
                    });
                    if self.streaming_active {
                        ui.colored_label(
                            egui::Color32::YELLOW,
                            "Stop streaming before installing an update.",
                        );
                    }
                    if self.update_busy {
                        ui.spinner();
                    }
                }

                ui.separator();
                ui.heading("About");
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.label(
                    egui::RichText::new(
                        "Independent open-source app; not affiliated with Apple. \
                     AirPlay and Apple product names are trademarks of Apple Inc.",
                    )
                    .small()
                    .weak(),
                );
                let install_dir = install_dir();
                ui.horizontal(|ui| {
                    if ui.link("Source on GitHub").clicked() {
                        let url = format!(
                            "https://github.com/nicolasstelter/win2ap/releases/tag/v{}",
                            env!("CARGO_PKG_VERSION")
                        );
                        let _ = open::that(url);
                    }
                });
                ui.horizontal(|ui| {
                    if ui.small_button("NOTICE").clicked() {
                        let _ = open::that(install_dir.join("NOTICE"));
                    }
                    if ui.small_button("Source offer").clicked() {
                        let _ = open::that(install_dir.join("SOURCE_OFFER.txt"));
                    }
                    if install_dir.join("GPL-3.0.txt").is_file() {
                        if ui.small_button("GPL-3.0").clicked() {
                            let _ = open::that(install_dir.join("GPL-3.0.txt"));
                        }
                    }
                });

                ui.separator();
                ui.heading("Troubleshooting");
                ui.label(
                    "AirPlay sends timing data from your TV back to this PC over UDP. \
                 Windows Firewall sometimes blocks that and you get no sound on the TV.",
                );
                ui.label(
                    egui::RichText::new(
                        "Occasional tray notes about “busy Wi‑Fi” come from replay statistics — \
                     they indicate network stress, not every audible glitch.",
                    )
                    .small()
                    .weak(),
                );
                self.ensure_firewall_status();
                if let Some(host) = self.effective_firewall_host().map(|h| h.to_string()) {
                    let name = self
                        .draft
                        .last_receiver_name
                        .as_deref()
                        .filter(|n| !n.is_empty())
                        .unwrap_or(host.as_str());
                    ui.label(format!("Receiver: {name} ({host})"));
                    if let Some(status) = self.firewall_status {
                        let status_text = match status {
                        FirewallHostStatus::Allowed => "Windows Firewall: allowed for this TV",
                        FirewallHostStatus::Declined => {
                            "Windows Firewall: you chose not to allow (you can still allow below)"
                        }
                        FirewallHostStatus::NotSet => "Windows Firewall: not set for this TV",
                    };
                        ui.label(egui::RichText::new(status_text).small().weak());
                    }
                    if ui.button("Allow inbound UDP from this TV").clicked() {
                        match launch_firewall_for_receiver(&host) {
                            Ok(()) => {
                                self.draft.note_firewall_allowed(&host);
                                let _ = self.draft.save();
                                self.firewall_status = Some(FirewallHostStatus::Allowed);
                                self.firewall_status_checked_for = Some(host);
                                self.firewall_message = Some((
                                    egui::Color32::GREEN,
                                    "If Windows asked for permission, choose Yes.".into(),
                                ));
                            }
                            Err(e) => {
                                self.firewall_message = Some((egui::Color32::LIGHT_RED, e));
                            }
                        }
                    }
                } else {
                    ui.label(
                        egui::RichText::new(
                            "Stream to a receiver once so win2ap knows which TV to configure.",
                        )
                        .small()
                        .weak(),
                    );
                }
                if let Some((color, msg)) = &self.firewall_message {
                    ui.colored_label(*color, msg);
                }

                ui.separator();
                ui.heading("Diagnostics");
                if ui.button("Open stream log").clicked() {
                    let _ = open::that(AppPaths::log_file());
                }
                if self.streaming_active {
                    ui.colored_label(
                        egui::Color32::YELLOW,
                        "Streaming is active: routing changes need a stop first. \
                     Quality and delay changes apply on the next stream start.",
                    );
                }

                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        self.draft.normalize();
                        let saved = self.draft.clone();
                        self.finish(ctx, Some(saved));
                    }
                    if ui.button("Cancel").clicked() {
                        self.finish(ctx, None);
                    }
                });
            });
        });
    }
}

fn install_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::PathBuf::from))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

fn preset_label(id: &str) -> &'static str {
    match id {
        "fidelity" => "Responsive (fidelity)",
        "stable" => "Smooth (stable)",
        _ => "Balanced",
    }
}

fn preset_help(id: &str) -> &'static str {
    match id {
        "fidelity" => {
            "Responsive: lowest latency; less automatic buffering when the network hiccups."
        }
        "stable" => {
            "Smooth: extra cushion for busy Wi‑Fi; auto-calibration can add more over time."
        }
        _ => "Balanced: iPhone-like default — auto-calibration learns what this PC needs.",
    }
}
