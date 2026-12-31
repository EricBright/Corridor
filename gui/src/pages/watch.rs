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

            // One widget, one baseline: the words live inside the DragValue as
            // prefix and suffix atoms instead of as sibling labels. The owner
            // marked the old row 2026-12-31 — "text baseline for the two words
            // are higher than the rest of the line" — because the labels and
            // the DragValue box have different heights and the row centers
            // them, so the text sat high in the taller box. Folding the words
            // in gives the whole control a single text run on a single
            // baseline, which is also how the mockup's control reads.
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut self.watch_secs)
                        .range(5..=600)
                        .speed(5.0)
                        .prefix("watch for ")
                        .suffix(" seconds")
                        // A floor for both modes. In edit mode the field is a
                        // TextEdit with desired_width(0.0) — "as small as
                        // possible, like the button" — floored at the style's
                        // interact_size (40x20), so clicking the wide
                        // "watch for 60 seconds" button collapsed it to a
                        // tiny box (the owner's mark, 2026-12-31). The button
                        // mode's content already exceeds this floor, so the
                        // at-rest look is unchanged; the edit field is now a
                        // stable 120x30.
                        .min_size(egui::vec2(120.0, 30.0)),
                );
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
