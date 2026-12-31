//! The action page: browse declared corridors on the left (repopull's
//! library pattern), inspect and act on one on the right (its detail pane).
//! Merging browse and apply removes the old split where choosing a corridor
//! on one tab and committing on another made the app's purpose hard to guess.
//!
//! Every number shown comes verbatim from `list --json`; the GUI never
//! recomputes the gate (decision D1), so the detail rows present the CLI's
//! own fields rather than arithmetic on them.

use eframe::egui;

use crate::{theme, widgets};

impl crate::CorridorApp {
    pub fn page_corridors(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            widgets::page_header(
                ui,
                "Corridors",
                "Browse the declared corridors, preview a switch, then apply it — the CLI re-checks the gate and refuses anything unsafe.",
            );

            ui.horizontal_top(|ui| {
                // ---- library column
                ui.vertical(|ui| {
                    ui.set_width(340.0);
                    let any_experimental = self.list.profiles.iter().any(|p| p.risk == "experimental");
                    for p in self.list.profiles.clone() {
                        self.profile_row(ui, &p);
                        ui.add_space(8.0);
                    }
                    if self.list.profiles.is_empty() {
                        ui.label(
                            egui::RichText::new("(no profiles loaded — press Refresh now)")
                                .size(theme::HINT)
                                .color(theme::MUTED),
                        );
                    }
                    if any_experimental {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "Experimental corridors need the risk acknowledgement below their detail before Apply unlocks.",
                            )
                            .size(theme::META)
                            .color(theme::FAINT),
                        );
                    }
                });

                ui.add_space(20.0);

                // ---- detail pane
                ui.vertical(|ui| {
                    let Some(name) = self.selected_profile.clone() else {
                        ui.label(
                            egui::RichText::new("Pick a corridor on the left to see what applying it would change.")
                                .size(theme::HINT)
                                .color(theme::MUTED),
                        );
                        return;
                    };
                    let Some(p) = self.list.profiles.iter().find(|p| p.name == name).cloned() else {
                        ui.label(egui::RichText::new("That corridor is no longer declared.").size(theme::HINT).color(theme::MUTED));
                        return;
                    };
                    self.corridor_detail(ui, &p);
                });
            });

            self.dry_run_card(ui);
            self.after_apply_card(ui);
        });
    }

    /// One row of the library: name, summary line, state pills, and a click
    /// target over the whole card to select it.
    fn profile_row(&mut self, ui: &mut egui::Ui, p: &crate::ProfileInfo) {
        let selected = self.selected_profile.as_deref() == Some(p.name.as_str());
        let live = self.status.as_ref().and_then(|s| s.wall) == p.window && p.window.is_some();
        let stroke = if selected { theme::ACCENT } else { theme::LINE };
        let ir = egui::Frame::default()
            .fill(theme::SURFACE)
            .stroke(egui::Stroke::new(if selected { 1.5 } else { 1.0 }, stroke))
            .corner_radius(10.0)
            // Same inner margin as the detail pane and every other card, so
            // the two Corridors columns keep one text column, not two.
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(&p.name)
                                .size(theme::BODY)
                                .color(theme::TEXT)
                                .strong(),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "window {} · {}",
                                p.window
                                    .map(crate::fmt_window)
                                    .unwrap_or_else(|| "?".into()),
                                p.risk,
                            ))
                            .size(theme::META)
                            .color(theme::MUTED),
                        );
                    });
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 26.0),
                        egui::Sense::hover(),
                    );
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !p.gate_ok {
                            widgets::pill(ui, "gate fails", theme::DANGER_TEXT);
                        }
                        if p.risk == "experimental" {
                            widgets::pill(ui, "EXPERIMENTAL", theme::WARN);
                        }
                        if live && p.gate_ok {
                            widgets::pill(ui, "ACTIVE", theme::OK);
                        }
                    });
                });
            });
        let click = ui.interact(
            ir.response.rect,
            ui.make_persistent_id(("profile_row", &p.name)),
            egui::Sense::click(),
        );
        if click.clicked() {
            self.selected_profile = Some(p.name.clone());
        }
    }

    /// The detail pane for the selected corridor: what changes, the CLI's own
    /// gate fields, and the two actions — preview and commit.
    fn corridor_detail(&mut self, ui: &mut egui::Ui, p: &crate::ProfileInfo) {
        let experimental = p.risk == "experimental";
        let blocked = experimental && !self.know_risks;
        egui::Frame::default()
            .fill(theme::SURFACE)
            .stroke(egui::Stroke::new(1.0, theme::LINE))
            .corner_radius(10.0)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(&p.name).size(18.0).color(theme::TEXT).strong());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if p.gate_ok {
                        widgets::pill(ui, "gate ok", theme::OK);
                    } else {
                        widgets::pill(ui, "gate fails — refused", theme::DANGER_TEXT);
                    }
                    ui.add_space(6.0);
                    widgets::pill(
                        ui,
                        if experimental { "experimental" } else { "safe" },
                        if experimental { theme::WARN } else { theme::MUTED },
                    );
                });
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("WHAT CHANGES WHEN YOU APPLY")
                        .size(theme::CARD_HEADING)
                        .color(theme::MUTED),
                );
                ui.add_space(8.0);
                widgets::setting_row(
                    ui,
                    "DSH contextWindow",
                    "written under ~/.dsh",
                    &p.window.map(crate::fmt_window).unwrap_or_else(|| "?".into()),
                    theme::TEXT,
                    true,
                );
                widgets::setting_row(
                    ui,
                    "Compaction trigger",
                    "where summaries start; from the CLI's gate check",
                    &p.trigger.map(crate::fmt_tokens).unwrap_or_else(|| "?".into()),
                    theme::TEXT,
                    true,
                );
                widgets::setting_row(
                    ui,
                    "Output cap per reply",
                    "largest single reply DSH will ask for",
                    &p.cap.map(crate::fmt_tokens).unwrap_or_else(|| "?".into()),
                    theme::TEXT,
                    true,
                );
                widgets::setting_row(
                    ui,
                    "Margin left after gate",
                    "the CLI's own verdict; the GUI never recomputes it",
                    &p.margin_left.map(crate::fmt_tokens).unwrap_or_else(|| "?".into()),
                    if p.gate_ok { theme::OK } else { theme::DANGER_TEXT },
                    true,
                );
                widgets::setting_row(
                    ui,
                    "Compaction cadence",
                    "how much the window grows between summaries",
                    &p.cadence,
                    theme::TEXT,
                    false,
                );
                if !p.quality.is_empty() {
                    ui.label(
                        egui::RichText::new(format!("Quality tradeoff:  {}", p.quality))
                            .size(theme::HINT)
                            .color(theme::MUTED)
                            .italics(),
                    );
                    ui.add_space(6.0);
                }
                if experimental {
                    ui.add_space(4.0);
                    widgets::banner(
                        ui,
                        theme::WARN,
                        "This corridor is experimental — acknowledge the risks to unlock Apply.",
                        "",
                    );
                    ui.add_space(8.0);
                    widgets::ack_row(
                        ui,
                        &mut self.know_risks,
                        "I understand the experimental risks (VRAM margin, #2090 exposure) — mirrors --i-know-risks",
                    );
                    ui.add_space(8.0);
                }
                ui.horizontal(|ui| {
                    if widgets::button(ui, "Preview changes", widgets::Btn::Secondary, !self.busy() && !blocked).clicked() {
                        self.run_cli(
                            &format!("dry-run {}", p.name),
                            vec!["apply".into(), p.name.clone(), "--dry-run".into(), "--skip-poll".into()],
                        );
                    }
                    ui.add_space(10.0);
                    if widgets::button(
                        ui,
                        &format!("Apply {}", p.name),
                        widgets::Btn::Primary,
                        !self.busy() && !blocked && p.gate_ok,
                    )
                    .clicked()
                    {
                        let mut args = vec!["apply".to_string(), p.name.clone(), "--skip-poll".to_string()];
                        if experimental {
                            args.push("--i-know-risks".to_string());
                        }
                        self.run_cli(&format!("apply {}", p.name), args);
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "Applying writes config files; a backup of the current state is kept first, and the gate is re-checked.",
                    )
                    .size(theme::META)
                    .color(theme::FAINT),
                );
            });
    }

    /// The dry-run preview: exactly what would change, nothing written.
    fn dry_run_card(&mut self, ui: &mut egui::Ui) {
        if self.dry_run_out.is_empty() {
            return;
        }
        ui.add_space(14.0);
        widgets::card(
            ui,
            "Planned changes (dry run — nothing was written)",
            |ui| {
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&self.dry_run_out)
                                    .monospace()
                                    .size(theme::META),
                            )
                            .wrap(),
                        );
                    });
            },
        );
    }

    /// After a real apply: the manual steps Strata forces, and a re-check.
    fn after_apply_card(&mut self, ui: &mut egui::Ui) {
        if self.last_apply_out.is_empty() || !self.last_label.starts_with("apply") {
            return;
        }
        ui.add_space(14.0);
        widgets::card(ui, "Apply finished — your remaining manual steps", |ui| {
            ui.label(egui::RichText::new("1.  In Strata: click Unload, then Load, for this model (Strata has no control API — this one click is irreducible).").size(theme::HINT).color(theme::MUTED));
            ui.label(
                egui::RichText::new(
                    "2.  Wait for the engine to come back, then press “Re-check now” below.",
                )
                .size(theme::HINT)
                .color(theme::MUTED),
            );
            ui.label(egui::RichText::new("3.  If status still says DRIFT about the DSH window: set contextWindow and max output token in Cherry Studio's provider config for the gateway model, then restart DSH.").size(theme::HINT).color(theme::MUTED));
            ui.add_space(8.0);
            if widgets::button(ui, "Re-check now", widgets::Btn::Secondary, !self.busy()).clicked()
            {
                self.refresh_status();
                self.refresh_list();
            }
        });
    }
}
