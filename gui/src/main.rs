// Corridor — a novice-friendly GUI over the strata-dsh-corridor CLI.
//
// Design rule: the bash CLI is the single source of truth for corridor math
// and for every write. This app only (a) runs CLI commands as subprocesses,
// (b) parses their --json output, and (c) renders it in plain language.
// Nothing here re-implements the gate arithmetic; the numbers shown come
// verbatim from `list --json` / `status --json`.

mod theme;

use eframe::egui;
use serde::Deserialize;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- CLI JSON

#[derive(Deserialize, Clone, Default)]
struct ProfileInfo {
    name: String,
    #[serde(default)]
    window: Option<u64>,
    #[serde(default)]
    trigger: Option<u64>,
    #[serde(default)]
    cap: Option<u64>,
    #[serde(default)]
    margin_left: Option<u64>,
    #[serde(default)]
    room: Option<u64>,
    #[serde(default)]
    risk: String,
    #[serde(default)]
    quality: String,
    #[serde(default)]
    cadence: String,
    #[serde(default)]
    kv_quality: String,
    #[serde(default)]
    gate_ok: bool,
}

#[derive(Deserialize, Clone, Default)]
struct ListJson {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    profiles: Vec<ProfileInfo>,
}

#[derive(Deserialize, Clone, Default)]
struct StatusProfile {
    #[serde(default)]
    name: String,
    #[serde(default)]
    window: Option<u64>,
    #[serde(default)]
    trigger: Option<u64>,
    #[serde(default)]
    cap: Option<u64>,
    #[serde(default)]
    margin_left: Option<u64>,
    #[serde(default)]
    room: Option<u64>,
    #[serde(default)]
    risk: String,
    #[serde(default)]
    quality: String,
    #[serde(default)]
    cadence: String,
    #[serde(default)]
    gate_ok: bool,
}

#[derive(Deserialize, Clone, Default)]
struct StatusJson {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    wall: Option<u64>,
    #[serde(default)]
    believed: Option<u64>,
    #[serde(default)]
    max_tokens: Option<u64>,
    #[serde(default)]
    ratio_patch: Option<f64>,
    #[serde(default)]
    instance: String,
    #[serde(default)]
    kv: String,
    #[serde(default)]
    kv_quality: String,
    #[serde(default)]
    profile: Option<Box<StatusProfile>>,
    #[serde(default)]
    verdict: String,
    #[serde(default)]
    drift_reasons: Vec<String>,
    #[serde(default)]
    warnings: Vec<String>,
    #[serde(default)]
    engine_warnings: Vec<String>,
}

// ---------------------------------------------------------------- CLI plumbing

#[derive(Clone)]
struct CmdOut {
    code: i32,
    stdout: String,
    stderr: String,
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

fn fmt_tokens(n: u64) -> String {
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

fn fmt_window(n: u64) -> String {
    let k = n / 1024;
    format!("{} ({:?}K)", fmt_tokens(n), k)
}

/// Plain-language fix hints for the drift reasons the CLI reports.
fn drift_fix_hint(reason: &str) -> &'static str {
    if reason.contains("patch ratio") {
        "The compaction policy on the DSH side disagrees. Press “Apply” in the Apply tab — the policy hot-reloads, no restart needed."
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
enum Tab {
    Status,
    Apply,
    Baselines,
    Watch,
}

struct CorridorApp {
    cli: Option<String>,
    tx: Sender<(String, CmdOut)>,
    rx: Receiver<(String, CmdOut)>,
    inflight: usize,
    busy_label: String,

    status: Option<StatusJson>,
    status_err: String,
    list: ListJson,

    tab: Tab,
    selected_profile: Option<String>,
    know_risks: bool,
    dry_run_out: String,
    last_apply_out: String,

    snap_tag: String,
    revert_target: String,
    confirm_revert: bool,
    baseline_tags: Vec<String>,

    watch_secs: u32,
    watch_out: String,

    auto_refresh: bool,
    last_refresh: Instant,

    last_label: String,
    last_output: String,
    show_details: bool,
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
            tab: Tab::Status,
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
            last_label: String::new(),
            last_output: String::new(),
            show_details: false,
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

    fn busy(&self) -> bool {
        self.inflight > 0
    }

    fn run_cli(&mut self, label: &str, args: Vec<String>) {
        let Some(cli) = self.cli.clone() else {
            self.status_err = "Corridor CLI not found. Set CORRIDOR_CLI to strata-dsh-corridor.sh.".to_string();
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
        if let Some(p) = &self.selected_profile {
            args.insert(1, p.clone());
        }
        self.run_cli("status", args);
    }

    fn refresh_list(&mut self) {
        self.run_cli("list", vec!["list".to_string(), "--json".to_string()]);
    }

    fn drain_results(&mut self) {
        while let Ok((label, out)) = self.rx.try_recv() {
            self.inflight = self.inflight.saturating_sub(1);
            self.last_label = label.clone();
            let mut text = format!("$ strata-dsh-corridor {}\n\n{}", args_of(&label), out.stdout);
            if !out.stderr.trim().is_empty() {
                text.push_str(&format!("\n-- stderr --\n{}", out.stderr));
            }
            text.push_str(&format!("\n[exit code {}]", out.code));
            self.last_output = text;

            match label.as_str() {
                "status" => {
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
                _ if label.starts_with("dry-run") => {
                    self.dry_run_out = out.stdout;
                    self.show_details = true;
                }
                _ if label.starts_with("apply") || label.starts_with("revert") || label.starts_with("snapshot") => {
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
    // Reconstruct a readable command line for the details pane.
    match label.split_once(' ') {
        Some((cmd, rest)) => format!("{cmd} {rest} --json"),
        None => label.to_string(),
    }
}

// ---------------------------------------------------------------- UI

impl eframe::App for CorridorApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_results();

        // Auto-refresh every 5 s while idle.
        if self.auto_refresh && !self.busy() && self.last_refresh.elapsed() > Duration::from_secs(5) {
            self.refresh_status();
        }
        if self.busy() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // ---- top bar
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(egui::RichText::new("Corridor").size(18.0));
                ui.label(
                    egui::RichText::new("Strata ↔ DSH context corridor")
                        .weak()
                        .size(12.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.busy() {
                        ui.spinner();
                        ui.label(egui::RichText::new(format!("running: {}…", self.busy_label)).weak());
                    }
                    ui.checkbox(&mut self.auto_refresh, "auto-refresh");
                    if ui
                        .add_enabled(!self.busy(), egui::Button::new("Refresh now"))
                        .clicked()
                    {
                        self.refresh_status();
                        self.refresh_list();
                    }
                });
            });
            // verdict pill
            if let Some(s) = &self.status {
                let aligned = s.verdict == "ALIGNED";
                let (fill, text) = if aligned {
                    (
                        egui::Color32::from_rgb(27, 94, 32),
                        "ALIGNED — Strata's wall and DSH's window agree",
                    )
                } else {
                    (
                        egui::Color32::from_rgb(183, 28, 28),
                        "DRIFT — the two sides disagree; do not trust session fill until fixed",
                    )
                };
                egui::Frame::default()
                    .fill(fill)
                    .corner_radius(6)
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(text).color(egui::Color32::WHITE).strong());
                        });
                    });
            } else if !self.status_err.is_empty() {
                ui.colored_label(egui::Color32::from_rgb(183, 28, 28), &self.status_err);
            } else {
                ui.label(egui::RichText::new("Reading current state…").weak());
            }
        });

        // ---- tab bar
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (tab, name) in [
                    (Tab::Status, "Status & profiles"),
                    (Tab::Apply, "Apply a corridor"),
                    (Tab::Baselines, "Baselines"),
                    (Tab::Watch, "Watch"),
                ] {
                    let selected = self.tab == tab;
                    if ui
                        .add_enabled(!self.busy(), egui::Button::new(name).selected(selected))
                        .clicked()
                    {
                        self.tab = tab;
                    }
                }
            });
        });

        // ---- details (raw output, never swallowed)
        egui::Panel::bottom("details")
            .resizable(true)
            .show(ui, |ui| {
                let header = if self.last_label.is_empty() {
                    "Details — raw output of the last command".to_string()
                } else {
                    format!("Details — last command: {}", self.last_label)
                };
                egui::CollapsingHeader::new(header)
                    .default_open(self.show_details)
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
                                        .size(12.0),
                                    )
                                    .wrap(),
                                );
                            });
                    });
            });

        // ---- central content
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Status => self.ui_status(ui),
            Tab::Apply => self.ui_apply(ui),
            Tab::Baselines => self.ui_baselines(ui),
            Tab::Watch => self.ui_watch(ui),
        });
    }
}

impl CorridorApp {
    // ------------------------------------------------------------ Status tab
    fn ui_status(&mut self, ui: &mut egui::Ui) {
        let Some(s) = self.status.clone() else {
            ui.centered_and_justified(|ui| {
                ui.spinner();
                ui.label("Reading the live corridor state…");
            });
            return;
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            // ---- the five numbers, in novice language
            ui.heading("The corridor right now");
            ui.add_space(4.0);
            egui::Grid::new("status_grid")
                .num_columns(2)
                .spacing([24.0, 6.0])
                .show(ui, |ui| {
                    let tile = |ui: &mut egui::Ui, name: &str, value: String, note: &str| {
                        ui.strong(name);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(value).monospace().size(14.0));
                            if !note.is_empty() {
                                ui.label(egui::RichText::new(note).weak().size(11.0));
                            }
                        });
                        ui.end_row();
                    };
                    tile(
                        ui,
                        "What Strata allows (the engine wall)",
                        s.wall.map(fmt_window).unwrap_or_else(|| "unreachable".into()),
                        "Strata's live n_ctx — the hard ceiling every request must fit under",
                    );
                    tile(
                        ui,
                        "What DSH thinks the window is",
                        s.believed.map(fmt_window).unwrap_or_else(|| "no request yet".into()),
                        "From the last logged request; must equal the wall above",
                    );
                    tile(
                        ui,
                        "Output cap per reply",
                        s.max_tokens.map(fmt_tokens).unwrap_or_else(|| "unknown".into()),
                        "Largest single reply DSH will ask for",
                    );
                    tile(
                        ui,
                        "Compaction trigger ratio",
                        match s.ratio_patch {
                            Some(r) => format!("{r}"),
                            None => "none (DSH default 0.9 — zero margin!)".into(),
                        },
                        "Compaction starts at window × ratio; 0.75 is the verified corridor value",
                    );
                    tile(
                        ui,
                        "KV memory mode",
                        s.kv.clone(),
                        &s.kv_quality,
                    );
                });

            // ---- drift / warnings as sentences
            if !s.drift_reasons.is_empty() {
                ui.add_space(8.0);
                ui.colored_label(
                    egui::Color32::from_rgb(183, 28, 28),
                    egui::RichText::new("Why this is DRIFT:").strong(),
                );
                for r in &s.drift_reasons {
                    ui.label(egui::RichText::new(format!("•  {r}")).color(egui::Color32::LIGHT_RED));
                    ui.indent("hint", |ui| {
                        ui.label(egui::RichText::new(format!("→  {}", drift_fix_hint(r))).weak().size(12.0));
                    });
                }
            }
            for w in &s.warnings {
                ui.colored_label(
                    egui::Color32::from_rgb(249, 168, 37),
                    egui::RichText::new(format!("!  {w}")),
                );
            }
            if !s.engine_warnings.is_empty() {
                ui.add_space(4.0);
                egui::CollapsingHeader::new(format!(
                    "Engine log warnings ({} recent) — informational",
                    s.engine_warnings.len()
                ))
                .show(ui, |ui| {
                    for w in &s.engine_warnings {
                        ui.label(egui::RichText::new(w).monospace().size(11.0).weak());
                    }
                });
            }

            // ---- profile cards
            ui.add_space(10.0);
            ui.heading("Corridors you can switch between");
            ui.label(
                egui::RichText::new(
                    "Each corridor is a whole declaration: Strata window + DSH window + compaction policy + KV mode. \
                     The gate arithmetic below comes from the CLI — this app never recomputes it.",
                )
                .weak()
                .size(12.0),
            );
            ui.add_space(4.0);
            for p in self.list.profiles.clone() {
                self.profile_card(ui, &p);
            }
            if self.list.profiles.is_empty() {
                ui.label(egui::RichText::new("(no profiles loaded — press Refresh now)").weak());
            }
        });
    }

    fn profile_card(&mut self, ui: &mut egui::Ui, p: &ProfileInfo) {
        let selected = self.selected_profile.as_deref() == Some(p.name.as_str());
        let frame = egui::Frame::group(ui.style()).stroke(
            if selected {
                egui::Stroke::new(2.0, egui::Color32::from_rgb(46, 125, 50))
            } else {
                egui::Stroke::NONE
            },
        );
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let header = ui.selectable_label(selected, egui::RichText::new(&p.name).strong().size(14.0));
                if header.clicked() {
                    self.selected_profile = Some(p.name.clone());
                }
                if p.risk == "experimental" {
                    ui.colored_label(
                        egui::Color32::from_rgb(249, 168, 37),
                        egui::RichText::new("EXPERIMENTAL — needs the risk checkbox").strong(),
                    );
                }
                if let Some(w) = p.window {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(fmt_window(w)).monospace());
                    });
                }
            });
            if p.gate_ok {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "gate ok:  trigger {} + output {} = {} ≤ {}   (margin left {})",
                            p.trigger.map(fmt_tokens).unwrap_or_default(),
                            p.cap
                                .zip(p.trigger)
                                .map(|(c, t)| fmt_tokens(c - t))
                                .unwrap_or_default(),
                            p.cap.map(fmt_tokens).unwrap_or_default(),
                            p.window.map(fmt_tokens).unwrap_or_default(),
                            p.margin_left.map(fmt_tokens).unwrap_or_default(),
                        ))
                        .monospace()
                        .size(12.0),
                    );
                });
                ui.label(
                    egui::RichText::new(format!(
                        "compaction cadence ≈ {} tokens of growth between summaries  ·  KV: {}",
                        p.cadence, p.kv_quality
                    ))
                    .weak()
                    .size(12.0),
                );
                if !p.quality.is_empty() {
                    ui.group(|ui| {
                        ui.label(
                            egui::RichText::new(format!("Quality tradeoff:  {}", p.quality))
                                .italics()
                                .size(12.0),
                        );
                    });
                }
            } else {
                ui.colored_label(
                    egui::Color32::from_rgb(183, 28, 28),
                    "This profile FAILS the corridor gate — the CLI will refuse it. See profiles/<name>.env.",
                );
            }
        });
        ui.add_space(4.0);
    }

    // ------------------------------------------------------------ Apply tab
    fn ui_apply(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Switch to a corridor");
            ui.label(
                egui::RichText::new(
                    "Preview first — the dry run prints exactly what will change and writes nothing. \
                     Applying writes the DSH compaction policy (hot-reloads) and Strata's instance file; \
                     you then click Unload → Load in Strata.",
                )
                .weak()
                .size(12.0),
            );
            ui.add_space(6.0);

            // profile picker
            ui.strong("Target corridor:");
            for p in self.list.profiles.clone() {
                let selected = self.selected_profile.as_deref() == Some(p.name.as_str());
                let mut disabled = !p.gate_ok;
                if p.risk == "experimental" && !self.know_risks {
                    disabled = true;
                }
                let label = if p.gate_ok {
                    format!("{}  —  {}", p.name, p.window.map(fmt_window).unwrap_or_default())
                } else {
                    format!("{}  (gate fails — refused)", p.name)
                };
                let resp = ui.add_enabled(!disabled, egui::RadioButton::new(selected, label));
                if resp.clicked() {
                    self.selected_profile = Some(p.name.clone());
                }
                if p.risk == "experimental" {
                    ui.indent("exp", |ui| {
                        ui.checkbox(
                            &mut self.know_risks,
                            "I understand the experimental risks (VRAM margin, #2090 exposure) — mirrors --i-know-risks",
                        );
                    });
                }
            }

            ui.add_space(8.0);
            let Some(prof) = self.selected_profile.clone() else {
                ui.label("Pick a corridor above first.");
                return;
            };
            let prof_experimental = self
                .list
                .profiles
                .iter()
                .any(|p| p.name == prof && p.risk == "experimental");
            let blocked = prof_experimental && !self.know_risks;
            if blocked {
                ui.colored_label(
                    egui::Color32::from_rgb(249, 168, 37),
                    "This corridor is experimental — tick the risk checkbox to unlock.",
                );
            }

            ui.horizontal(|ui| {
                let preview = ui
                    .add_enabled(!self.busy() && !blocked, egui::Button::new("Preview changes (dry run)"))
                    .clicked();
                if preview {
                    self.run_cli(
                        &format!("dry-run {prof}"),
                        vec![
                            "apply".into(),
                            prof.clone(),
                            "--dry-run".into(),
                            "--skip-poll".into(),
                        ],
                    );
                }
                let go = ui
                    .add_enabled(!self.busy() && !blocked, egui::Button::new("Apply for real"))
                    .clicked();
                if go {
                    let mut args = vec!["apply".to_string(), prof.clone(), "--skip-poll".to_string()];
                    if prof_experimental {
                        args.push("--i-know-risks".to_string());
                    }
                    self.run_cli(&format!("apply {prof}"), args);
                }
            });

            // dry-run preview
            if !self.dry_run_out.is_empty() {
                ui.add_space(6.0);
                ui.strong("Planned changes (dry run — nothing was written):");
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&self.dry_run_out).monospace().size(12.0))
                            .wrap(),
                    );
                });
            }

            // after a real apply: manual steps
            if !self.last_apply_out.is_empty() && self.last_label.starts_with("apply") {
                ui.add_space(8.0);
                ui.strong("Apply finished — your remaining manual steps:");
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label("1.  In Strata: click Unload, then Load, for this model (Strata has no control API — this one click is irreducible).");
                    ui.label("2.  Wait for the engine to come back (the CLI polls automatically when run from a terminal; here, press “Re-check now” below).");
                    ui.label("3.  If status still says DRIFT about the DSH window: set contextWindow and max output token in Cherry Studio's provider config for the gateway model, then restart DSH.");
                    ui.add_space(4.0);
                    if ui.add_enabled(!self.busy(), egui::Button::new("Re-check now")).clicked() {
                        self.refresh_status();
                    }
                });
                egui::CollapsingHeader::new("Raw apply output").show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&self.last_apply_out).monospace().size(12.0))
                            .wrap(),
                    );
                });
            }
        });
    }

    // ------------------------------------------------------------ Baselines tab
    fn ui_baselines(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Baselines — your safety nets");
            ui.label(
                egui::RichText::new(
                    "“shipped (known-good)” is the configuration verified healthy on 2026-12-30, bundled with the app. \
                     “pristine” is whatever you had when you first applied a corridor. Every apply/revert also drops \
                     timestamped backups under the toolkit's logs/backups/.",
                )
                .weak()
                .size(12.0),
            );
            ui.add_space(8.0);

            ui.strong("Capture a snapshot");
            ui.horizontal(|ui| {
                ui.label("tag:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.snap_tag)
                        .desired_width(180.0)
                        .hint_text("e.g. before-512k"),
                );
                let tag = self.snap_tag.trim().to_string();
                if ui
                    .add_enabled(!self.busy() && !tag.is_empty(), egui::Button::new("Snapshot now"))
                    .clicked()
                {
                    self.run_cli("snapshot", vec!["snapshot".into(), tag]);
                    self.snap_tag.clear();
                }
            });

            ui.add_space(12.0);
            ui.strong("Revert to");
            for t in self.baseline_tags.clone() {
                let selected = self.revert_target == t;
                let key = t.split(' ').next().unwrap_or(&t).to_string();
                if ui
                    .add_enabled(!self.busy(), egui::RadioButton::new(selected, t.clone()))
                    .clicked()
                {
                    self.revert_target = t.clone();
                }
                let _ = key;
            }
            ui.add_space(6.0);
            if ui
                .add_enabled(!self.busy(), egui::Button::new("Revert…"))
                .clicked()
            {
                self.confirm_revert = true;
            }
            if self.confirm_revert {
                egui::Window::new("Confirm revert")
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx_of(ui), |ui| {
                        ui.label(format!(
                            "Restore “{}”? This overwrites cordis.patch.yml and the Strata instance file.\n\
                             A backup of the current state is kept first.",
                            self.revert_target
                        ));
                        ui.horizontal(|ui| {
                            if ui.button("Yes, revert").clicked() {
                                self.confirm_revert = false;
                                let target = self.revert_target.clone();
                                let arg = if target.starts_with("shipped") {
                                    "shipped".to_string()
                                } else if target.starts_with("pristine") {
                                    "pristine".to_string()
                                } else {
                                    target.clone()
                                };
                                self.run_cli("revert", vec!["revert".into(), "--to".into(), arg, "--skip-poll".into()]);
                            }
                            if ui.button("Cancel").clicked() {
                                self.confirm_revert = false;
                            }
                        });
                    });
            }

            if !self.last_apply_out.is_empty()
                && (self.last_label.starts_with("revert") || self.last_label.starts_with("snapshot"))
            {
                ui.add_space(8.0);
                egui::CollapsingHeader::new(format!("Raw output — {}", self.last_label)).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&self.last_apply_out).monospace().size(12.0))
                            .wrap(),
                    );
                });
            }
        });
    }

    // ------------------------------------------------------------ Watch tab
    fn ui_watch(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Watch — after you change anything");
            ui.label(
                egui::RichText::new(
                    "Runs the CLI's watch command: tails the session log for request/context and compaction events, \
                     and the engine log for #2090 / VRAM warnings, for the chosen number of seconds. \
                     Send a message in DSH while it watches, then look for a compaction event.",
                )
                .weak()
                .size(12.0),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("watch for");
                ui.add(egui::DragValue::new(&mut self.watch_secs).range(5..=600).speed(5.0));
                ui.label("seconds");
                if ui
                    .add_enabled(!self.busy(), egui::Button::new("Start watching"))
                    .clicked()
                {
                    self.watch_out.clear();
                    self.run_cli(
                        "watch",
                        vec!["watch".into(), self.watch_secs.to_string()],
                    );
                }
            });
            if !self.watch_out.is_empty() {
                ui.add_space(8.0);
                ui.strong("What happened:");
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&self.watch_out).monospace().size(12.0))
                            .wrap(),
                    );
                });
            }
        });
    }
}

/// Small helper so the confirm modal can reach the egui context.
fn ctx_of(ui: &egui::Ui) -> &egui::Context {
    ui.ctx()
}

fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1024.0, 760.0])
            .with_min_inner_size([780.0, 540.0])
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