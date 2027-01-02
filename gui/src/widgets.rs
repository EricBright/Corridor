//! The shared UI atoms every page is built from.
//!
//! Each atom exists because the mockups repeat it: a page header that states
//! what the page is for, a bordered card with an uppercase heading, the
//! title-plus-hint-left / value-right setting row, three button styles that
//! make affordances legible (primary commits, secondary previews, danger
//! reverts), and small pills for state badges. Keeping them here means a page
//! file describes *content*, not chrome — which is what makes fast iteration
//! cheap: a layout tweak touches one atom and every page follows.

use eframe::egui::{self, Color32, Rect};

use crate::theme;

/// Blend `fg` over `bg` by `alpha`, the way the mockups' translucent fills do.
pub fn blend(fg: Color32, bg: Color32, alpha: f32) -> Color32 {
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * alpha).round() as u8;
    Color32::from_rgb(
        mix(bg.r(), fg.r()),
        mix(bg.g(), fg.g()),
        mix(bg.b(), fg.b()),
    )
}

/// A 1 px hairline in the border tone, spanning the available width.
pub fn rule(ui: &mut egui::Ui) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::LINE);
}

/// Page title plus the one-line statement of what the page is for. The second
/// half exists so a novice can tell reading from doing before clicking anything.
pub fn page_header(ui: &mut egui::Ui, title: &str, desc: &str) {
    ui.label(
        egui::RichText::new(title)
            .size(theme::PAGE_TITLE)
            .color(theme::TEXT),
    );
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(desc)
            .size(theme::HINT)
            .color(theme::MUTED),
    );
    ui.add_space(12.0);
}

/// A bordered card with an uppercase heading, the card pattern from the mockups.
pub fn card(ui: &mut egui::Ui, heading: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::default()
        .fill(theme::SURFACE)
        .stroke(egui::Stroke::new(1.0, theme::LINE))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            // Pin the card to the page's full width. egui sizes a Frame to
            // its content's desired width, so a card whose content is one
            // short label — the Watch page's empty state, a lone capture row
            // — would otherwise shrink to a mid-page island. A zero-height
            // row spanning the available width makes the desired width the
            // page width, and every card then shares the page's edges.
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 0.0), egui::Sense::hover());
            ui.label(
                egui::RichText::new(heading.to_uppercase())
                    .size(theme::CARD_HEADING)
                    .color(theme::MUTED),
            );
            ui.add_space(8.0);
            add(ui);
        });
}

/// Title and hint on the left, value on the right, hairline below — the
/// setting-row pattern repopull uses and the mockups kept.
pub fn setting_row(
    ui: &mut egui::Ui,
    title: &str,
    hint: &str,
    value: &str,
    value_color: Color32,
    mono: bool,
) {
    // The right-hand value is painted into a bounded rect instead of a
    // with_layout child: an unbounded Align::Center child swallows the whole
    // remaining height and centres itself in it, which is what left the first
    // desktop screenshots with floating controls and missing rows.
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
        ui.painter().text(
            egui::pos2(rect.right() - 4.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            value,
            egui::FontId::new(
                theme::VALUE,
                if mono {
                    egui::FontFamily::Monospace
                } else {
                    egui::FontFamily::Proportional
                },
            ),
            value_color,
        );
    });
    // Tighter rhythm: the mockups pack a row at ~53 px and these rows measured
    // ~75 on the owner's window. The trailing space is the part of the pitch
    // under my control without touching the type scale.
    ui.add_space(5.0);
    rule(ui);
    ui.add_space(5.0);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    /// The committing action: filled Breeze blue.
    Primary,
    /// Preview / snapshot: neutral surface with a hairline.
    Secondary,
    /// Revert: outline only, negative tone.
    Danger,
}

/// One of exactly three button styles, so affordance is legible without reading.
pub fn button(ui: &mut egui::Ui, label: &str, kind: Btn, enabled: bool) -> egui::Response {
    let (fill, stroke, text_color) = match kind {
        Btn::Primary => (theme::ACCENT, egui::Stroke::NONE, theme::ACCENT_TEXT),
        Btn::Secondary => (
            theme::SURFACE2,
            egui::Stroke::new(1.0, theme::LINE),
            theme::TEXT,
        ),
        Btn::Danger => (
            Color32::TRANSPARENT,
            egui::Stroke::new(1.0, theme::DANGER),
            theme::DANGER_TEXT,
        ),
    };
    ui.add_enabled(
        enabled,
        egui::Button::new(
            egui::RichText::new(label)
                .size(theme::BUTTON)
                .color(text_color)
                .strong(),
        )
        .fill(fill)
        .stroke(stroke)
        .min_size(egui::vec2(0.0, 34.0)),
    )
}

/// A small state badge (gate ok, ACTIVE, EXPERIMENTAL, bundled, …).
pub fn pill(ui: &mut egui::Ui, label: &str, fg: Color32) {
    egui::Frame::default()
        .fill(blend(fg, theme::SURFACE, 0.15))
        .stroke(egui::Stroke::new(1.0, blend(fg, theme::SURFACE, 0.35)))
        .corner_radius(10.0)
        .inner_margin(egui::Margin {
            left: 8,
            right: 8,
            top: 2,
            bottom: 2,
        })
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(theme::META)
                    .color(fg)
                    .strong(),
            );
        });
}

/// A sidebar navigation row: accent bar and filled background when selected.
pub fn nav(ui: &mut egui::Ui, label: &str, selected: bool, badge: Option<&str>) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::click());
    let fill = if selected || resp.hovered() {
        theme::SURFACE2
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 8.0, fill);
    if selected {
        let bar = Rect::from_two_pos(
            egui::pos2(rect.left(), rect.top() + 4.0),
            egui::pos2(rect.left() + 3.0, rect.bottom() - 4.0),
        );
        ui.painter().rect_filled(bar, 2.0, theme::ACCENT);
    }
    ui.painter().text(
        egui::pos2(rect.left() + 20.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::new(theme::BODY, egui::FontFamily::Proportional),
        if selected { theme::TEXT } else { theme::MUTED },
    );
    if let Some(b) = badge {
        let bw = 26.0;
        let bx = rect.right() - bw - 8.0;
        let badge_rect = Rect::from_two_pos(
            egui::pos2(bx, rect.center().y - 9.0),
            egui::pos2(bx + bw, rect.center().y + 9.0),
        );
        ui.painter().rect_filled(badge_rect, 9.0, theme::RAISED);
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            b,
            egui::FontId::new(theme::META, egui::FontFamily::Proportional),
            theme::TEXT,
        );
    }
    resp.clicked()
}

/// A radio row: a drawn circle that lights when selected, with the label
/// beside it. egui's RadioButton draws its circle in the dark theme's
/// noninteractive tone, which on a dark card is nearly invisible — the owner
/// marked the revert-to radios 2026-12-31. This draws its own ring in a tone
/// that reads against the card, fills it when selected, and takes the click on
/// the whole row so the target is never the tiny circle.
pub fn radio_row(ui: &mut egui::Ui, selected: bool, text: &str) -> bool {
    let frame = egui::Frame::default()
        .fill(if selected {
            blend(theme::ACCENT, theme::SURFACE2, 0.12)
        } else {
            Color32::TRANSPARENT
        })
        .stroke(egui::Stroke::new(
            if selected { 1.5 } else { 1.0 },
            if selected { theme::ACCENT } else { theme::LINE },
        ))
        .corner_radius(8.0)
        .inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 9,
            bottom: 9,
        });
    let ir = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            let (circle_rect, _) =
                ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            if selected {
                ui.painter()
                    .circle_filled(circle_rect.center(), 9.0, theme::ACCENT);
                ui.painter()
                    .circle_filled(circle_rect.center(), 3.5, theme::ACCENT_TEXT);
            } else {
                ui.painter().circle(
                    circle_rect.center(),
                    8.0,
                    Color32::TRANSPARENT,
                    egui::Stroke::new(1.5, theme::MUTED),
                );
            }
            ui.add_space(10.0);
            ui.add(egui::Label::new(
                egui::RichText::new(text)
                    .size(theme::HINT)
                    .color(theme::TEXT),
            ));
        });
    });
    let resp = ui.interact(
        ir.response.rect,
        ui.make_persistent_id(("radio_row", text)),
        egui::Sense::click(),
    );
    if resp.clicked() {
        return true;
    }
    false
}

/// The experimental-risk acknowledgement: a bordered row with a drawn box.
/// The owner marked it 2026-12-31 — "checkbox almost invisible" — and they
/// were right: egui draws its checkbox square in the dark theme's
/// noninteractive tone, so the one control that unlocks Apply was the least
/// visible thing on the card. This row draws its own box in a tone that reads
/// against the card, lights its fill and border when acknowledged, and takes
/// the click on the whole row so the target is never a 14 px square.
pub fn ack_row(ui: &mut egui::Ui, on: &mut bool, text: &str) {
    let frame = egui::Frame::default()
        .fill(if *on {
            blend(theme::ACCENT, theme::SURFACE2, 0.12)
        } else {
            theme::SURFACE2
        })
        .stroke(egui::Stroke::new(
            if *on { 1.5 } else { 1.0 },
            if *on { theme::ACCENT } else { theme::LINE },
        ))
        .corner_radius(8.0)
        .inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 10,
            bottom: 10,
        });
    let ir = frame.show(ui, |ui| {
        ui.horizontal_top(|ui| {
            let (box_rect, _) =
                ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            if *on {
                ui.painter().rect_filled(box_rect, 4.0, theme::ACCENT);
                ui.painter().text(
                    box_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "✓",
                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                    theme::ACCENT_TEXT,
                );
            } else {
                ui.painter().rect(
                    box_rect,
                    4.0,
                    Color32::TRANSPARENT,
                    egui::Stroke::new(1.5, theme::MUTED),
                    egui::StrokeKind::Middle,
                );
            }
            ui.add_space(10.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .size(theme::HINT)
                        .color(theme::TEXT),
                )
                .wrap(),
            );
        });
    });
    // The whole row is the click target; interacting after the frame puts this
    // response on top of everything drawn inside.
    let resp = ui.interact(
        ir.response.rect,
        ui.make_persistent_id("ack_row"),
        egui::Sense::click(),
    );
    if resp.clicked() {
        *on = !*on;
    }
}

/// A pill-shaped on/off switch, the mockups' style. egui's checkbox reads as
/// a form field; the mockups draw a switch, and a switch reads as a stable
/// setting with two states — which is what auto-refresh is.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(44.0, 24.0), egui::Sense::click());
    let track = if *on { theme::ACCENT } else { theme::SURFACE2 };
    let stroke = if *on {
        egui::Stroke::NONE
    } else {
        egui::Stroke::new(1.0, theme::LINE)
    };
    ui.painter()
        .rect(rect, 12.0, track, stroke, egui::StrokeKind::Middle);
    let knob_x = if *on {
        rect.right() - 12.0
    } else {
        rect.left() + 12.0
    };
    ui.painter().circle_filled(
        egui::pos2(knob_x, rect.center().y),
        8.0,
        if *on {
            theme::ACCENT_TEXT
        } else {
            theme::MUTED
        },
    );
    if response.clicked() {
        *on = !*on;
    }
}

/// The verdict banner at the top of Status: a tinted card with a status dot.
pub fn banner(ui: &mut egui::Ui, tint: Color32, text: &str, right: &str) {
    egui::Frame::default()
        .fill(blend(tint, theme::BG, 0.10))
        .stroke(egui::Stroke::new(1.0, blend(tint, theme::BG, 0.35)))
        .corner_radius(10.0)
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 12,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 6.0, tint);
                ui.add_space(10.0);
                // Wraps: at narrow window widths the banner's sentence is
                // longer than the card, and a non-wrapping label clipped it
                // mid-word (measured at 1146 px, 2026-12-31).
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(text)
                            .size(theme::BODY)
                            .color(tint)
                            .strong(),
                    )
                    .wrap(),
                );
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 20.0),
                    egui::Sense::hover(),
                );
                ui.painter().text(
                    egui::pos2(rect.right() - 4.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    right,
                    egui::FontId::new(theme::META, egui::FontFamily::Proportional),
                    theme::MUTED,
                );
            });
        });
}

/// The always-present explanation slot (D13, 2027-01-02): one collapsed row
/// in every state, a per-state header, and a belly that expands on click.
/// Collapsed it is a single line, so the card's height never depends on which
/// state is showing; expansion is user-initiated, so growing is graceful
/// rather than a jump. The belly draws whatever prose it is given, verbatim:
/// the caller owns the wording (CLI-owned for the resolve states, static
/// guide text for the safe state), and this widget draws.
pub fn expander(ui: &mut egui::Ui, id: &str, header: &str, body: &str, open: &mut bool) {
    let frame = egui::Frame::default()
        .fill(theme::SURFACE2)
        .stroke(egui::Stroke::new(1.0, theme::LINE))
        .corner_radius(8.0)
        .inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 8,
            bottom: 8,
        });
    let ir = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(if *open { "▾" } else { "▸" })
                    .size(theme::HINT)
                    .color(theme::MUTED),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(header)
                    .size(theme::HINT)
                    .color(theme::TEXT),
            );
        });
    });
    // The whole row is the click target, the same pattern ack_row uses.
    let resp = ui.interact(
        ir.response.rect,
        ui.make_persistent_id(("expander", id)),
        egui::Sense::click(),
    );
    if resp.clicked() {
        *open = !*open;
    }
    if *open && !body.is_empty() {
        ui.add_space(6.0);
        // A faint accent tint keeps the belly distinct from the alarm banners
        // (amber and red) while staying calmer than they are: this is an
        // explanation, not a warning (owner's mockup review, 2027-01-02).
        egui::Frame::default()
            .fill(blend(theme::ACCENT, theme::BG, 0.06))
            .stroke(egui::Stroke::new(
                1.0,
                blend(theme::ACCENT, theme::BG, 0.25),
            ))
            .corner_radius(8.0)
            .inner_margin(egui::Margin {
                left: 12,
                right: 12,
                top: 10,
                bottom: 10,
            })
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(body)
                        .size(theme::HINT)
                        .color(theme::MUTED),
                );
            });
    }
}
