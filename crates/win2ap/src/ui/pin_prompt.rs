use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use super::native;

pub fn prompt(receiver_name: &str) -> Option<String> {
    let (tx, rx) = mpsc::channel();
    let title = format!("Pair with {receiver_name}");
    let receiver_name = receiver_name.to_string();
    let tx_shared = Arc::new(Mutex::new(Some(tx)));
    let tx_creator = Arc::clone(&tx_shared);
    std::thread::spawn(move || {
        let options = native::options(
            egui::ViewportBuilder::default()
                .with_always_on_top()
                .with_inner_size([320.0, 140.0]),
        );
        let tx_slot = tx_creator.clone();
        let result = eframe::run_native(
            &title,
            options,
            Box::new(move |_cc| {
                let tx = tx_slot.lock().unwrap().take().expect("pin channel");
                Ok(Box::new(PinDialog {
                    receiver_name,
                    pin: String::new(),
                    tx: Some(tx),
                }))
            }),
        );
        if let Err(e) = result {
            tracing::error!("PIN dialog failed: {e:?}");
            if let Some(tx) = tx_shared.lock().unwrap().take() {
                let _ = tx.send(None);
            }
        }
    });
    rx.recv().ok().flatten()
}

struct PinDialog {
    receiver_name: String,
    pin: String,
    tx: Option<mpsc::Sender<Option<String>>>,
}

impl eframe::App for PinDialog {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label(format!("Enter the 4-digit code on {}", self.receiver_name));
            ui.text_edit_singleline(&mut self.pin);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked()
                    && self.pin.trim().len() == 4
                    && self.pin.trim().chars().all(|c| c.is_ascii_digit())
                {
                    let pin = self.pin.trim().to_string();
                    if let Some(tx) = self.tx.take() {
                        let _ = tx.send(Some(pin));
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if ui.button("Cancel").clicked() {
                    if let Some(tx) = self.tx.take() {
                        let _ = tx.send(None);
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}
