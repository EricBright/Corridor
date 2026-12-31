//! The watch page: run the CLI's watch command for a chosen window and show
//! what the logs said. Read-only, like Status — it observes the engine and
//! session logs, it never changes them.

use eframe::egui;

use crate::{theme, widgets};

impl crate::CorridorApp {
    pub fn page_watch(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            widgets::page_header(
                ui,
                "Watch",
                "After you change anything: tails the session and engine logs for request, compaction and #2090 events. Read-only.",
            );

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("watch for").size(theme::BODY).color(theme::MUTED));
                ui.add(egui::DragValue::new(&mut self.watch_secs).range(5..=600).speed(5.0));
                ui.label(egui::RichText::new("seconds").size(theme::BODY).color(theme::MUTED));
                ui.add_space(10.0);
                if widgets::button(ui, "Start watching", widgets::Btn::Secondary, !self.busy()).clicked() {
                    self.watch_out.clear();
                    self.run_cli("watch", vec!["watch".into(), self.watch_secs.to_string()]);
                }
                ui.add_space(14.0);
                ui.label(
                    egui::RichText::new("Send a message in DSH while it watches, then look for a compaction event.")
                        .size(theme::META)
                        .color(theme::FAINT),
                );
            });

            // The output card is always present: an empty page below the
            // controls read as unfinished, and a named empty state ("no watch
            // run yet") tells the novice where the result will land.
            ui.add_space(14.0);
            widgets::card(ui, "What happened", |ui| {
                if self.watch_out.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "No watch run yet. Start one above, send a message in DSH, and the log tail lands here.",
                        )
                        .size(theme::HINT)
                        .color(theme::FAINT),
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&self.watch_out).monospace().size(theme::META),
                                )
                                .wrap(),
                            );
                        });
                }
            });
        });
    }
}