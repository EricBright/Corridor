//! The read-only home page: verdict banner, the five numbers, drift and
//! warnings in sentences, and the recent-commands ledger with the raw-output
//! drawer. Nothing on this page writes anything, and the header says so.

use eframe::egui;

use crate::{theme, widgets, Page};

impl crate::CorridorApp {
    pub fn page_status(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Title and its one-line statement on the left; the refresh knob
            // and the auto-refresh switch on the same band at the right, as
            // the mockups show. The controls used to sit on a row of their own
            // below the title, which read as a second, control-only header.
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Status").size(theme::PAGE_TITLE).color(theme::TEXT));
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(
                            "Live health of the corridor — this page only reads; it never changes your settings.",
                        )
                        .size(theme::HINT)
                        .color(theme::MUTED),
                    );
                });
                // Bounded child so the row can't swallow the rest of the page
                // the way an unbounded Align::Center child does.
                let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), egui::Sense::hover());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::button(ui, "Refresh now", widgets::Btn::Secondary, !self.busy()).clicked() {
                        self.refresh_status();
                        self.refresh_list();
                    }
                    ui.add_space(14.0);
                    widgets::toggle(ui, &mut self.auto_refresh);
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("auto-refresh").size(theme::META).color(theme::MUTED));
                });
            });
            ui.add_space(10.0);

            let Some(s) = self.status.clone() else {
                if !self.status_err.is_empty() {
                    ui.colored_label(theme::DANGER_TEXT, &self.status_err);
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Reading the live corridor state…");
                    });
                }
                self.recent_commands_card(ui);
                return;
            };

            let aligned = s.verdict == "ALIGNED";
            let tint = if aligned { theme::OK } else { theme::DANGER_TEXT };
            let verdict = if aligned {
                "ALIGNED — Strata's wall and DSH's window agree".to_string()
            } else {
                "DRIFT — the two sides disagree; do not trust session fill until fixed".to_string()
            };
            widgets::banner(
                ui,
                tint,
                &verdict,
                &format!("checked {} · auto-refresh {} s", crate::ago(self.last_refresh), self.refresh_secs),
            );
            // Capability warnings ride right under the verdict: the CLI owns
            // the classification (class, severity, action) and the GUI only
            // picks a tint and paints the sentence it was handed (D1). A
            // prominent severity takes the danger tone; anything else takes
            // the warning tone.
            for w in &s.capability_warnings {
                let wtint = if w.severity == "prominent" {
                    theme::DANGER_TEXT
                } else {
                    theme::WARN
                };
                widgets::banner(
                    ui,
                    wtint,
                    &w.action,
                    &format!("capability: {}", w.class),
                );
                ui.add_space(6.0);
            }
            ui.add_space(12.0);

            widgets::card(ui, "The five numbers", |ui| {
                widgets::setting_row(
                    ui,
                    "What Strata allows (the engine wall)",
                    "Strata's live n_ctx — the hard ceiling every request must fit under",
                    &s.wall.map(crate::fmt_window).unwrap_or_else(|| "unreachable".into()),
                    theme::TEXT,
                    true,
                );
                widgets::setting_row(
                    ui,
                    "What DSH thinks the window is",
                    "From the last logged request; must equal the wall above",
                    &s.believed.map(crate::fmt_window).unwrap_or_else(|| "no request yet".into()),
                    theme::TEXT,
                    true,
                );
                widgets::setting_row(
                    ui,
                    "Output cap per reply",
                    "Largest single reply DSH will ask for",
                    &s.max_tokens.map(crate::fmt_tokens).unwrap_or_else(|| "unknown".into()),
                    theme::TEXT,
                    true,
                );
                widgets::setting_row(
                    ui,
                    "Compaction trigger ratio",
                    // The hint states the mechanism, not the constant: the
                    // verified corridor value lives in the docs and in the
                    // CLI's --json, and the GUI quoting it from memory is
                    // exactly the facade rule's violation (D1, "no facts in
                    // UI"). The value column shows the live patched number.
                    "Compaction starts at window × ratio — the lower the ratio, the earlier compaction begins",
                    &s.ratio_patch
                        .map(|r| format!("{r}"))
                        .unwrap_or_else(|| "none (DSH's own default — no margin left)".into()),
                    theme::TEXT,
                    true,
                );
                widgets::setting_row(
                    ui,
                    "KV memory mode",
                    &s.kv_quality,
                    &s.kv,
                    theme::TEXT,
                    false,
                );
            });

            // The capability legs, each labeled as the CLI labels them: what
            // the engine reports, what the route declares on disk, and the
            // standing in-effect honesty. When a leg has no list, the CLI's
            // own class string stands in for it, verbatim, because inventing
            // a friendlier word here would be the GUI interpreting the CLI.
            // An older CLI without these keys parses to an empty state, and
            // this card then renders nothing at all.
            if !s.capability_state.is_empty() {
                let served = if s.capability_served.is_empty() {
                    s.capability_class.clone()
                } else {
                    s.capability_served.join(", ")
                };
                let declared = if s.capability_declared.is_empty() {
                    s.capability_class.clone()
                } else {
                    s.capability_declared.join(", ")
                };
                // Placement B, signed by the owner 2027-01-01: the value slot
                // carries the CLI-owned status token and the hint slot carries
                // the CLI-owned explanation as full sentences. The fallbacks
                // fire only for an older CLI without the keys, never for a
                // live one, so the GUI still composes no fact of its own.
                let in_effect_token: &str = if s.capability_in_effect_state.is_empty() {
                    "Unknown"
                } else {
                    &s.capability_in_effect_state
                };
                let in_effect_note: &str = if s.capability_in_effect.is_empty() {
                    "The harness does not log the modality list it applied."
                } else {
                    &s.capability_in_effect
                };
                widgets::card(ui, "Model capabilities", |ui| {
                    widgets::setting_row(
                        ui,
                        "What the engine reports (input)",
                        "The loaded model's own modality report, read live from the engine's models endpoint",
                        &served,
                        theme::TEXT,
                        true,
                    );
                    widgets::setting_row(
                        ui,
                        "What the DSH route declares on disk (input)",
                        "The route's input list in the patch file; DSH reads it at harness start",
                        &declared,
                        theme::TEXT,
                        true,
                    );
                    widgets::setting_row(
                        ui,
                        "In effect",
                        in_effect_note,
                        in_effect_token,
                        theme::MUTED,
                        true,
                    );
                });
                ui.add_space(4.0);
            }

            // Drift, warnings and engine noise as sentences, each with its fix.
            if !s.drift_reasons.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Why this is DRIFT:")
                        .size(theme::BODY)
                        .color(theme::DANGER_TEXT)
                        .strong(),
                );
                for r in &s.drift_reasons {
                    ui.label(egui::RichText::new(format!("•  {r}")).size(theme::BODY).color(theme::DANGER_TEXT));
                    ui.indent("hint", |ui| {
                        ui.label(
                            egui::RichText::new(format!("→  {}", crate::drift_fix_hint(r)))
                                .size(theme::HINT)
                                .color(theme::MUTED),
                        );
                    });
                }
            }
            for w in &s.warnings {
                ui.label(egui::RichText::new(format!("!  {w}")).size(theme::HINT).color(theme::WARN));
            }
            if !s.engine_warnings.is_empty() {
                egui::CollapsingHeader::new(format!(
                    "Engine log warnings ({} recent) — informational",
                    s.engine_warnings.len()
                ))
                .show(ui, |ui| {
                    for w in &s.engine_warnings {
                        ui.label(
                            egui::RichText::new(w).monospace().size(theme::META).color(theme::FAINT),
                        );
                    }
                });
            }
            if s.drift_reasons.is_empty() && s.warnings.is_empty() && s.capability_warnings.is_empty() {
                let margin = s
                    .profile
                    .as_ref()
                    .and_then(|p| p.margin_left)
                    .map(crate::fmt_tokens)
                    .unwrap_or_default();
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 5.0, theme::OK);
                    ui.label(
                        egui::RichText::new(format!(
                            "No warnings — the gate arithmetic passes{}.",
                            if margin.is_empty() {
                                String::new()
                            } else {
                                format!(" with {margin} tokens of margin")
                            }
                        ))
                        .size(theme::HINT)
                        .color(theme::MUTED),
                    );
                });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Switch corridor →").color(theme::ACCENT).strong(),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.page = Page::Corridors;
                }
                ui.label(
                    egui::RichText::new(
                        "browse the declared corridors and preview a switch on the Corridors page",
                    )
                    .size(theme::HINT)
                    .color(theme::MUTED),
                );
            });

            self.recent_commands_card(ui);
        });
    }

    /// The ledger of recent CLI calls, plus the on-demand raw-output drawer
    /// that replaces the old permanently-docked bottom panel.
    pub(crate) fn recent_commands_card(&mut self, ui: &mut egui::Ui) {
        ui.add_space(14.0);
        widgets::card(ui, "Recent commands", |ui| {
            let (rect, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 26.0), egui::Sense::hover());
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(if self.raw_open {
                                "Hide raw output ←"
                            } else {
                                "Show raw output →"
                            })
                            .color(theme::ACCENT)
                            .strong(),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.raw_open = !self.raw_open;
                }
            });
            if self.recent.is_empty() {
                ui.label(
                    egui::RichText::new("(no command run yet)")
                        .size(theme::HINT)
                        .color(theme::FAINT),
                );
            }
            for r in self.recent.iter().take(4) {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    let tint = if r.ok { theme::OK } else { theme::DANGER };
                    ui.painter().circle_filled(rect.center(), 4.0, tint);
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(r.cmd.as_str())
                            .monospace()
                            .size(theme::HINT)
                            .color(theme::TEXT),
                    );
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 18.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().text(
                        egui::pos2(rect.right() - 4.0, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        crate::ago(r.at),
                        egui::FontId::new(theme::META, egui::FontFamily::Proportional),
                        theme::FAINT,
                    );
                });
                ui.add_space(4.0);
            }
            if self.raw_open {
                ui.add_space(6.0);
                egui::Frame::default()
                    .fill(theme::SURFACE2)
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(220.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(if self.last_output.is_empty() {
                                            "(no command run yet)"
                                        } else {
                                            &self.last_output
                                        })
                                        .monospace()
                                        .size(theme::META),
                                    )
                                    .wrap(),
                                );
                            });
                    });
            }
        });
    }
}
