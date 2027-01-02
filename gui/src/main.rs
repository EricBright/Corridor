// Corridor — a novice-friendly GUI over the strata-dsh-corridor CLI.
//
// Design rule: the bash CLI is the single source of truth for corridor math
// and for every write. This app only (a) runs CLI commands as subprocesses,
// (b) parses their --json output, and (c) renders it in plain language.
// Nothing here re-implements the gate arithmetic; the numbers shown come
// verbatim from `list --json` / `status --json`.
//
// Structure: this file owns the app state, the CLI plumbing and the window
// shell (sidebar rail, status bar, page routing). Pages live in `pages/`,
// the layer-2 secrets file the CLI sources in `overrides.rs`, shared atoms
// in `widgets.rs`, colour and type in `theme.rs`. The mockups
// the layout follows live in corridor-gui-mockups/ at the repo root.

mod overrides;
mod pages;
mod theme;
mod widgets;

use eframe::egui;
use serde::Deserialize;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- CLI JSON

#[derive(Deserialize, Clone, Default)]
pub(crate) struct ProfileInfo {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) window: Option<u64>,
    #[serde(default)]
    pub(crate) trigger: Option<u64>,
    #[serde(default)]
    pub(crate) cap: Option<u64>,
    #[serde(default)]
    pub(crate) margin_left: Option<u64>,
    pub(crate) risk: String,
    #[serde(default)]
    pub(crate) quality: String,
    #[serde(default)]
    pub(crate) cadence: String,
    pub(crate) gate_ok: bool,
    // Additive in wave 2: the custom card fills its sliders and its KV
    // inheritance from these, so the classification and the pill names stay
    // CLI-owned (D1). An older CLI without them leaves the defaults.
    #[serde(default)]
    pub(crate) ratio: Option<f64>,
    #[serde(default)]
    pub(crate) pill_label: String,
    #[serde(default)]
    pub(crate) kv: String,
    // The profile's own max-output. `cap` in this contract is the bound
    // route's ceiling, not the profile's maxout; the custom card fills its
    // cap slider from maxout so a pill click yields a triple that matches.
    #[serde(default)]
    pub(crate) maxout: Option<u64>,
}

#[derive(Deserialize, Clone, Default)]
pub(crate) struct ListJson {
    pub(crate) profiles: Vec<ProfileInfo>,
}

/// The corridor-resolve/v1 payload behind the custom corridor card. Only the
/// fields the card reads are declared: the contract is additive, so
/// undeclared keys are ignored, never missed. Every value here is verbatim
/// CLI output; the card draws no arithmetic (D1).
#[derive(Deserialize, Clone, Default)]
pub(crate) struct ResolveJson {
    #[serde(default)]
    pub(crate) matching_preset: Option<String>,
    #[serde(default)]
    pub(crate) trigger: Option<u64>,
    #[serde(default)]
    pub(crate) margin_under_wall: Option<i64>,
    #[serde(default)]
    pub(crate) input_ceiling: Option<i64>,
    #[serde(default)]
    pub(crate) cycle_estimate: String,
    #[serde(default)]
    pub(crate) gate_ok: bool,
    #[serde(default)]
    pub(crate) gate_reasons: Vec<String>,
    #[serde(default)]
    pub(crate) risk_confirm_required: bool,
    #[serde(default)]
    pub(crate) risk_statement: Option<String>,
    #[serde(default)]
    pub(crate) matched_risk: String,
    #[serde(default)]
    pub(crate) apply_note: String,
    #[serde(default)]
    pub(crate) gate_pass_note: String,
    #[serde(default)]
    pub(crate) save_note: String,
    #[serde(default)]
    pub(crate) card_note: String,
    /// The negative-margin explanation (D13): empty when the margin under the
    /// wall is zero, positive, or the wall is unknown; the CLI-owned sentence
    /// otherwise. Additive to corridor-resolve/v1.
    #[serde(default)]
    pub(crate) wall_note: String,
    #[serde(default)]
    pub(crate) named_ticks: Vec<NamedTick>,
    #[serde(default)]
    pub(crate) ranges: ResolveRanges,
}

#[derive(Deserialize, Clone, Default)]
pub(crate) struct ResolveRanges {
    #[serde(default)]
    pub(crate) window: RangeSpec,
    #[serde(default)]
    pub(crate) ratio: RangeSpec,
    #[serde(default)]
    pub(crate) cap: RangeSpec,
}

/// One slider's declared grid: the CLI's facts, displayed and snapped to,
/// never recomputed here (D1).
#[derive(Deserialize, Clone, Default)]
pub(crate) struct RangeSpec {
    #[serde(default)]
    pub(crate) min: f64,
    #[serde(default)]
    pub(crate) max: f64,
    #[serde(default)]
    pub(crate) step: f64,
    // Additive in the polish batch: for the window, the dropdown values in
    // range, so the slider visits only values Strata accepts.
    #[serde(default)]
    pub(crate) choices: Vec<f64>,
}

#[derive(Deserialize, Clone, Default)]
pub(crate) struct NamedTick {
    #[serde(default)]
    pub(crate) at: f64,
    #[serde(default)]
    pub(crate) label: String,
}

/// The active profile block inside `status --json`. Only the margin the CLI
/// computed is rendered (the "no warnings — with N tokens of margin" line);
/// the rest of the profile block is the CLI's to interpret, and the GUI does
/// not re-implement any of it (decision D1). serde ignores keys a struct
/// omits, so the contract stays intact in the CLI, which owns it.
#[derive(Deserialize, Clone, Default)]
struct StatusProfile {
    #[serde(default)]
    pub(crate) margin_left: Option<u64>,
}

/// One capability warning, exactly as the CLI classifies it (wave 1 of
/// docs/plan-capability-check.md). The GUI never recomputes the class or the
/// severity: it picks a tint from the handed string and paints the handed
/// sentence (decision D1). The CLI also emits per-warning served/declared
/// lists; the facade does not read them, because the capability card already
/// shows the top-level lists, and serde ignores keys the struct omits.
#[derive(Deserialize, Clone, Default)]
pub(crate) struct CapabilityWarning {
    #[serde(default)]
    pub(crate) class: String,
    #[serde(default)]
    pub(crate) severity: String,
    #[serde(default)]
    pub(crate) action: String,
}

#[derive(Deserialize, Clone, Default)]
pub(crate) struct StatusJson {
    pub(crate) wall: Option<u64>,
    pub(crate) believed: Option<u64>,
    pub(crate) max_tokens: Option<u64>,
    pub(crate) ratio_patch: Option<f64>,
    pub(crate) kv: String,
    pub(crate) kv_quality: String,
    pub(crate) profile: Option<Box<StatusProfile>>,
    pub(crate) verdict: String,
    pub(crate) drift_reasons: Vec<String>,
    pub(crate) warnings: Vec<String>,
    pub(crate) engine_warnings: Vec<String>,
    // Capability keys, all defaulted so an older CLI without them still
    // parses: an empty capability_state means "no capability data", and the
    // status page then renders no capability surface at all.
    #[serde(default)]
    pub(crate) capability_state: String,
    #[serde(default)]
    pub(crate) capability_class: String,
    #[serde(default)]
    pub(crate) capability_served: Vec<String>,
    #[serde(default)]
    pub(crate) capability_declared: Vec<String>,
    #[serde(default)]
    pub(crate) capability_warnings: Vec<CapabilityWarning>,
    #[serde(default)]
    pub(crate) capability_in_effect: String,
    #[serde(default)]
    pub(crate) capability_in_effect_state: String,
}

// ---------------------------------------------------------------- CLI plumbing

#[derive(Clone)]
struct CmdOut {
    code: i32,
    stdout: String,
    stderr: String,
}

/// One entry of the recent-commands ledger: what ran, when, and whether it
/// exited zero. The ledger is the compact half of the old raw-output panel.
pub(crate) struct Recent {
    pub(crate) cmd: String,
    pub(crate) at: Instant,
    pub(crate) ok: bool,
}

/// "3 s ago" / "4 m ago" — dep-free, and more useful than a wall clock for
/// "how stale is this view".
pub(crate) fn ago(at: Instant) -> String {
    let s = at.elapsed().as_secs();
    if s < 60 {
        format!("{s} s ago")
    } else if s < 3600 {
        format!("{} m ago", s / 60)
    } else {
        format!("{} h ago", s / 3600)
    }
}

/// Locate the corridor CLI: $CORRIDOR_CLI first, then walk up from the
/// executable (dev checkout: gui/target/debug → repo root; AppImage:
/// usr/bin → ../lib/corridor/).
fn find_cli() -> Option<String> {
    if let Ok(p) = std::env::var("CORRIDOR_CLI") {
        if std::path::Path::new(&p).is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(|p| p.to_path_buf());
        for _ in 0..6 {
            let Some(d) = dir else { break };
            for cand in [
                d.join("strata-dsh-corridor.sh"),
                d.join("../lib/corridor/strata-dsh-corridor.sh"),
            ] {
                if cand.is_file() {
                    let canon = cand.canonicalize().unwrap_or(cand);
                    return Some(canon.to_string_lossy().into_owned());
                }
            }
            dir = d.parent().map(|p| p.to_path_buf());
        }
    }
    None
}

fn baseline_dir(cli: &str) -> std::path::PathBuf {
    if let Ok(p) = std::env::var("CORRIDOR_BASELINE_DIR") {
        return std::path::PathBuf::from(p);
    }
    std::path::Path::new(cli)
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .join("baseline")
}

// ---------------------------------------------------------------- formatting

pub(crate) fn fmt_tokens(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.insert(0, ',');
        }
        out.insert(0, c);
    }
    out
}

pub(crate) fn fmt_window(n: u64) -> String {
    let k = n / 1024;
    format!("{} ({:?}K)", fmt_tokens(n), k)
}

/// Signed thousands-separated formatting for readouts that can go negative
/// (margin under the wall, input ceiling): the sign is data, not decoration.
pub(crate) fn fmt_signed(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Plain-language fix hints for the drift reasons the CLI reports.
pub(crate) fn drift_fix_hint(reason: &str) -> &'static str {
    if reason.contains("patch ratio") {
        "The compaction policy on the DSH side disagrees. Press “Apply” on the Corridors page — the policy hot-reloads, no restart needed."
    } else if reason.contains("DSH believes") || reason.contains("engine wall") {
        "The two sides disagree about the window. Set the same number on both sides (Strata dropdown + Cherry Studio provider contextWindow), then Unload → Load in Strata."
    } else if reason.contains("gate") {
        "The selected profile is not internally coherent. Pick another profile, or edit profiles/<name>.env — the CLI will explain the failing rule."
    } else {
        "See docs/RUNBOOK.md in the corridor toolkit for the matching fix."
    }
}

// ---------------------------------------------------------------- app state

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Page {
    Status,
    Corridors,
    Baselines,
    Watch,
    Settings,
}

pub(crate) struct CorridorApp {
    pub(crate) cli: Option<String>,
    tx: Sender<(String, CmdOut)>,
    rx: Receiver<(String, CmdOut)>,
    inflight: usize,
    pub(crate) busy_label: String,

    pub(crate) status: Option<StatusJson>,
    pub(crate) status_err: String,
    pub(crate) list: ListJson,

    pub(crate) page: Page,
    pub(crate) selected_profile: Option<String>,
    pub(crate) know_risks: bool,
    pub(crate) dry_run_out: String,
    pub(crate) last_apply_out: String,

    pub(crate) snap_tag: String,
    pub(crate) revert_target: String,
    pub(crate) confirm_revert: bool,
    pub(crate) baseline_tags: Vec<String>,

    pub(crate) watch_secs: u32,
    pub(crate) watch_out: String,

    pub(crate) auto_refresh: bool,
    pub(crate) last_refresh: Instant,
    pub(crate) refresh_secs: u32,
    pub(crate) raw_auto: bool,
    pub(crate) cli_override: String,
    /// The Settings page's Strata API key field: the editable buffer, the
    /// show/hide flag, the status line under the field, and whether the
    /// layer-2 file has been read yet (the load happens once, on first view).
    pub(crate) api_key_buf: String,
    pub(crate) api_key_show: bool,
    pub(crate) api_key_status: String,
    pub(crate) api_key_loaded: bool,
    /// Whether a non-empty key is stored right now, so the field's hint and
    /// the save messages can say "already saved" when that is the truth
    /// instead of inviting a first-time paste.
    pub(crate) api_key_present: bool,
    /// The custom corridor card (wave 2): the three held slider values, the
    /// KV mode inherited from the last preset clicked (empty until one is,
    /// in which case the CLI falls back to its facts default), the last
    /// resolve payload, the card-local risk acknowledgement, whether the card
    /// has ever been shown (the first view fills from the selected corridor
    /// and resolves once), and the resolve error line.
    pub(crate) custom_window: f64,
    pub(crate) custom_ratio: f64,
    pub(crate) custom_cap: f64,
    pub(crate) custom_kv: String,
    pub(crate) custom_resolve: Option<ResolveJson>,
    pub(crate) custom_ack: bool,
    pub(crate) custom_loaded: bool,
    pub(crate) custom_err: String,
    /// The custom card's explanation expander: collapsed in every state by
    /// default, and the user's open/close choice survives refreshes (D13).
    pub(crate) custom_expl_open: bool,

    pub(crate) last_label: String,
    pub(crate) last_output: String,
    pub(crate) recent: Vec<Recent>,
    pub(crate) last_action: String,
    pub(crate) raw_open: bool,
    /// Bootstrap on the first frame: status and list are fetched once on
    /// startup so every page has data before the owner presses a button.
    bootstrapped: bool,
}

impl CorridorApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let (tx, rx) = channel();
        let cli = find_cli();
        let baseline_tags = Self::scan_baselines(cli.as_deref());
        Self {
            cli,
            tx,
            rx,
            inflight: 0,
            busy_label: String::new(),
            status: None,
            status_err: String::new(),
            list: ListJson::default(),
            page: Page::Status,
            selected_profile: Some("256k-corridor".to_string()),
            know_risks: false,
            dry_run_out: String::new(),
            last_apply_out: String::new(),
            snap_tag: String::new(),
            revert_target: "shipped (known-good)".to_string(),
            confirm_revert: false,
            baseline_tags,
            watch_secs: 60,
            watch_out: String::new(),
            auto_refresh: true,
            last_refresh: Instant::now(),
            refresh_secs: 5,
            bootstrapped: false,
            raw_auto: false,
            cli_override: String::new(),
            api_key_buf: String::new(),
            api_key_show: false,
            api_key_status: String::new(),
            api_key_loaded: false,
            api_key_present: false,
            custom_window: 0.0,
            custom_ratio: 0.0,
            custom_cap: 0.0,
            custom_kv: String::new(),
            custom_resolve: None,
            custom_ack: false,
            custom_loaded: false,
            custom_err: String::new(),
            custom_expl_open: false,
            last_label: String::new(),
            last_output: String::new(),
            recent: Vec::new(),
            last_action: String::new(),
            raw_open: false,
        }
    }

    fn scan_baselines(cli: Option<&str>) -> Vec<String> {
        let mut tags = vec!["shipped (known-good)".to_string()];
        if let Some(cli) = cli {
            let dir = baseline_dir(cli);
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut found: Vec<String> = entries
                    .flatten()
                    .filter(|e| e.path().is_dir())
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|t| t != "pristine" || !tags.contains(&"pristine".to_string()))
                    .collect();
                found.sort();
                if found.iter().any(|t| t == "pristine") {
                    tags.insert(1, "pristine (your captured baseline)".to_string());
                }
                for t in found {
                    if t != "pristine" && !tags.contains(&t) {
                        tags.push(t);
                    }
                }
            }
        }
        tags
    }

    pub(crate) fn busy(&self) -> bool {
        self.inflight > 0
    }

    /// The CLI path in force: a settings-page override when it points at a
    /// real file, otherwise auto-detection.
    fn effective_cli(&self) -> Option<String> {
        let o = self.cli_override.trim();
        if !o.is_empty() && std::path::Path::new(o).is_file() {
            return Some(o.to_string());
        }
        self.cli.clone()
    }

    fn run_cli(&mut self, label: &str, args: Vec<String>) {
        let Some(cli) = self.effective_cli() else {
            self.status_err =
                "Corridor CLI not found. Set CORRIDOR_CLI or a path in Settings.".to_string();
            return;
        };
        let tx = self.tx.clone();
        let label = label.to_string();
        self.inflight += 1;
        self.busy_label = label.clone();
        thread::spawn(move || {
            let out = Command::new(&cli).args(&args).output();
            let cmd_out = match out {
                Ok(o) => CmdOut {
                    code: o.status.code().unwrap_or(-1),
                    stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
                    stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
                },
                Err(e) => CmdOut {
                    code: -1,
                    stdout: String::new(),
                    stderr: format!("could not run {cli}: {e}"),
                },
            };
            let _ = tx.send((label, cmd_out));
        });
    }

    fn refresh_status(&mut self) {
        let mut args = vec!["status".to_string(), "--json".to_string()];
        // The label carries the profile so the ledger and the drawer show the
        // command as it runs ("status 256k-corridor") instead of four bare
        // "status" rows that read like a bug (owner's screenshot, 2026-12-31).
        let mut label = "status".to_string();
        if let Some(p) = &self.selected_profile {
            args.insert(1, p.clone());
            label = format!("status {p}");
        }
        self.run_cli(&label, args);
    }

    fn refresh_list(&mut self) {
        self.run_cli("list", vec!["list".to_string(), "--json".to_string()]);
    }

    fn drain_results(&mut self) {
        while let Ok((label, out)) = self.rx.try_recv() {
            self.inflight = self.inflight.saturating_sub(1);
            self.last_label = label.clone();
            let cmd = args_of(&label);
            let mut text = format!("$ strata-dsh-corridor {}\n\n{}", cmd, out.stdout);
            if !out.stderr.trim().is_empty() {
                text.push_str(&format!("\n-- stderr --\n{}", out.stderr));
            }
            text.push_str(&format!("\n[exit code {}]", out.code));
            self.last_output = text;

            // The ledger and the status bar's one-line summary: every command
            // leaves a trace somewhere the user can see.
            let ok = out.code == 0;
            self.last_action = if ok {
                format!("{cmd} · ok")
            } else {
                format!("{cmd} · failed (exit {})", out.code)
            };
            self.recent.insert(
                0,
                Recent {
                    cmd,
                    at: Instant::now(),
                    ok,
                },
            );
            self.recent.truncate(8);
            if self.raw_auto {
                self.raw_open = true;
            }

            match label.as_str() {
                // The label now carries the profile ("status 256k-corridor"),
                // so this arm matches on the prefix.
                _ if label.starts_with("status") => {
                    self.last_refresh = Instant::now();
                    match serde_json::from_str::<StatusJson>(&out.stdout) {
                        Ok(s) => {
                            self.status = Some(s);
                            self.status_err.clear();
                        }
                        Err(e) => {
                            self.status_err = format!("could not parse status JSON: {e}");
                        }
                    }
                }
                "list" => match serde_json::from_str::<ListJson>(&out.stdout) {
                    Ok(l) => self.list = l,
                    Err(e) => self.status_err = format!("could not parse list JSON: {e}"),
                },
                // The custom card's single resolve call: one payload per
                // slider release, parsed into the card's state.
                _ if label.starts_with("resolve") => {
                    match serde_json::from_str::<ResolveJson>(&out.stdout) {
                        Ok(r) => {
                            self.custom_resolve = Some(r);
                            self.custom_err.clear();
                        }
                        Err(e) => {
                            self.custom_err = format!("resolve did not return a payload: {e}");
                        }
                    }
                }
                _ if label.starts_with("dry-run") => {
                    self.dry_run_out = out.stdout;
                }
                _ if label.starts_with("apply")
                    || label.starts_with("revert")
                    || label.starts_with("snapshot") =>
                {
                    self.last_apply_out = out.stdout.clone();
                    // Mutations change the world: re-read both views.
                    self.refresh_status();
                    self.refresh_list();
                    self.baseline_tags = Self::scan_baselines(self.cli.as_deref());
                }
                "watch" => {
                    self.watch_out = if out.stdout.trim().is_empty() {
                        out.stderr.clone()
                    } else {
                        out.stdout.clone()
                    };
                }
                _ => {}
            }
        }
    }
}

fn args_of(label: &str) -> String {
    // Reconstruct a readable command line for the ledger and the drawer.
    match label.split_once(' ') {
        Some((cmd, rest)) => format!("{cmd} {rest} --json"),
        None => label.to_string(),
    }
}

// ---------------------------------------------------------------- window shell

impl eframe::App for CorridorApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_results();

        // Bootstrap: the first frame fetches both status and list, so no
        // page shows "nothing loaded" while the owner waits for the first
        // auto-refresh tick. The desktop screenshots caught exactly this:
        // the sidebar's live state arrived (status), but the Corridors page
        // stayed empty because only `status` is on the auto-refresh path.
        if !self.bootstrapped {
            self.bootstrapped = true;
            self.refresh_status();
            self.refresh_list();
        }

        // Auto-refresh on the configured interval while idle.
        if self.auto_refresh
            && !self.busy()
            && self.last_refresh.elapsed() > Duration::from_secs(self.refresh_secs as u64)
        {
            self.refresh_status();
        }
        if self.busy() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Edge panels first, central last — the order eframe 0.37 requires.
        egui::Panel::left("sidebar")
            .exact_size(248.0)
            .frame(
                egui::Frame::default()
                    .fill(theme::SURFACE)
                    .stroke(egui::Stroke::new(1.0, theme::LINE))
                    // One rail padding for the whole sidebar: the branding
                    // icon, the nav rows' highlight and the bottom rule all
                    // sit inside it, and the live block is indented below to
                    // the nav rows' text column so the rail keeps a single
                    // left edge for its text instead of two.
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show(ui, |ui| self.ui_sidebar(ui));

        egui::Panel::bottom("statusbar")
            .frame(
                egui::Frame::default()
                    .fill(theme::SURFACE)
                    .stroke(egui::Stroke::new(1.0, theme::LINE)),
            )
            .show(ui, |ui| self.ui_statusbar(ui));

        egui::CentralPanel::default()
            // A page margin, so the header and the cards share one deliberate
            // left column and the content stops crowding the sidebar divider
            // and the window's right edge.
            .frame(
                egui::Frame::default()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::same(24)),
            )
            .show(ui, |ui| match self.page {
                Page::Status => self.page_status(ui),
                Page::Corridors => self.page_corridors(ui),
                Page::Baselines => self.page_baselines(ui),
                Page::Watch => self.page_watch(ui),
                Page::Settings => self.page_settings(ui),
            });
    }
}

impl CorridorApp {
    fn ui_sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            egui::Frame::default()
                .fill(theme::ACCENT)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("↔")
                            .size(15.0)
                            .color(theme::ACCENT_TEXT)
                            .strong(),
                    );
                });
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Corridor")
                        .size(20.0)
                        .color(theme::TEXT)
                        .strong(),
                );
                ui.label(
                    egui::RichText::new("Strata ↔ DSH context corridor")
                        .size(theme::META)
                        .color(theme::MUTED),
                );
            });
        });
        ui.add_space(18.0);

        let corridors_badge = self.list.profiles.len().to_string();
        let baselines_badge = self.baseline_tags.len().to_string();
        for (label, page, badge) in [
            ("Status", Page::Status, None),
            ("Corridors", Page::Corridors, Some(corridors_badge.as_str())),
            ("Baselines", Page::Baselines, Some(baselines_badge.as_str())),
            ("Watch", Page::Watch, None),
            ("Settings", Page::Settings, None),
        ] {
            if widgets::nav(ui, label, self.page == page, badge) {
                self.page = page;
            }
            ui.add_space(6.0);
        }

        // The live block sits toward the bottom of the rail, like the
        // mockups: push it down with whatever space is left, never less. The
        // 150 reserves the live block *and* the rule and footer beneath it;
        // at 130 the footer fell past the panel's edge and never appeared.
        ui.add_space((ui.available_height() - 150.0).max(0.0));
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("LIVE STATE")
                        .size(theme::CARD_HEADING)
                        .color(theme::MUTED)
                        .strong(),
                );
                ui.add_space(6.0);
                match &self.status {
                    Some(s) => {
                        let aligned = s.verdict == "ALIGNED";
                        widgets::pill(
                            ui,
                            if aligned { "ALIGNED" } else { "DRIFT" },
                            if aligned {
                                theme::OK
                            } else {
                                theme::DANGER_TEXT
                            },
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "wall {} · ratio {}",
                                s.wall.map(crate::fmt_tokens).unwrap_or_default(),
                                s.ratio_patch.map(|r| r.to_string()).unwrap_or_default(),
                            ))
                            .size(theme::META)
                            .color(theme::MUTED),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "checked {}",
                                crate::ago(self.last_refresh)
                            ))
                            .size(theme::META)
                            .color(theme::FAINT),
                        );
                    }
                    None => {
                        ui.label(
                            egui::RichText::new("no data yet")
                                .size(theme::META)
                                .color(theme::FAINT),
                        );
                    }
                }
            });
        });
        ui.add_space(10.0);
        widgets::rule(ui);
        ui.add_space(8.0);
        // The version derives from the crate manifest, the same single
        // source the About card and the packaging recipe read, so the
        // sidebar footer can never drift from the bundle that carries it.
        // The hardcoded v0.1.0 that lived here was caught by the owner's
        // screenshot on 2027-01-01, the day the manifest said 0.2.0.
        ui.label(
            egui::RichText::new(format!(
                "v{} · {}",
                env!("CARGO_PKG_VERSION"),
                if self.cli.is_some() {
                    "CLI found"
                } else {
                    "CLI not found"
                }
            ))
            .size(theme::META)
            .color(theme::FAINT),
        );
        ui.add_space(8.0);
    }

    fn ui_statusbar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(if self.last_action.is_empty() {
                    "No commands run yet"
                } else {
                    &self.last_action
                })
                .size(theme::HINT)
                .color(theme::MUTED),
            );
            let (rect, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 20.0), egui::Sense::hover());
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.busy() {
                    ui.spinner();
                    ui.label(
                        egui::RichText::new(format!("running: {}…", self.busy_label))
                            .size(theme::META)
                            .color(theme::MUTED),
                    );
                } else {
                    // The basename, not the full path: the statusbar is a
                    // one-line summary, and a 90-character path is noise.
                    let tail = match self.cli.as_deref() {
                        Some(c) => format!("CLI: {}", c.rsplit('/').next().unwrap_or(c)),
                        None => "CLI not found".to_string(),
                    };
                    ui.label(
                        egui::RichText::new(format!("watch: idle · {tail}"))
                            .size(theme::META)
                            .color(theme::FAINT),
                    );
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 780.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("Corridor — Strata ↔ DSH context corridor"),
        ..Default::default()
    };
    eframe::run_native(
        "Corridor",
        native_options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(CorridorApp::new(cc)))
        }),
    )
}
