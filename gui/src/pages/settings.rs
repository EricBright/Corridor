//! The minimal settings page the owner approved: the knobs the app actually
//! has today — where the CLI lives, how often Status re-reads, and whether the
//! raw-output drawer opens by itself — plus an about block that names the
//! palette and font sources instead of hiding them.

use eframe::egui;

use crate::{theme, widgets};

impl crate::CorridorApp {
    pub fn page_settings(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            widgets::page_header(
                ui,
                "Settings",
                "App preferences — how Corridor talks to the CLI. Nothing here changes the corridor itself.",
            );

            widgets::card(ui, "General", |ui| {
                setting_control_row(
                    ui,
                    "Corridor CLI path",
                    "leave empty to auto-detect; the CORRIDOR_CLI environment variable wins",
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.cli_override)
                                .hint_text("auto-detect")
                                .desired_width(360.0),
                        );
                    },
                );
                ui.label(
                    egui::RichText::new(match &self.cli {
                        Some(p) => format!("detected: {p}"),
                        None => "not found — set a path above or export CORRIDOR_CLI".to_string(),
                    })
                    .size(theme::META)
                    .color(if self.cli.is_some() {
                        theme::MUTED
                    } else {
                        theme::WARN
                    }),
                );

                setting_control_row(
                    ui,
                    "Auto-refresh interval",
                    "how often Status re-reads the live corridor",
                    |ui| {
                        // The same fixed-size treatment as the watch field:
                        // the owner's eighth screenshot round measured the
                        // button at 37 px for one digit and 46 for two, so
                        // the field's width grew with the value — and the
                        // "seconds" label beside it, flowing right-to-left
                        // from the field's edge, moved with every digit. The
                        // widest value in range, "120", measures about 55 px
                        // including padding (the 248 px sidebar is the scale
                        // reference), so a 64x36 floor covers every value
                        // from 2 to 120: the field renders at the same size
                        // for any digit count and in both click states, and
                        // the label stays put. The height matches the watch
                        // field's floor, so both spinners stand 36 px tall.
                        ui.add(
                            egui::DragValue::new(&mut self.refresh_secs)
                                .range(2..=120)
                                .speed(1.0)
                                .min_size(egui::vec2(64.0, 36.0)),
                        );
                        ui.label(egui::RichText::new("seconds").size(theme::BODY).color(theme::MUTED));
                    },
                );

                setting_control_row(
                    ui,
                    "Open raw output after each command",
                    "the drawer under “Recent commands” opens by itself after every CLI call",
                    |ui| {
                        // A switch, not egui's checkbox: the checkbox square
                        // is nearly invisible on the dark card (the owner
                        // marked the same defect on Corridors, 2026-12-31),
                        // and this setting is a stable two-state thing, which
                        // is what a switch reads as.
                        widgets::toggle(ui, &mut self.raw_auto);
                    },
                );
            });

            ui.add_space(14.0);
            widgets::card(ui, "About", |ui| {
                about_row(ui, "Version", "v0.1.0");
                about_row(
                    ui,
                    "Palette",
                    "KDE Breeze Dark, read from /usr/share/color-schemes/BreezeDark.colors",
                );
                about_row(
                    ui,
                    "Fonts",
                    "Cantarell for prose, Fira Code for numbers — loaded from the system",
                );
                about_row(
                    ui,
                    "Source of truth",
                    "the bash CLI; this app parses its --json and never recomputes the gate",
                );
            });
        });
    }
}

/// A settings row: bold title and hint on the left, a live control on the
/// right, hairline below — the same shape as a setting row, with a widget
/// instead of a value.
fn setting_control_row(
    ui: &mut egui::Ui,
    title: &str,
    hint: &str,
    control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(theme::BODY)
                    .color(theme::TEXT)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(hint)
                    .size(theme::HINT)
                    .color(theme::MUTED),
            );
        });
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::hover());
        // Paint the control into a bounded child ui so it can't swallow the
        // remaining height the way an unbounded Align::Center child does, and
        // keep it right-aligned as the mockups show.
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            control(ui);
        });
    });
    ui.add_space(6.0);
    widgets::rule(ui);
    ui.add_space(6.0);
}

fn about_row(ui: &mut egui::Ui, title: &str, value: &str) {
    ui.horizontal_top(|ui| {
        ui.label(
            egui::RichText::new(title)
                .size(theme::HINT)
                .color(theme::MUTED),
        );
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), egui::Sense::hover());
        ui.painter().text(
            egui::pos2(rect.right() - 4.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            value,
            egui::FontId::new(theme::HINT, egui::FontFamily::Proportional),
            theme::TEXT,
        );
    });
    ui.add_space(6.0);
}
