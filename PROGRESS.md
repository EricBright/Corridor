# PROGRESS — strata-dsh-corridor

**Version:** v1 (2026-12-30) · **Tests:** 106/106 (`test-corridor.sh`, fake tree; B.0-strengthened; Phase B config + Phase C contract tests) · **Entry point:** [README.md](README.md)

## Current state (verified 2026-12-30 ~03:00 AST, this machine)

| Item | State |
|---|---|
| Toolkit: `list` / `status` / `apply` / `revert` / `snapshot` / `watch` + `--json` | complete, committed, 106/106 tested |
| Live corridor | ALIGNED — wall 262,144 = believed 262,144; ratio 0.75; output cap 32,768; KV automatic (resolves INT8); instance `1b3a2642-0c0f…` |
| Pressure compaction | **validated live end-to-end**: fired under the 0.75 policy (session events seq 742/743/745); engine prompt dropped 224,807 → 56,297 tokens (engine log, 2026-12-30 ~03:00) |
| GUI | **Phase D complete — Path A, egui/eframe 0.37 in Rust** (D2; ARCHITECTURE.md §6): scaffold refreshed 0.32→0.37, vetted under D2 before any compile (no network-I/O crate compiles; bounded build scripts; GPU/windowing FFI), built against a shared cargo-home via `gui/cargo.sh` (sources not vendored); 21 MB stripped release ELF. Not yet smoke-tested on a real desktop (this session was headless) |
| Baselines | shipped known-good (`shipped/known-good.env`) + captured `pristine` (git-tagged, commit aabd17a) |
| Quality gates | shellcheck clean on all three scripts; B.0 falsifiability audit complete — 19 mutants, 11 survivors, all 11 killed by the strengthened suite ([docs/FALSIFIABILITY.md](docs/FALSIFIABILITY.md)) |
| Config layers | three-layer chain live: `facts/*.env` (repo defaults) → `~/.config/strata-dsh-corridor/user-overrides.env` (this machine; GUI will write it) → `CORRIDOR_*` env (tests). No hardcoded fallbacks; missing facts refuse clearly. `status --json` gained `engine_warning_classes` (fatal/informational/other #2090 split) |
| Quality gates | adopted: `gates.toml` + `.gates/baseline.json` (lint floor: zero per finding-code, 3 files in scope) + `AGENTS.md`; lint-skill `gate.py` supplies the ratchet, receipts, and frozen-suite policy; shellcheck adapter + bash pack added to the skill |

## Tonight (2026-12-29/30 session) — what happened

1. Built the corridor toolkit from the 2026-12-29/30 failure diagnosis (commit `8fac93d`; the invariant and its log evidence in [docs/INVARIANT.md](docs/INVARIANT.md)).
2. Applied `256k-corridor` live (ratio 0.75 → trigger 196,608). Compaction fired as designed and the session survived — the first end-to-end proof of the corridor on this route. (Before the fix, the default ratio 0.9 left zero margin at ~85% fill.)
3. Phase 0: CLI `--json` contract (`corridor-list/v1`, `corridor-status/v1`) + 24 new test assertions → 61/61 (commit `84c6400`).
4. GUI planned and approved by user: eframe toolkit, full panel set, named "Corridor". Scaffold written: `gui/src/main.rs` (~700 lines; parses the JSON contract, worker-thread CLI subprocesses, 4 tabs + details pane). `gui/Cargo.lock` pins the 396-package tree.
5. User raised a supply-chain objection to the 396-crate dependency surface **before any vetting was shown** — objection upheld as a process gap. Route decision deferred to the next session; options and the vetting protocol recorded in [docs/DECISIONS.md](docs/DECISIONS.md) (D2).

## 2026-12-30 daytime session — what happened

1. Architecture brainstorm at the user's request: layered design (config / logic / presentation) with a single source of truth for facts that change — recorded in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
2. GUI skin decided after weighing Qt/Kirigami (native HIG, but no pure-Rust path) against egui: **Path A — egui/eframe in Rust**, themed Plasma-like (DECISIONS.md D2). Binding user constraints: no C/C++/JS; memory-safe + statically typed preferred; supply-chain caution.
3. Quality pillars added: per-language linting + falsifiable-test audit (DECISIONS.md D7; ARCHITECTURE.md §7–8). `oxlint` confirmed not applicable (project has no JS/TS).
4. `python3-pyqt6` 6.12.1-1.fc45 confirmed to exist (user ran `dnf info`) — Path B was feasible but not chosen.
5. Flowing-prose writing style adopted and made durable (README "Writing style" section); all seven docs reflowed, tables and code blocks verified byte-identical against the prior state (commit `41974b7`). Published git history left untouched per the convention.
6. `shellcheck` 0.12.0 installed (brew, via `ujust bazzite-cli`) — the D7 bash gate is unblocked. First run over the toolkit triaged 38 findings into 6 real — dead `PROFILE_FILE` assignment (`strata-dsh-corridor.sh:103`), dead locals `risk`/`w` in `cmd_list` (`:256`), a printf with 9 format specifiers but 8 arguments in the `list` header (`:255`), a pipefail `grep -q` race in the revert pristine-tag check (`:535`), `local`-declaration masking a return value (`:546`), and a missing shell directive in `lib/corridor-common.sh` — plus ~32 false positives or deliberate idioms (the multi-empty-assignment declarations at `:55–59`, cross-file palette vars, `&&`/`||` patterns in the test harness). Code fixes are queued for after the B.0 audit lands, so the files the audit reads stay frozen. Also present now: `jq`, `yq`. `cargo-deny`/`cargo-vet` are not installed — a Phase-D concern, network-gated like the rest of the vetting protocol.

7. Phase B.0 complete end-to-end: falsifiability audit (19 mutants → 8 killed, 11 survived; no lying tests found) + all 12 worklist strengthenings implemented (+27 assertions → **88/88**); every survivor re-run against the strengthened suite and killed, M4a documented as hand-verified instead (untestable in a single-threaded tree). Verdicts: [docs/FALSIFIABILITY.md](docs/FALSIFIABILITY.md).
8. The six real shellcheck findings fixed; CLI, lib, and suite are lint-clean (shellcheck 0.12.0).
9. User observation recorded (RUNBOOK "Concurrent sessions and subagents"): the main session's fill stays still while a background subagent's Strata-side count climbs — expected (separate contexts), but whether subagent sessions inherit the managed compaction policy is **unverified**; watch a long-running subagent cross ~196K without compacting. Queued for Phase B: classify the `#2090` variants (informational chunk-loan vs fatal no-chunk-fits) so `status` distinguishes harmless from actionable engine warnings.
10. Phase B complete: incidental facts (ports, paths, log patterns, dropdown values, KV quality prose) extracted from code into `facts/environment.env` + `facts/models.env`, with the user-overrides layer (`~/.config/strata-dsh-corridor/user-overrides.env`, outside the repo — the app stays host-agnostic: move the HDD or rename a folder and only the overrides change) and `CORRIDOR_*` env kept as the test hook. Hardcoded fallbacks removed; the toolkit refuses when the facts layer is incomplete. **Stage-1 gate passed:** `list --json` byte-identical to the pre-extraction golden; `status --json` differs only in the new `engine_warning_classes` field and the live log's grown contents. The `#2090` classification landed additively — and the live log supplied the fuel: a third variant (prompt-chunk shrink, first seen under the concurrent subagent load) classifies as informational. Suite 88 → **102/102**; all three scripts lint-clean. Golden baseline re-captured with a provenance note (`.golden-corridor/NOTES.md`, outside the repo). Also confirmed installed: `cargo-deny` 0.22.3 and `cargo-vet` 0.10.5 — the Phase D vetting tools are ready when the protocol starts.
11. Phase C complete: the gate protocol is adopted. `gates.toml` is a hand-written profile (the repo is bash — the skill's JS/Rust/Python auto-detection does not cover it, and the suite sits at the repo root), carrying a shellcheck lint gate (the skill gained a shellcheck adapter + a `bash.md` pack recording the multi-input analysis trap and the suppression-scan gap) and the suite as a fast-tier test gate (it takes seconds, so the edit loop carries behavior feedback). Floor measured at **zero per finding-code** over 3 files in scope, committed as `.gates/baseline.json`, pinned via `adopt`. `AGENTS.md` carries the agent-facing contract. Suite section 13 codifies the additive-only JSON contract as machine-checked key-set assertions — and immediately earned its keep by catching a real asymmetry: list's profile objects carry `kv_quality`, status's do not (recorded in the test comment, not "fixed" — additive-only makes it free to add later if the GUI wants symmetry). Suite 102 → **106/106**. JSON `watch` deferred to Phase D with reason recorded (design against the GUI's real consumption needs; the additive-only rule makes it safe later). The profile is pinned via `adopt`, and the first full-tier receipt is collected and `verify`-confirmed on the committed tree — both gates are fast-tier here, so the fast and full chains are the same two commands. Falsification demo, run on a scratch copy and never the real tree: renaming the `engine_warning_classes` contract key turned the suite red with 8 failures — §13's additive-only key-set assertion plus the §12 classification reads that consume the key — proving the contract guard bites; the real repo was left untouched.
12. Phase D complete: the GUI is built. D2's vetting protocol ran to completion before any compile. Fetch: crates.io egress — which D2 recorded as blocked with escalation rejected — now works un-escalated (the environment changed), and sources landed in a shared cargo-home. Audit (on disk, before building): no network-I/O crate compiles for Linux; of 34 build-script crates nearly all only probe `rustc --version`, the sole C-compiling script is `wayland-backend` building a small bundled `log_shim.c`, and two run `pkg-config` to locate system libraries; FFI is the standard GPU/windowing stack (eframe 0.37's default renderer is wgpu/Vulkan, glow/OpenGL a non-default feature). Owner approved the fetch and chose the 0.32→0.37 refresh; the scaffold ported cleanly (eframe split `App::update` into `logic`/`ui`, egui replaced `TopBottomPanel` with `Panel::top/bottom`, panels now `.show()` off the root `Ui`, a no-op `Response::on_click` dropped). Owner chose not to vendor: sources live in `My_AI_Tools/cargo-home` (shared across projects), and `gui/cargo.sh` resolves `CARGO_HOME` via `CORRIDOR_CARGO_HOME` so relocating that folder does not break the build. Debug and release both compile and link against the system graphics stack (release: 21 MB stripped x86-64 ELF); the gate chain passed on the committed tree (`e894ffb`). Still open: a real-desktop smoke test, confirming the GUI consumes the `list`/`status` JSON, wiring the GUI gates (fmt/clippy/`cargo test` + the facade lint) into `gates.toml`, and packaging.

## Decided — GUI route: Path A, egui/eframe in Rust (2026-12-30 daytime)

**Decision:** egui/eframe in Rust, themed to feel Plasma-like. Kirigami/Qt set aside (no pure-Rust path; user confirmed "native-looking is enough"). yad is the zero-dependency fallback; CLI-only a valid endpoint. The vetting protocol (fetch → audit → user review → vendor → build) still gates any compile.

Options considered (kept for reference):

| Option | New dependencies | Notes |
|---|---|---|
| **yad GUI** (assistant recommendation) | **zero** | `yad`, `kdialog`, `zenity` (4.2.2-5.fc45) all installed; a bash+yad script in the toolkit's `.sh` spirit; CLI stays the brain; dialog-style UI covers every planned panel |
| eframe under vetting protocol | ~70 runtime crates (of 396 pinned) | scaffold ready; protocol = fetch sources → audit build-script/network/FFI shortlist → user review → `cargo vendor` → build (D2) |
| Both | yad now, eframe later | upgrade path exists either way |
| CLI-only | none | improve wording + quick-start instead |

User context that shapes the choice: non-programmer, quality-conscious, security-sensitive about dependency surfaces (pushed back on unvetted downloads 2026-12-30 ~03:10 AST and rejected the network escalation).

## Resume procedure (exact)

1. Read this file, then the [README.md](README.md) documentation index.
2. Re-verify live state: `bash strata-dsh-corridor.sh status 256k-corridor --json` — expect `ALIGNED`. Numbers may legitimately differ if the user changed Strata/Cherry Studio since; `status` names the drifting knob.
3. `bash test-corridor.sh` → expect 106/106 before committing anything. When editing, follow [AGENTS.md](AGENTS.md): `gate.py start` before the first edit, `gate.py run` after each batch, `gate.py accept-tests --reason` for any change to the suite (bash has no imports — every changed line is a decision), full tier + `verify` before handoff.
4. Route is decided (Path A — egui/Rust; DECISIONS.md D2). Phase B.0 ✅ (docs/FALSIFIABILITY.md), Phase B ✅ (three-layer config + `#2090` classification; commit `2fd3e57`), Phase C ✅ (gates adopted; contract codified; commit `cf019a8` — verify with `git log`). Phase D ✅ (GUI refreshed to eframe 0.37, vetted under D2, built against a shared cargo-home; commit `e894ffb` — verify with `git log`). Next per [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) §9: **Phase E** — the session-archive ritual; before it, a real-desktop smoke test of `gui/target/release/corridor` and wiring the GUI gates into `gates.toml`. The subagent policy-inheritance check stays open (RUNBOOK "Concurrent sessions and subagents") — it settles itself on the next long-running subagent.
5. **Phase D (egui GUI) — done, commit `e894ffb`.** D2's vetting protocol ran before any compile: fetched from upstream crates.io, audited build-script/network/FFI (clean — no network-I/O; bounded build scripts; GPU/windowing FFI; see [gui/README.md](gui/README.md) and DECISIONS.md D2's update), owner approved, refreshed 0.32→0.37, built against a shared cargo-home (`gui/cargo.sh` resolver; sources not vendored). Remaining GUI work: smoke-test on a real desktop (`gui/target/release/corridor`), confirm it consumes the `list`/`status` JSON correctly, wire the GUI gates into `gates.toml`, then package (AppImage via `appimagetool`, CiteWell convention `dist/<Name>-x86_64.AppImage` + `.sha256`).

## Key numbers (measured 2026-12-30, this machine, conditions labeled)

| Fact | Value | Source / conditions |
|---|---|---|
| Engine wall = DSH window | 262,144 | `status --json` (Strata dropdown 256K; Cherry Studio provider config) |
| Trigger / cap / margin-left / room | 196,608 / 229,376 / 32,768 / 65,536 | gate math at ratio 0.75, headroom 32,768, output cap 32,768 (`list --json`) |
| Compaction cadence estimate | ~156K tokens of growth | `cycle_estimate`, retainTail 0.16 |
| Pre-fix danger zone | default ratio 0.9 → trigger 229,376 = wall − 32,768 exactly, zero margin | observed at 224,807 tokens (85.7% fill) before `apply` |
| Decode speed, 131K vs 256K window | 80–93 tok/s in both | engine log prompts 2026-12-30 (full evidence: [docs/QUALITY.md](docs/QUALITY.md)) |
| VRAM free at request start | 482 MiB @131K (reserve 512) · 873 MiB @256K (reserve 896) | engine log WARNING lines — both below reserve |
| eframe 0.37.0 dependency tree | 435 packages (271 compile for Linux x86_64) | `gui/Cargo.lock`, fetched + audited under D2 2026-12-30: no network-I/O crate compiles; 34 build-script crates bounded; FFI is the GPU/windowing stack (was 396 packages at 0.32.3 before the refresh) |
| Test assertions | 106 | `test-corridor.sh`, fake tree; B.0-strengthened (11/11 mutants killed) + Phase B config/`#2090` + Phase C contract key-set tests, 2026-12-30 |
| Lint floor | 0 findings per code; 3 files in scope | `.gates/baseline.json` (adopted 2026-12-30, pinned) |
| Ports | 47831 serving API (`n_ctx` ground truth) · 18500 Strata UI · 39105 Cherry Studio API · 47832 no public routes | probed 2026-12-30 |
| Host toolchain inventory | `rustup`, `gcc`/`binutils`, `zsync`, `pillow`, `zstd`, X11 runtime libs present — toolchain is not a blocker for either GUI route | `My_AI_Tools/Brew_and_Casks_list.md` (regenerate with `list_Brew_and_Cask.sh`, 2026-12-30) |

*For the full documentation index, see [README.md](README.md).*
