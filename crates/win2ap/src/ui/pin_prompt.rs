use std::sync::mpsc;

pub fn prompt(receiver_name: &str) -> Option<String> {
    let (tx, rx) = mpsc::channel();
    let title = format!("Pair with {receiver_name}");
    let receiver_name = receiver_name.to_string();
    std::thread::spawn(move || {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_always_on_top()
                .with_inner_size([320.0, 140.0]),
            ..Default::default()
        };
        let _ = eframe::run_native(
            &title,
            options,
            Box::new(move |_cc| {
                Ok(Box::new(PinDialog {
                    receiver_name,
                    pin: String::new(),
                    tx: Some(tx),
                }))
            }),
        );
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
                if ui.button("OK").clicked() && self.pin.trim().len() == 4 {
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