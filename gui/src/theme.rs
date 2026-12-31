//! The one place Corridor's colours, fonts and type scale live.
//!
//! The palette is KDE Breeze Dark, taken straight from the colour scheme file
//! on the owner's machine (`/usr/share/color-schemes/BreezeDark.colors`) so the
//! app sits natively in Plasma. Three tones are derived rather than copied, and
//! the reasons are recorded here: the scheme has no token for hairline borders
//! or hover fills, and two of its own pairings fail contrast on a dark
//! background (white on Breeze blue measures 2.6:1, and `ForegroundNegative`
//! measures 4.2:1 — below the 4.5:1 that AA asks of body-size text). Where the
//! scheme had no answer we derived one; where its answer failed contrast we
//! lifted it and kept the pure token for strokes and badges.
//!
//! Fonts are loaded from the system at startup: Cantarell (Plasma's UI face)
//! for prose and Fira Code for anything numeric or command-shaped — Fira Code
//! disambiguates the characters that matter in token counts (`0` vs `O`,
//! `1` vs `l`). If a file is missing the app falls back to egui's bundled
//! fonts rather than refusing to start, because a GUI that will not open on a
//! machine without those fonts is worse than a slightly plainer one.
//!
//! egui 0.37's font model has no weight dimension — families are ordered
//! fallback lists under two slots, Proportional and Monospace — so emphasis is
//! carried by size and colour instead of by bold faces. `RichText::strong()`
//! is still used where text is semantically emphasised, but nothing relies on
//! it rendering heavier.

use eframe::egui::{self, Color32, Context, FontData, FontDefinitions, FontFamily, Stroke, Style};
use std::path::Path;
use std::sync::Arc;

// -- Breeze Dark tokens ------------------------------------------------------
// [Colors:View] BackgroundNormal — the page body sits at the deepest tone.
pub const BG: Color32 = Color32::from_rgb(0x14, 0x16, 0x18);
// [Colors:Window] BackgroundNormal — chrome: sidebar, status bar, popups.
pub const SURFACE: Color32 = Color32::from_rgb(0x20, 0x23, 0x26);
// [Colors:Button] BackgroundNormal — cards, inputs, secondary buttons.
pub const SURFACE2: Color32 = Color32::from_rgb(0x29, 0x2c, 0x30);
// Derived: one step above the button tone, used for hover fills.
pub const RAISED: Color32 = Color32::from_rgb(0x3b, 0x41, 0x47);
// Derived: hairline borders and separators; the scheme has no line token.
pub const LINE: Color32 = Color32::from_rgb(0x31, 0x36, 0x3b);
// ForegroundNormal.
pub const TEXT: Color32 = Color32::from_rgb(0xfc, 0xfc, 0xfc);
// ForegroundInactive.
pub const MUTED: Color32 = Color32::from_rgb(0xa1, 0xa9, 0xb1);
// Derived: ForegroundInactive pulled toward BG; de-emphasised meta only.
pub const FAINT: Color32 = Color32::from_rgb(0x77, 0x7d, 0x83);
// Selection / DecorationFocus / ForegroundActive — Breeze blue.
pub const ACCENT: Color32 = Color32::from_rgb(0x3d, 0xae, 0xe9);
// Derived: dark text on accent measures ~7:1; Breeze's own white-on-blue is 2.6:1.
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(0x10, 0x14, 0x18);
// ForegroundPositive.
pub const OK: Color32 = Color32::from_rgb(0x27, 0xae, 0x60);
// ForegroundNeutral.
pub const WARN: Color32 = Color32::from_rgb(0xf6, 0x74, 0x00);
// ForegroundNegative — strokes, badges and outlines keep the pure token.
pub const DANGER: Color32 = Color32::from_rgb(0xda, 0x44, 0x53);
// Derived: the negative lifted to clear AA 4.5:1 for text on dark.
pub const DANGER_TEXT: Color32 = Color32::from_rgb(0xe2, 0x59, 0x6a);

// -- type scale (owner-approved: 15 px body, 24 px page titles) --------------
pub const BODY: f32 = 15.0;
pub const BUTTON: f32 = 14.0;
pub const PAGE_TITLE: f32 = 24.0;
pub const CARD_HEADING: f32 = 11.0;
pub const HINT: f32 = 13.0;
pub const VALUE: f32 = 14.0;
pub const META: f32 = 12.0;

/// System font files, in the order we try them. First existing file wins.
const CANTARELL: [&str; 2] = [
    "/usr/share/fonts/abattis-cantarell-fonts/Cantarell-Regular.otf",
    "/usr/share/fonts/abattis-cantarell-vf-fonts/Cantarell-VF.otf",
];
const FIRA_CODE: [&str; 1] = ["/usr/share/fonts/fira-code/FiraCode-Regular.ttf"];

/// Apply the whole look in one call: visuals, fonts and type scale.
pub fn install(ctx: &Context) {
    install_fonts(ctx);
    ctx.set_visuals(visuals());
    ctx.style_mut_of(egui::Theme::Dark, apply_styles);
}

fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.extreme_bg_color = BG;
    v.faint_bg_color = SURFACE2;
    v.hyperlink_color = ACCENT;
    // The selection block is a dark blue and the glyphs over it are ACCENT.
    // egui paints selected text with selection.stroke.color over a
    // selection.bg_fill rectangle (paint_text_selection), so the two must
    // contrast: with both set to ACCENT the digits inside an edit field were
    // blue-on-blue — the owner's 2026-12-31 screenshot showed a "blue filled
    // square" with the number invisible until a second click deselected it.
    // The stroke keeps its second role as the focused text edit's frame
    // outline ("while focused, the frame is outlined in the selection
    // color"), so ACCENT there also keeps the focus ring bright. Verified the
    // app has no sliders, progress bars or selected-class buttons, whose
    // fills would also read these two colors.
    v.selection.bg_fill = Color32::from_rgb(0x1e, 0x3c, 0x4c); // ACCENT over BG, a quarter
    v.selection.stroke = Stroke::new(1.0, ACCENT);

    v.widgets.inactive.bg_fill = SURFACE2;
    v.widgets.inactive.weak_bg_fill = SURFACE2;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.hovered.bg_fill = RAISED;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.bg_fill = RAISED;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.open.bg_fill = SURFACE2;
    v
}

/// Load Cantarell and Fira Code from the system, prepending them to the
/// proportional and monospace fallback chains. Missing files are skipped.
fn install_fonts(ctx: &Context) {
    let mut fonts: FontDefinitions = FontDefinitions::default();
    let mut touched = false;

    if let Some(path) = CANTARELL.iter().find(|p| Path::new(p).exists()) {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "Cantarell".to_string(),
                Arc::new(FontData::from_owned(bytes)),
            );
            if let Some(chain) = fonts.families.get_mut(&FontFamily::Proportional) {
                chain.insert(0, "Cantarell".to_string());
            }
            touched = true;
        }
    }
    if let Some(path) = FIRA_CODE.iter().find(|p| Path::new(p).exists()) {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "Fira Code".to_string(),
                Arc::new(FontData::from_owned(bytes)),
            );
            if let Some(chain) = fonts.families.get_mut(&FontFamily::Monospace) {
                chain.insert(0, "Fira Code".to_string());
            }
            touched = true;
        }
    }
    if touched {
        ctx.set_fonts(fonts);
    }
}

/// The approved type scale and Breeze-sized spacing.
fn apply_styles(style: &mut Style) {
    style.text_styles = [
        (
            egui::TextStyle::Body,
            egui::FontId::new(BODY, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Button,
            egui::FontId::new(BUTTON, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Heading,
            egui::FontId::new(PAGE_TITLE, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::new(META, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(VALUE, FontFamily::Monospace),
        ),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    // The spinners' digits render in Fira Code: the owner's suggestion,
    // 2026-12-31, and the app's language for every other value. The style
    // feeds both sides of a click — the button-mode value atom and the
    // edit-mode text field read it — so the number is the same font before
    // and after the click, and every digit occupies the same cell. The
    // watch field's width floor is what keeps the row from jumping; this is
    // the consistency layer on top of it. VALUE and BUTTON are both 14, so
    // nothing changes size, and the widest content ("watch for 600
    // seconds" with monospace digits) still fits under that floor.
    style.drag_value_text_style = egui::TextStyle::Monospace;
    style.spacing.window_margin = egui::Margin {
        left: 14,
        right: 14,
        top: 10,
        bottom: 10,
    };
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.icon_spacing = 6.0;
    // Solid scrollbars that reserve a gutter instead of floating over the
    // content. egui's default is a floating bar drawn on top of whatever is
    // under it, which the owner marked on 2026-12-31: "scrollbar overlaps the
    // app's elements" — the bar sat over the Refresh button and the card
    // borders. With floating off, the bar allocates its own space and the
    // content shrinks to make room, so nothing is ever covered.
    style.spacing.scroll.floating = false;
}
