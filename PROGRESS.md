# PROGRESS — strata-dsh-corridor

**Version:** v1 (2026-12-30) · **Tests:** 61/61 (`test-corridor.sh`, fake tree) · **Entry point:** [README.md](README.md)

## Current state (verified 2026-12-30 ~03:00 AST, this machine)

| Item | State |
|---|---|
| Toolkit: `list` / `status` / `apply` / `revert` / `snapshot` / `watch` + `--json` | complete, committed, 61/61 tested |
| Live corridor | ALIGNED — wall 262,144 = believed 262,144; ratio 0.75; output cap 32,768; KV automatic (resolves INT8); instance `1b3a2642-0c0f…` |
| Pressure compaction | **validated live end-to-end**: fired under the 0.75 policy (session events seq 742/743/745); engine prompt dropped 224,807 → 56,297 tokens (engine log, 2026-12-30 ~03:00) |
| GUI | dormant scaffold in `gui/` (never compiled); route decision **open** — see below |
| Baselines | shipped known-good (`shipped/known-good.env`) + captured `pristine` (git-tagged, commit aabd17a) |

## Tonight (2026-12-29/30 session) — what happened

1. Built the corridor toolkit from the 2026-12-29/30 failure diagnosis (commit `8fac93d`; the invariant and its log evidence in [docs/INVARIANT.md](docs/INVARIANT.md)).
2. Applied `256k-corridor` live (ratio 0.75 → trigger 196,608). Compaction fired as designed and the session survived — the first end-to-end proof of the corridor on this route. (Before the fix, the default ratio 0.9 left zero margin at ~85% fill.)
3. Phase 0: CLI `--json` contract (`corridor-list/v1`, `corridor-status/v1`) + 24 new test assertions → 61/61 (commit `84c6400`).
4. GUI planned and approved by user: eframe toolkit, full panel set, named "Corridor". Scaffold written: `gui/src/main.rs` (~700 lines; parses the JSON contract, worker-thread CLI subprocesses, 4 tabs + details pane). `gui/Cargo.lock` pins the 396-package tree.
5. User raised a supply-chain objection to the 396-crate dependency surface **before any vetting was shown** — objection upheld as a process gap. Route decision deferred to the next session; options and the vetting protocol recorded in [docs/DECISIONS.md](docs/DECISIONS.md) (D2).

## Open decision — GUI route (ask the user first thing)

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
3. `bash test-corridor.sh` → expect 61/61 before committing anything.
4. Ask the user which GUI route (table above). The decision was deferred 2026-12-30 ~03:15 AST (user going to bed).
5. **yad route:** build `gui/corridor-gui.sh` (bash+yad, same architecture as the eframe plan: run CLI, parse output, render panels), register it in README, add test assertions where feasible, commit. No downloads.
6. **eframe route:** follow D2's vetting protocol steps 1–4 *before any compile*; the scaffold in `gui/` and its pinned `Cargo.lock` are ready. Packaging after either route: AppImage via `appimagetool` (installed at `/usr/local/bin`), CiteWell artifact convention (`dist/<Name>-x86_64.AppImage` + `.sha256`).

## Key numbers (measured 2026-12-30, this machine, conditions labeled)

| Fact | Value | Source / conditions |
|---|---|---|
| Engine wall = DSH window | 262,144 | `status --json` (Strata dropdown 256K; Cherry Studio provider config) |
| Trigger / cap / margin-left / room | 196,608 / 229,376 / 32,768 / 65,536 | gate math at ratio 0.75, headroom 32,768, output cap 32,768 (`list --json`) |
| Compaction cadence estimate | ~156K tokens of growth | `cycle_estimate`, retainTail 0.16 |
| Pre-fix danger zone | default ratio 0.9 → trigger 229,376 = wall − 32,768 exactly, zero margin | observed at 224,807 tokens (85.7% fill) before `apply` |
| Decode speed, 131K vs 256K window | 80–93 tok/s in both | engine log prompts 2026-12-30 (full evidence: [docs/QUALITY.md](docs/QUALITY.md)) |
| VRAM free at request start | 482 MiB @131K (reserve 512) · 873 MiB @256K (reserve 896) | engine log WARNING lines — both below reserve |
| eframe 0.32.3 dependency tree | 396 packages | `gui/Cargo.lock` ≡ `disk-migration/automation/gui/Cargo.lock` (package-name sets identical modulo feature diffs) |
| Test assertions | 61 | `test-corridor.sh`, fake tree, 2026-12-30 |
| Ports | 47831 serving API (`n_ctx` ground truth) · 18500 Strata UI · 39105 Cherry Studio API · 47832 no public routes | probed 2026-12-30 |
| Host toolchain inventory | `rustup`, `gcc`/`binutils`, `zsync`, `pillow`, `zstd`, X11 runtime libs present — toolchain is not a blocker for either GUI route | `My_AI_Tools/Brew_and_Casks_list.md` (regenerate with `list_Brew_and_Cask.sh`, 2026-12-30) |

*For the full documentation index, see [README.md](README.md).*