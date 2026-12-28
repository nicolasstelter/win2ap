use std::sync::mpsc;
use win2ap_core::firewall::request_firewall_rule;
use win2ap_core::list_render_devices;
use win2ap_core::paths::AppPaths;
use win2ap_core::profile::StreamingProfileResolver;
use win2ap_core::settings::AppSettings;
use win2ap_core::VirtualOutput;

pub fn open(
    settings: &AppSettings,
    streaming_active: bool,
    firewall_host: Option<&str>,
) -> Option<AppSettings> {
    let (tx, rx) = mpsc::channel();
    let draft = settings.clone();
    let host = firewall_host.map(|s| s.to_string());
    std::thread::spawn(move || {
        let devices = list_render_devices().unwrap_or_default();
        let cable_ok = VirtualOutput::find_virtual_cable().ok().flatten().is_some();
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([440.0, 520.0])
                .with_taskbar(true),
            ..Default::default()
        };
        let result = eframe::run_native(
            "win2ap — Settings",
            options,
            Box::new(move |_ctx| {
                Ok(Box::new(SettingsApp {
                    draft,
                    streaming_active,
                    firewall_host: host,
                    tx: Some(tx),
                    devices,
                    cable_ok,
                }))
            }),
        );
        if let Err(e) = result {
            tracing::error!("settings window failed: {e:?}");
        }
    });
    rx.recv().ok().flatten()
}

struct SettingsApp {
    draft: AppSettings,
    streaming_active: bool,
    firewall_host: Option<String>,
    devices: Vec<win2ap_core::RenderDevice>,
    cable_ok: bool,
    tx: Option<mpsc::Sender<Option<AppSettings>>>,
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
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
                    StreamingProfileResolver::MIN_DELAY_MS..=StreamingProfileResolver::MAX_DELAY_MS,
                )
                .text("Playback delay (ms)"),
            );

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
                if self.cable_ok {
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
            egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                if ui
                    .selectable_label(self.draft.render_device_id.is_none(), "Windows default output")
                    .clicked()
                {
                    self.draft.render_device_id = None;
                }
                for d in &self.devices {
                    let selected = self.draft.render_device_id.as_deref() == Some(d.id.as_str());
                    if ui.selectable_label(selected, &d.name).clicked() {
                        self.draft.render_device_id = Some(d.id.clone());
                    }
                }
            });

            ui.separator();
            ui.heading("App");
            ui.checkbox(
                &mut self.draft.start_with_windows,
                "Start win2ap with Windows",
            );
            ui.checkbox(&mut self.draft.show_in_taskbar, "Show status in taskbar");

            ui.separator();
            ui.heading("Diagnostics");
            if ui.button("Open stream log").clicked() {
                let _ = open::that(AppPaths::log_file());
            }
            let fw_enabled = self.firewall_host.is_some() && !self.streaming_active;
            ui.add_enabled_ui(fw_enabled, |ui| {
                if ui.button("Add firewall rule for receiver").clicked() {
                    if let Some(host) = &self.firewall_host {
                        let script = firewall_script_path();
                        if script.is_file() {
                            let _ = request_firewall_rule(&script, host);
                        }
                    }
                }
            });
            if self.streaming_active {
                ui.label("Stop streaming before changing routing or quality.");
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
    }
}

fn preset_label(id: &str) -> &'static str {
    match id {
        "fidelity" => "Responsive (fidelity)",
        "stable" => "Smooth (stable)",
        _ => "Balanced",
    }
}

fn firewall_script_path() -> std::path::PathBuf {
    let exe = std::env::current_exe().ok();
    let dir = exe
        .as_ref()
        .and_then(|p| p.parent())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    AppPaths::firewall_script(&dir)
}