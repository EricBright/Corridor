//! The minimal settings page the owner approved: the knobs the app actually
//! has today — where the CLI lives, how often Status re-reads, and whether the
//! raw-output drawer opens by itself — plus the Strata API key, so the secret
//! the CLI needs is managed from inside the app instead of by hand-editing a
//! text file, and an about block that names the palette and font sources
//! instead of hiding them.

use eframe::egui;

use crate::{overrides, theme, widgets};

impl crate::CorridorApp {
    pub fn page_settings(&mut self, ui: &mut egui::Ui) {
        // Read the layer-2 file once, on first view, so the status line and
        // the field's hint are truthful before any save happens. The field
        // never carries the stored key: it holds only what the owner is about
        // to save, so a paste can never land on top of the existing secret.
        // The stored state also flips the hint, because an empty field beside
        // a Save button reads as "paste here first" even when a key is
        // already stored, and that affordance lie is the defect this fixes.
        if !self.api_key_loaded {
            self.api_key_loaded = true;
            let (present, status) = match overrides::overrides_path() {
                Some(path) => match overrides::read_api_key(&path) {
                    None => (
                        false,
                        format!(
                            "no key saved yet; paste one and Save to create the file the CLI sources at {}",
                            path.display()
                        ),
                    ),
                    Some(key) if key.is_empty() => (
                        false,
                        "the stored value is empty, so the CLI runs keyless; paste a key and Save to set one".to_string(),
                    ),
                    Some(key) => (
                        true,
                        format!(
                            "a key is already saved ({}). Saving a new value replaces it; the field never appends to the stored key.",
                            overrides::describe_key(&key)
                        ),
                    ),
                },
                None => (
                    false,
                    "HOME is unset, so the config home cannot be resolved".to_string(),
                ),
            };
            self.api_key_present = present;
            self.api_key_status = status;
        }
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
            widgets::card(ui, "Engine access", |ui| {
                setting_control_row(
                    ui,
                    "Strata API key",
                    "the key Strata's serving API demands; Save replaces the stored key in a single line, it is never appended",
                    |ui| {
                        // Right-aligned group. The show control is the same
                        // switch widget as the raw-output row, not a checkbox,
                        // for the reason recorded there: the square is nearly
                        // invisible on a dark card. It masks what is being
                        // typed; the stored key is never rendered at all.
                        if widgets::button(ui, "Save", widgets::Btn::Primary, true).clicked() {
                            persist_api_key(
                                &mut self.api_key_buf,
                                &mut self.api_key_status,
                                &mut self.api_key_present,
                            );
                        }
                        // The hint carries the stored state, because an empty
                        // field beside a Save button invites a first-time paste
                        // even when a key is already saved, and the owner
                        // flagged that affordance lie as a future defect. The
                        // hint is a short phrase on purpose: egui's singleline
                        // field clips hint text to the field rect and cannot
                        // wrap, so a full sentence died at the edge (owner-
                        // reported defect, 2027-01-01). The full sentence,
                        // including replace-not-append, lives in the wrapping
                        // status line below the row.
                        let field_hint = if self.api_key_present {
                            "already saved; paste to replace"
                        } else {
                            "paste the key here"
                        };
                        let mut edit = egui::TextEdit::singleline(&mut self.api_key_buf)
                            .hint_text(field_hint)
                            .desired_width(320.0);
                        if !self.api_key_show {
                            // egui's password mode: letters hidden and the
                            // field refuses copies, so what is being typed
                            // stays on screen only while the owner shows it.
                            edit = edit.password(true);
                        }
                        ui.add(edit);
                        widgets::toggle(ui, &mut self.api_key_show);
                        ui.label(
                            egui::RichText::new("show").size(theme::HINT).color(theme::MUTED),
                        );
                    },
                );
                ui.label(
                    egui::RichText::new(&self.api_key_status)
                        .size(theme::META)
                        .color(theme::MUTED),
                );
                ui.label(
                    egui::RichText::new(
                        "The field holds only what you are about to save. An empty save clears the stored key and the CLI then runs keyless.",
                    )
                    .size(theme::HINT)
                    .color(theme::MUTED),
                );
            });

            ui.add_space(14.0);
            widgets::card(ui, "About", |ui| {
                // Single-sourced from the crate manifest, so the bundle's
                // version can never drift from the desktop entry's, which the
                // packaging recipe derives from the same file.
                about_row(ui, "Version", &format!("v{}", env!("CARGO_PKG_VERSION")));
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

/// Save the buffer into the layer-2 file and report the outcome under the
/// field. The key itself never appears in the status text; only the file's
/// location and the outcome do. A doubled paste is refused, a value with
/// surrounding whitespace is trimmed and says so, an empty buffer clears,
/// and a successful save empties the field so nothing can be re-saved on
/// top of itself. The messages distinguish the three outcomes the owner can
/// intend: replacing a stored key, saving a first key, and clearing, so the
/// line under the field never leaves the stored state implicit.
fn persist_api_key(buffer: &mut String, status: &mut String, present: &mut bool) {
    let prepared = overrides::prepare_key(buffer);
    let path = match overrides::overrides_path() {
        Some(p) => p,
        None => {
            *status = "HOME is unset, so the config home cannot be resolved".to_string();
            return;
        }
    };
    let had_key = overrides::read_api_key(&path)
        .map(|k| !k.is_empty())
        .unwrap_or(false);
    let result = match &prepared {
        overrides::Prepared::Set(value) => {
            let trimmed = buffer.as_str() != value.as_str();
            overrides::write_api_key(&path, value).map(|()| trimmed)
        }
        overrides::Prepared::Clear => overrides::write_api_key(&path, "").map(|()| false),
        overrides::Prepared::Doubled => {
            *status = "that value is the same string twice, the signature of a paste landing twice in one field; paste a single copy and save again".to_string();
            return;
        }
    };
    match result {
        Ok(trimmed) => {
            let is_clear = matches!(prepared, overrides::Prepared::Clear);
            *present = !is_clear;
            let trim_note = if trimmed {
                "; surrounding whitespace trimmed"
            } else {
                ""
            };
            *status = if is_clear {
                format!(
                    "cleared the stored key; the CLI now runs keyless until a new save at {}",
                    path.display()
                )
            } else if had_key {
                format!(
                    "replaced the stored key at {} (owner-only file, outside the repository){}",
                    path.display(),
                    trim_note
                )
            } else {
                format!(
                    "saved a new key to {} (owner-only file, outside the repository){}",
                    path.display(),
                    trim_note
                )
            };
            buffer.clear();
        }
        Err(err) => *status = format!("could not save: {err}"),
    }
}
