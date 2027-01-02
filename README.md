# Corridor

The context-window agreement between a local model server and an agent runtime: read from the live system, checked arithmetically, and written into agreement or refused.

## What this is

Three pieces of software sit between a person and a local language model, and each holds a piece of the same number: **Strata** serves the model and knows its true context window; **DeepSeek Harness** (DSH) is the agent runtime whose compaction policy decides when a long conversation gets summarized; **Cherry Studio** launches the runtime and injects the window and output-cap figures. The "corridor" is the agreement between them: a window wide enough to be useful, with the compaction trigger set so the engine never meets a prompt it cannot serve. This repository is a small toolkit that reads all three, checks their arithmetic against the engine's live value, and writes them into agreement, or refuses, without hunting fragmented settings across two apps.

## Why this exists

The founding incident is told in full in [docs/INVARIANT.md](docs/INVARIANT.md): over two days in late December 2026, agent conversations kept dying at a "context window wall". The runtime believed the window was 262,144 tokens while the engine actually served 131,072, so its compaction trigger could never fire before the engine choked on an oversized prompt, retries piled up, the engine's supervisor locked the model out, and even a manual `/compact` failed because summaries route to the same dead engine. The toolkit is the answer to that failure, and the invariant below is its shape.

The corridor invariant this tool enforces:

```
trigger = floor(min(W × ratio, W − headroom))
trigger + output_cap + margin_floor  ≤  W        W = engine's live n_ctx
DSH contextWindow == Strata n_ctx == W
W − trigger ≥ minSummaryTokens
```

A profile that fails the gate is **refused, not written**. Relative quality of each option (compaction churn, attention dilution, KV precision) is in [docs/QUALITY.md](docs/QUALITY.md) and printed by `list`.

## What you need to run this

This is not a general-purpose utility: it reads and writes the configuration files of one specific stack (Strata serving a GGUF model, DeepSeek Harness as the agent runtime, Cherry Studio launching it) on the machine where that stack lives. If you do not have the stack, the documentation still stands on its own as a case study in context-window arithmetic ([INVARIANT.md](docs/INVARIANT.md) for the failure, [QUALITY.md](docs/QUALITY.md) for the trade-offs); the commands below assume you do.

Run from a **normal terminal** (not inside a DSH session), so it may write to `~/.dsh` and `~/.strata`; the commands below assume the repo root:

```bash
bash strata-dsh-corridor.sh status 256k-corridor
```

## Commands

| command | what it does |
|---|---|
| `list [--json]` | profiles + gate math + quality notes + compaction-cadence estimate |
| `status [profile] [--json] [--show-binding]` | live verdict: engine wall (`:47831`), DSH believed window (session log), output cap, compaction ratio in the patch, KV mode + KV quality, engine warnings, and the model-capability check (what the engine reports vs what the DSH route declares on disk); `--show-binding` prints which route bound to the engine and why |
| `resolve <window> <ratio> <cap> [--kv mode] [--json]` | pure arithmetic for a hypothetical composition: trigger, room, margins, input ceiling, cycle estimate, gate legs, risk class, matching preset, and the slider ranges the GUI draws from; exits 1 when the gate fails; writes nothing |
| `apply <profile> [flags]` | write compaction policy + Strata instance context/KV, verify both sides |
| `revert [--to tag]` | restore a baseline (default `pristine`, else shipped known-good) |
| `snapshot [tag]` | capture current patch + instance files under `baseline/<tag>/`; the git step warns by design when `baseline/` is ignored (DECISIONS D8) |
| `watch [seconds]` | tail session + engine logs for `request/context`, compaction, `#2090` |

Flags for `apply`/`revert`: `--dry-run` (plan only), `--verify-only` (never write Strata files), `--skip-poll` (don't wait for the reload), `--i-know-risks` (unlock experimental profiles and FP16 KV at ≥256K).

`--json` emits the machine-readable contract the GUI consumes: `corridor-list/v1`, `corridor-status/v1`, and `corridor-resolve/v1` (schemas asserted by the test suite; `status --json` exits 1 on DRIFT). Wave 1 added additive capability keys to the status schema (`capability_state`, `capability_class`, `capability_served`, `capability_declared`, `capability_warnings`, `capability_in_effect`); the contract stays additive-only, and the capability state never changes the verdict or the exit code.

## Profiles

`profiles/*.env` (and `shipped/known-good.env`), sourced as shell vars:

| field | meaning |
|---|---|
| `STRATA_CONTEXT` / `DSH_CONTEXT_WINDOW` | must be equal and one of Strata's dropdown values (8K…1M) |
| `COMPACTION_RATIO` | `dsh-compaction-basic` `thresholdRatio` for the route |
| `COMPACTION_HEADROOM` | trigger headroom `B` (default 32768) |
| `MAX_OUTPUT_TOKENS` | conversation output cap (set in Cherry Studio; verified here) |
| `MARGIN_FLOOR` | slack you demand under the wall after trigger + output |
| `MIN_SUMMARY_TOKENS` | DSH's summary-output minimum (load-time rule) |
| `RETAIN_TAIL` / `RETAIN_RATIO` | keep newest dialogue verbatim after a checkpoint |
| `KV_MODE` | Strata "Context memory": `automatic`/`int8` are verified writable; `fp16`/`fp8`/`k8-v4`/`q4` are UI-set, verified-only |
| `RISK` | `safe` or `experimental` (needs `--i-know-risks`) |
| `QUALITY_NOTE` | relative quality sentence, printed by `list`/`apply`/`status` |

Shipped profiles: `128k-stable`, `256k-corridor`, `512k-experimental`.

## What is automated vs manual

- **Automated:** the compaction policy block in `~/.dsh/profiles/web/cordis.patch.yml` (hot-reloaded, `patchReload: live`), and `--max-context` / `--kv` in the Strata instance JSON (with an mtime guard so a concurrent UI edit is never clobbered).
- **Manual, verified:** Strata's dropdown needs one Unload → Load click (no control API exists on `:47832`); the tool polls `:47831/v1/models` until `n_ctx` matches. Cherry Studio injects the provider's `contextWindow` and max-output token at DSH launch (the gateway exposes no `context_length`), so those two numbers are **verified, never written**: if they disagree, `status` tells you exactly which knob to turn in Cherry Studio and that a DSH restart is needed for them.

## Baselines and revert

- `snapshot [tag]` copies the current patch + all instance JSONs into `baseline/<tag>/` and tries to commit + git-tag them. Since the publication scrub `baseline/` is gitignored (the Strata instance captures carry the gateway `api_key` and absolute personal paths, DECISIONS D8), so the git step takes its existing warning path and the captures live on disk only, which is exactly where `revert` reads them from.
- First `apply` auto-captures `pristine`.
- `revert` restores `pristine` if captured, else the **shipped** known-good values (`shipped/known-good.env` + `shipped/compaction-block.yml`, verified healthy 2026-12-30). Instance files come back from the baseline when one exists; the Strata reload click applies either way.

## Tests

`bash test-corridor.sh` runs the whole CLI against a fake tree (no real `~/.dsh`, `~/.strata`, or repo `baseline/` touched) and asserts: dry-run writes nothing, idempotent managed block, `--verify-only` leaves Strata alone, instance edits, KV token rules, drift/aligned verdicts, revert, experimental and gate refusals, snapshot, watch, the config-layer chain (facts → user overrides → env precedence, missing facts refuse, dropdown values come from facts), the `#2090` fatal-vs-informational classification, and the `--json` schemas + contract key-set assertions (106 assertions, 2026-12-30). The suite passed a falsifiability audit (Phase B.0): 19 mutants injected, 11 under-guarded properties found, all killed by the strengthenings; see [docs/FALSIFIABILITY.md](docs/FALSIFIABILITY.md).

## Safety

Backups of every touched file land in `logs/backups/<timestamp>/` (gitignored). `set -uo pipefail`; refusals happen before any write; `--dry-run` prints the exact planned diff.

## Documentation index

| File | Audience | Tier | Read it when | Purpose |
|------|----------|------|--------------|---------|
| README.md | Operator | always | starting any session | usage, commands, this index |
| PROGRESS.md | Maintainer | always | starting any session | current state, open decisions, exact resume procedure |
| docs/ARCHITECTURE.md | Domain expert | on-demand | changing the design or adding a layer | layer model, three truths, seam rules, skin decision, quality gates |
| docs/INVARIANT.md | Domain expert | on-demand | asking why the gate exists | the founding failure + invariant arithmetic |
| docs/RUNBOOK.md | Operator | on-demand | status says DRIFT, or the engine choked | recovery playbook |
| docs/QUALITY.md | Domain expert | on-demand | choosing a profile | relative quality: window / KV / compaction axes |
| docs/DECISIONS.md | Domain expert | on-demand | asking why this shape, or before repeating a dead end | decision records D1–D9 + dead ends |
| docs/FALSIFIABILITY.md | Domain expert | on-demand | trusting the suite, or adding assertions | Phase B.0 audit: mutant ledger, sabotage verdicts, strengthening worklist |
| docs/packaging.md | Operator | on-demand | shipping a build to a real desktop | AppImage recipe: AppDir layout, `appimagetool`, the `dist/` triple (AppImage + `.sha256` + `.zsync`), verification |
| docs/STYLE.md | Maintainer | on-demand | writing or rewrapping prose in this repo | the prose conventions: flowing text, no hard wrapping, em dashes sparingly and never in the README |
| gui/ | Maintainer | on-demand | resuming GUI work | Corridor GUI: eframe 0.37, built + D2-vetted; `gui/cargo.sh` cargo-home resolver (DECISIONS.md D2) |
| AGENTS.md | Maintainer | always | starting any session in this repo | agent guidance: gates, the frozen-suite and contract rules, the baseline policy |
| docs/plan-capability-check.md | Domain expert | on-demand | asking how the capability check was planned | the wave-1 planning record, adopted and shipped in commit 54049eb |

## Authorship

Corridor is an AI-assisted project, and the assistance was entirely local: every line of code, documentation, gate configuration, and packaging recipe here was produced offline on the owner's machine by a local language model (Qwen4 35B A3B at GSQ-RCO Q4_K_S quantization, spelled `qwen4-35b-a3b-gsq-rco-q4_k_s` the way the facts layer records it) driving the DeepSeek Harness agent loop, with no cloud inference at any point in the project's life. The only network use the project ever made was the deliberately vetted dependency fetch recorded in [docs/DECISIONS.md](docs/DECISIONS.md) (D2). Eric Bright set the requirements, marked every visual defect with screenshots across eight rounds, reviewed each change before it landed, and tested each build on his real desktop; the decisions are his, and so is every pushback in the progress log. The model did the typing; the ownership is human.

## License and reporting

Corridor is distributed under the GNU Affero General Public License v3.0: the license GitHub offered when the repository was created, adopted as-is on 2026-12-31; the full text is in [LICENSE](LICENSE). Bugs, questions, and feature ideas: [open an issue](https://github.com/EricBright/Corridor/issues).
