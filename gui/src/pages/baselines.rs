//! The safety-net page: what baselines exist, revert behind a danger-styled
//! button and a confirmation, and capture a new baseline. Revert is the only
//! destructive action in the app, so it is the only one wearing the red
//! outline and asking before it writes.

use eframe::egui;

use crate::{theme, widgets};

impl crate::CorridorApp {
    pub fn page_baselines(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            widgets::page_header(
                ui,
                "Baselines",
                "Your safety nets — revert restores an earlier config; a backup of the current state is always kept first.",
            );

            widgets::card(ui, "Captured baselines", |ui| {
                for t in self.baseline_tags.clone() {
                    let (hint, badge, badge_color) = if t.starts_with("shipped") {
                        (
                            "the configuration verified healthy 2026-12-30, bundled with the app",
                            "bundled",
                            theme::MUTED,
                        )
                    } else if t.starts_with("pristine") {
                        ("your config when you first applied a corridor", "captured", theme::MUTED)
                    } else {
                        ("captured by you", "custom", theme::MUTED)
                    };
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(short_tag(&t)).size(theme::BODY).color(theme::TEXT).strong(),
                            );
                            ui.label(
                                egui::RichText::new(hint).size(theme::HINT).color(theme::MUTED),
                            );
                        });
                        // Bounded child so the badge sits on this row instead
                        // of swallowing the card's height; the real pill widget
                        // keeps its blend/stroke styling.
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), egui::Sense::hover());
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                        child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            widgets::pill(ui, badge, badge_color);
                        });
                    });
                    ui.add_space(8.0);
                    widgets::rule(ui);
                    ui.add_space(8.0);
                }
            });

            ui.add_space(14.0);
            widgets::card(ui, "Revert to", |ui| {
                // Radios on the left, the danger button on the same band at
                // the right, the confirmation note below spanning the card —
                // the mockups' arrangement, where the button sits opposite the
                // choices it acts on instead of under them.
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        for t in self.baseline_tags.clone() {
                            let selected = self.revert_target == t;
                            if ui
                                .add(egui::RadioButton::new(selected, short_tag(&t)))
                                .clicked()
                            {
                                self.revert_target = t.clone();
                            }
                            ui.add_space(4.0);
                        }
                    });
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), egui::Sense::hover());
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = format!("Revert to {}…", short_tag(&self.revert_target));
                        if widgets::button(ui, &label, widgets::Btn::Danger, !self.busy()).clicked() {
                            self.confirm_revert = true;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("A confirmation dialog asks before anything is written.")
                        .size(theme::META)
                        .color(theme::FAINT),
                );
            });

            ui.add_space(14.0);
            widgets::card(ui, "Capture a new baseline", |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.snap_tag)
                            .hint_text("tag, e.g. before-512k")
                            .desired_width(240.0),
                    );
                    ui.add_space(10.0);
                    let tag = self.snap_tag.trim().to_string();
                    if widgets::button(ui, "Snapshot now", widgets::Btn::Secondary, !self.busy() && !tag.is_empty()).clicked() {
                        self.run_cli("snapshot", vec!["snapshot".into(), tag]);
                        self.snap_tag.clear();
                    }
                    ui.add_space(14.0);
                    ui.label(
                        egui::RichText::new("Writes a copy under baseline/<tag>.")
                            .size(theme::META)
                            .color(theme::FAINT),
                    );
                });
            });
        });

        if self.confirm_revert {
            self.revert_confirm_dialog(ui.ctx());
        }
    }

    /// The confirmation the danger button promises. Kept a real modal: the
    /// action overwrites two config files, so the app stops and asks.
    fn revert_confirm_dialog(&mut self, ctx: &egui::Context) {
        egui::Window::new("Confirm revert")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Restore “{}”? This overwrites cordis.patch.yml and the Strata instance file.\n\
                         A backup of the current state is kept first.",
                        short_tag(&self.revert_target)
                    ))
                    .size(theme::BODY),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if widgets::button(ui, "Yes, revert", widgets::Btn::Danger, true).clicked() {
                        self.confirm_revert = false;
                        let target = self.revert_target.clone();
                        let arg = if target.starts_with("shipped") {
                            "shipped".to_string()
                        } else if target.starts_with("pristine") {
                            "pristine".to_string()
                        } else {
                            target.clone()
                        };
                        self.run_cli(
                            "revert",
                            vec!["revert".into(), "--to".into(), arg, "--skip-poll".into()],
                        );
                    }
                    ui.add_space(10.0);
                    if widgets::button(ui, "Cancel", widgets::Btn::Secondary, true).clicked() {
                        self.confirm_revert = false;
                    }
                });
            });
    }
}

/// The tag without its parenthetical explanation, for tight spaces.
fn short_tag(t: &str) -> String {
    t.split(" (").next().unwrap_or(t).to_string()
}