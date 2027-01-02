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

/// The standing reading guide for the safe state (D13, 2027-01-02): static
/// prose with no corridor numbers, so it carries no fact that can go stale
/// silently. The facade rule targets numeric literals (facade-lint.sh);
/// prose is judged by review, and this is reviewed. It absorbs the gray
/// provenance line, so the card has one home for explanations.
const READING_GUIDE: &str = "The trigger point is where compaction starts trimming the conversation. Margin left is the room between the trigger and the output cap. Margin under the wall compares your window to the engine's current room. The estimated cycle is the growth between compactions. The input ceiling is what is left for your side of the conversation once the cap and the minimum summary are set aside.";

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

            self.custom_corridor_card(ui);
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

    /// The custom corridor card (wave 2, signed mockup v2): preset pills,
    /// three sliders whose grids come from the CLI's resolve ranges, four
    /// verbatim readouts, one blunt banner class at a time, and the apply
    /// facade. The card composes nothing: every number and every sentence is
    /// CLI output displayed verbatim (D1). Snapping to the declared step grid
    /// and placing ticks are control plumbing over CLI facts, not corridor
    /// arithmetic. Save as preset stays disabled this wave by the owner's
    /// decision: writing a preset needs provider and model identity this
    /// card does not hold, a named follow-up.
    fn custom_corridor_card(&mut self, ui: &mut egui::Ui) {
        // First view: fill from the selected corridor and resolve once, so
        // the readouts are never empty on arrival.
        if !self.custom_loaded {
            self.custom_loaded = true;
            let name = self.selected_profile.clone();
            let fill = self
                .list
                .profiles
                .iter()
                .find(|p| name.as_deref() == Some(p.name.as_str()))
                .cloned();
            if let Some(p) = fill {
                self.fill_from_profile(&p);
            }
            self.refresh_custom();
        }
        let r = self.custom_resolve.clone();
        let needs_ack = r
            .as_ref()
            .map(|rr| rr.risk_confirm_required || rr.matched_risk == "experimental")
            .unwrap_or(false);
        egui::Frame::default()
            .fill(theme::SURFACE)
            .stroke(egui::Stroke::new(1.0, theme::LINE))
            .corner_radius(10.0)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("CUSTOM CORRIDOR")
                        .size(theme::CARD_HEADING)
                        .color(theme::MUTED),
                );
                ui.add_space(10.0);
                // Preset pills. The matching classification comes from
                // resolve's matching_preset, never from a comparison here;
                // Custom lights when the composition matches nothing.
                ui.horizontal(|ui| {
                    for p in self.list.profiles.clone() {
                        let label = if p.pill_label.is_empty() {
                            p.name.clone()
                        } else {
                            p.pill_label.clone()
                        };
                        let lit = r
                            .as_ref()
                            .map(|rr| rr.matching_preset.as_deref() == Some(p.name.as_str()))
                            .unwrap_or(false);
                        let resp =
                            widgets::button(ui, &label, widgets::Btn::Secondary, !self.busy());
                        if lit {
                            ui.painter().rect_stroke(
                                resp.rect,
                                8.0,
                                egui::Stroke::new(1.5, theme::ACCENT),
                                egui::StrokeKind::Outside,
                            );
                        }
                        if resp.clicked() {
                            self.fill_from_profile(&p);
                            self.refresh_custom();
                        }
                        ui.add_space(8.0);
                    }
                    let lit = matches!(&r, Some(rr) if rr.matching_preset.is_none());
                    let resp = widgets::button(
                        ui,
                        "Custom",
                        widgets::Btn::Secondary,
                        !self.busy() && !lit,
                    );
                    if lit {
                        ui.painter().rect_stroke(
                            resp.rect,
                            8.0,
                            egui::Stroke::new(1.5, theme::ACCENT),
                            egui::StrokeKind::Outside,
                        );
                    }
                });
                ui.add_space(14.0);
                // Sliders. The value label echoes what is held; the readouts
                // refresh on release, one resolve call, never mid-drag.
                let named: Vec<crate::NamedTick> = r
                    .as_ref()
                    .map(|rr| rr.named_ticks.clone())
                    .unwrap_or_default();
                let spec_w = r
                    .as_ref()
                    .map(|rr| rr.ranges.window.clone())
                    .unwrap_or_default();
                let wdisp = crate::fmt_tokens(self.custom_window.round() as u64);
                // The window visits only Strata's dropdown values in range
                // (owner's observation, 2027-01-01): an index slider over
                // resolve's choices, never a uniform grid that lands on
                // values the engine would refuse.
                let rel = if spec_w.choices.is_empty() {
                    Self::slider_row_f(
                        ui,
                        "Context window",
                        &mut self.custom_window,
                        &spec_w,
                        &[],
                        &wdisp,
                    )
                } else {
                    Self::slider_row_choices(
                        ui,
                        "Context window",
                        &mut self.custom_window,
                        &spec_w.choices,
                        &wdisp,
                    )
                };
                if rel {
                    Self::snap_to(&mut self.custom_window, &spec_w);
                    self.refresh_custom();
                }
                ui.add_space(10.0);
                let spec_r = r
                    .as_ref()
                    .map(|rr| rr.ranges.ratio.clone())
                    .unwrap_or_default();
                let rdisp = format!("{:.2}", self.custom_ratio);
                let rel = Self::slider_row_f(
                    ui,
                    "Compaction trigger ratio",
                    &mut self.custom_ratio,
                    &spec_r,
                    &named,
                    &rdisp,
                );
                if rel {
                    Self::snap_to(&mut self.custom_ratio, &spec_r);
                    self.refresh_custom();
                }
                ui.add_space(10.0);
                let spec_c = r
                    .as_ref()
                    .map(|rr| rr.ranges.cap.clone())
                    .unwrap_or_default();
                let cdisp = crate::fmt_tokens(self.custom_cap.round() as u64);
                let rel = Self::slider_row_f(
                    ui,
                    "Output cap per reply",
                    &mut self.custom_cap,
                    &spec_c,
                    &[],
                    &cdisp,
                );
                if rel {
                    Self::snap_to(&mut self.custom_cap, &spec_c);
                    self.refresh_custom();
                }
                // The readout row: four values, every one verbatim from the
                // resolve payload. Margin under the wall wears the warning
                // tint at zero because zero is the honest face of a
                // composition pressed against the wall.
                ui.add_space(14.0);
                widgets::rule(ui);
                ui.add_space(10.0);
                let trig = r
                    .as_ref()
                    .and_then(|rr| rr.trigger)
                    .map(crate::fmt_tokens)
                    .unwrap_or_else(|| "unknown".into());
                let muw = r.as_ref().and_then(|rr| rr.margin_under_wall);
                let muw_str = match muw {
                    Some(n) => crate::fmt_signed(n),
                    None => "unknown".into(),
                };
                let muw_tint = match muw {
                    Some(n) if n <= 0 => theme::WARN,
                    _ => theme::TEXT,
                };
                let cyc = r
                    .as_ref()
                    .map(|rr| {
                        if rr.cycle_estimate.is_empty() {
                            "unknown".to_string()
                        } else {
                            format!("~{} tokens", rr.cycle_estimate)
                        }
                    })
                    .unwrap_or_else(|| "unknown".into());
                let ceil = r
                    .as_ref()
                    .and_then(|rr| rr.input_ceiling)
                    .map(crate::fmt_signed)
                    .unwrap_or_else(|| "unknown".into());
                ui.horizontal_top(|ui| {
                    Self::readout(ui, "TRIGGER POINT", &trig, theme::TEXT);
                    ui.add_space(48.0);
                    Self::readout(ui, "MARGIN UNDER THE WALL", &muw_str, muw_tint);
                    ui.add_space(48.0);
                    Self::readout(ui, "ESTIMATED COMPACTION CYCLE", &cyc, theme::TEXT);
                    ui.add_space(48.0);
                    Self::readout(ui, "INPUT CEILING", &ceil, theme::TEXT);
                });
                ui.add_space(8.0);
                // The always-present explanation slot (D13, 2027-01-02): one
                // collapsed row in every state, a per-state header, and a
                // belly that is CLI-owned prose where the CLI owns it and the
                // standing guide where it does not. The gray provenance line
                // it replaces is absorbed into the safe-state belly, so the
                // card has one home for explanations and never reshapes when
                // the state changes: the row is present in every state.
                let (expl_header, expl_body) = match r.as_ref() {
                    Some(rr) if !rr.wall_note.is_empty() => (
                        "What a negative margin means".to_string(),
                        rr.wall_note.clone(),
                    ),
                    Some(rr) if needs_ack && rr.risk_statement.is_some() => (
                        "Why this needs your acknowledgement".to_string(),
                        rr.risk_statement.clone().unwrap_or_default(),
                    ),
                    Some(rr) if !rr.gate_ok => {
                        ("Why Apply is locked".to_string(), rr.gate_reasons.join(" "))
                    }
                    Some(rr) if rr.matching_preset.is_none() => (
                        "Why this cannot be applied yet".to_string(),
                        rr.apply_note.clone(),
                    ),
                    Some(rr) => (
                        "How to read these numbers".to_string(),
                        format!("{} {}", READING_GUIDE, rr.card_note),
                    ),
                    None => (
                        "How to read these numbers".to_string(),
                        READING_GUIDE.to_string(),
                    ),
                };
                widgets::expander(
                    ui,
                    "custom-card",
                    &expl_header,
                    &expl_body,
                    &mut self.custom_expl_open,
                );
                // One blunt banner class at a time: danger for a gate
                // violation, warning plus acknowledgement for a risk class,
                // and the calm gate-pass line only in the absence of both.
                // The block reserves a fixed vertical slot measured at the
                // current width (D13, 2027-01-02), so a class switch never
                // reshapes the card: the Apply row below sits at the same
                // height in every class. The slot is the tallest of the
                // classes' natural heights, measured without drawing.
                if let Some(rr) = &r {
                    let danger_text = rr.gate_reasons.join(" ");
                    let warn_text = rr.risk_statement.clone().unwrap_or_default();
                    let calm_text = rr.gate_pass_note.clone();
                    let ack_text = "I understand the risks and want to apply this corridor.";
                    let slot = Self::banner_slot_height(
                        ui,
                        &danger_text,
                        &warn_text,
                        &calm_text,
                        ack_text,
                        needs_ack,
                    );
                    ui.add_space(10.0);
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), slot),
                        egui::Sense::hover(),
                    );
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    if !rr.gate_ok {
                        widgets::banner(&mut child, theme::DANGER_TEXT, &danger_text, "");
                    } else if needs_ack {
                        widgets::banner(&mut child, theme::WARN, &warn_text, "");
                        child.add_space(8.0);
                        widgets::ack_row(&mut child, &mut self.custom_ack, ack_text);
                    } else if !calm_text.is_empty() {
                        // Same box, same type scale as the danger and warn
                        // classes (owner's observation, 2027-01-01): the
                        // calm line is a banner like the others, tinted OK,
                        // so switching class never reshapes the layout.
                        widgets::banner(&mut child, theme::OK, &calm_text, "");
                    }
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let gate_ok = r.as_ref().map(|rr| rr.gate_ok).unwrap_or(false);
                    let matching = r
                        .as_ref()
                        .map(|rr| rr.matching_preset.is_some())
                        .unwrap_or(false);
                    let can_apply =
                        !self.busy() && gate_ok && matching && (!needs_ack || self.custom_ack);
                    let preset = r
                        .as_ref()
                        .and_then(|rr| rr.matching_preset.clone())
                        .unwrap_or_default();
                    if widgets::button(ui, "Apply corridor", widgets::Btn::Primary, can_apply)
                        .clicked()
                    {
                        let mut args = vec![
                            "apply".to_string(),
                            preset.clone(),
                            "--skip-poll".to_string(),
                        ];
                        if needs_ack {
                            args.push("--i-know-risks".to_string());
                        }
                        self.run_cli(&format!("apply {preset}"), args);
                    }
                    ui.add_space(10.0);
                    widgets::button(ui, "Save as preset…", widgets::Btn::Secondary, false);
                });
                ui.add_space(8.0);
                let button_note = match &r {
                    Some(rr) if !rr.gate_ok || rr.matching_preset.is_none() => {
                        rr.apply_note.clone()
                    }
                    Some(rr) => rr.save_note.clone(),
                    None => String::new(),
                };
                if !button_note.is_empty() {
                    ui.label(
                        egui::RichText::new(button_note)
                            .size(theme::META)
                            .color(theme::FAINT),
                    );
                }
                if !self.custom_err.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(&self.custom_err)
                            .size(theme::HINT)
                            .color(theme::DANGER_TEXT),
                    );
                }
            });
    }

    /// Height of the reserved banner slot (D13, 2027-01-02): the tallest of
    /// the three banner classes' natural heights at the current width, plus
    /// the acknowledgement row when the warning class needs it. Measured with
    /// Painter::layout (no drawing), so the Apply row below the slot never
    /// moves when the class switches (owner's decision, 2027-01-02).
    fn banner_slot_height(
        ui: &mut egui::Ui,
        danger: &str,
        warn: &str,
        calm: &str,
        ack: &str,
        needs_ack: bool,
    ) -> f32 {
        let w = ui.available_width();
        // The banner's text wraps inside its frame: 16+16 of margin, a 12 px
        // dot, and a 10 px gap before the text. The horizontal row is at
        // least 20 px tall (the right slot), and the frame adds 12+12.
        let banner_w = (w - 54.0).max(1.0);
        let banner_h = |text: &str| {
            let g = ui.painter().layout(
                text.to_string(),
                egui::FontId::new(theme::BODY, egui::FontFamily::Proportional),
                theme::TEXT,
                banner_w,
            );
            g.rect.height().max(20.0) + 24.0
        };
        let mut slot = banner_h(danger).max(banner_h(calm));
        if needs_ack {
            // The acknowledgement row: an 18 px box plus 10+10 of margin,
            // its label wrapping inside 12+12 of margin, the box, and a
            // 10 px gap.
            let g = ui.painter().layout(
                ack.to_string(),
                egui::FontId::new(theme::HINT, egui::FontFamily::Proportional),
                theme::TEXT,
                (w - 52.0).max(1.0),
            );
            let ack_h = g.rect.height().max(18.0) + 20.0;
            slot = slot.max(banner_h(warn) + 8.0 + ack_h);
        }
        slot
    }

    /// Fill the held slider values and the inherited KV mode from a preset.
    fn fill_from_profile(&mut self, p: &crate::ProfileInfo) {
        if let Some(w) = p.window {
            self.custom_window = w as f64;
        }
        // maxout is the profile's own output cap; `cap` in the list contract
        // is the bound route's ceiling and does not identify the preset.
        if let Some(c) = p.maxout.or(p.cap) {
            self.custom_cap = c as f64;
        }
        if let Some(r) = p.ratio {
            self.custom_ratio = r;
        }
        self.custom_kv = p.kv.clone();
    }

    /// One resolve call for the held values. Called on slider release and on
    /// preset clicks, never mid-drag (owner's call, 2027-01-01).
    fn refresh_custom(&mut self) {
        let rstr = format!("{:.2}", self.custom_ratio);
        let w = self.custom_window.round() as u64;
        let c = self.custom_cap.round() as u64;
        let mut args = vec![
            "resolve".to_string(),
            w.to_string(),
            rstr.clone(),
            c.to_string(),
        ];
        if !self.custom_kv.is_empty() {
            args.push("--kv".to_string());
            args.push(self.custom_kv.clone());
        }
        args.push("--json".to_string());
        let label = format!("resolve {w} {rstr} {c}");
        self.run_cli(&label, args);
    }

    /// One slider row: title left, held value right in monospace, the track
    /// over the CLI-declared range, step ticks, and named ticks from the CLI.
    /// Returns true when the pointer released, which is the only moment the
    /// readouts refresh.
    fn slider_row_f(
        ui: &mut egui::Ui,
        title: &str,
        value: &mut f64,
        spec: &crate::RangeSpec,
        named: &[crate::NamedTick],
        display: &str,
    ) -> bool {
        Self::slider_title(ui, title, display);
        if spec.max <= spec.min {
            // No resolve payload yet: a disabled placeholder, never a
            // fabricated range.
            ui.add_enabled(false, egui::Slider::new(value, 0.0..=1.0).show_value(false));
            return false;
        }
        let w = ui.available_width();
        // egui's Slider allocates its own response from Spacing::slider_width
        // and ignores the rect handed to it, so the row's width has to be
        // pushed into the style before the add (owner's observation,
        // 2027-01-02): without this the drawn track stops at the 100px
        // default while the tick ruler spans the row, and the handle never
        // reaches the tick it belongs to.
        ui.style_mut().spacing.slider_width = w;
        let resp = ui.add_sized(
            egui::vec2(w, 18.0),
            egui::Slider::new(value, spec.min..=spec.max)
                .show_value(false)
                .trailing_fill(true),
        );
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 16.0), egui::Sense::hover());
        let count = (((spec.max - spec.min) / spec.step.max(f64::EPSILON)).round() as usize).max(1);
        for i in 0..=count {
            // The handle travels between the track ends inset by about a
            // handle radius; step ticks share that inset (owner's
            // observation, 2027-01-01).
            let x = rect.left() + 8.0 + (i as f32 / count as f32) * (rect.width() - 16.0);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(egui::pos2(x - 0.5, rect.top()), egui::vec2(1.0, 5.0)),
                0.0,
                theme::LINE,
            );
        }
        for nt in named {
            let frac = (((nt.at - spec.min) / (spec.max - spec.min)).clamp(0.0, 1.0)) as f32;
            let x = rect.left() + 8.0 + frac * (rect.width() - 16.0);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(egui::pos2(x - 1.0, rect.top()), egui::vec2(2.0, 6.0)),
                0.0,
                theme::MUTED,
            );
            ui.painter().text(
                egui::pos2(x, rect.top() + 8.0),
                egui::Align2::CENTER_TOP,
                format!("{:.2} {}", nt.at, nt.label),
                egui::FontId::new(theme::META, egui::FontFamily::Proportional),
                theme::FAINT,
            );
        }
        // drag_stopped is the release frame: the only moment the readouts
        // refresh (owner's call, 2027-01-01).
        resp.drag_stopped()
    }

    /// Snap a held value onto the CLI-declared step grid. Control plumbing:
    /// the grid is a CLI fact, no corridor number is computed here (D1).
    fn snap_to(value: &mut f64, spec: &crate::RangeSpec) {
        if spec.step > 0.0 {
            let n = ((*value - spec.min) / spec.step).round();
            *value = (spec.min + n * spec.step).clamp(spec.min, spec.max);
        }
    }

    /// One cell of the readout row: a small-caps heading over a monospace
    /// value, the value always verbatim CLI output.
    /// The title row shared by both slider kinds: label left, current value
    /// right in monospace.
    fn slider_title(ui: &mut egui::Ui, title: &str, display: &str) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(theme::BODY)
                    .color(theme::TEXT)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(display)
                        .monospace()
                        .size(theme::BODY)
                        .color(theme::TEXT),
                );
            });
        });
    }

    /// The window slider visits only the values Strata's dropdown accepts.
    /// The choices list is CLI output (resolve's ranges.window.choices, the
    /// dropdown fact filtered to the declared range), so the slider snaps to
    /// real values by construction and never offers an intermediate the
    /// engine would refuse (owner's observation, 2027-01-01). The handle is
    /// an index into that list; a tick marks every accepted value.
    fn slider_row_choices(
        ui: &mut egui::Ui,
        title: &str,
        value: &mut f64,
        choices: &[f64],
        display: &str,
    ) -> bool {
        Self::slider_title(ui, title, display);
        if choices.is_empty() {
            // No resolve payload yet: a disabled placeholder, never a
            // fabricated set of choices.
            ui.add_enabled(false, egui::Slider::new(value, 0.0..=1.0).show_value(false));
            return false;
        }
        let n = choices.len();
        let mut idx = 0usize;
        let mut best = f64::INFINITY;
        for (i, c) in choices.iter().enumerate() {
            let d = (c - *value).abs();
            if d < best {
                best = d;
                idx = i;
            }
        }
        let mut idx_f = idx as f64;
        let w = ui.available_width();
        // Same style push as slider_row_f: the track must span the row so
        // the handle and the tick ruler share one geometry.
        ui.style_mut().spacing.slider_width = w;
        let resp = ui.add_sized(
            egui::vec2(w, 18.0),
            egui::Slider::new(&mut idx_f, 0.0..=(n as f64 - 1.0))
                .step_by(1.0)
                .show_value(false)
                .trailing_fill(true),
        );
        idx = idx_f.round() as usize;
        *value = choices[idx.min(n - 1)];
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 16.0), egui::Sense::hover());
        for (i, c) in choices.iter().enumerate() {
            let frac = if n > 1 {
                i as f32 / (n as f32 - 1.0)
            } else {
                0.5
            };
            let x = rect.left() + 8.0 + frac * (rect.width() - 16.0);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(egui::pos2(x - 1.0, rect.top()), egui::vec2(2.0, 6.0)),
                0.0,
                theme::MUTED,
            );
            ui.painter().text(
                egui::pos2(x, rect.top() + 8.0),
                egui::Align2::CENTER_TOP,
                format!("{}K", (c / 1024.0).round() as u64),
                egui::FontId::new(theme::META, egui::FontFamily::Proportional),
                theme::FAINT,
            );
        }
        resp.drag_stopped()
    }

    fn readout(ui: &mut egui::Ui, heading: &str, value: &str, tint: egui::Color32) {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(heading)
                    .size(theme::META)
                    .color(theme::FAINT),
            );
            ui.label(
                egui::RichText::new(value)
                    .monospace()
                    .size(theme::BODY)
                    .color(tint),
            );
        });
    }
}
