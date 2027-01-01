# Architecture — strata-dsh-corridor

Domain-expert doc: the design this project is built on, the rules that keep it from rotting, and the decisions still open. Read this before changing the shape of anything. Current state lives in [../PROGRESS.md](../PROGRESS.md); decision history in [DECISIONS.md](DECISIONS.md).

## 1. What this project is

A toolkit that keeps Strata's engine context wall and DSH's compaction policy inside one agreed corridor, plus a GUI that makes it usable by someone who is not a programmer. The CLI is the brain; the GUI is a face.

## 2. Design constraints (user-stated, binding)

These are not preferences to renegotiate per-task; they are the boundaries the design must live inside:

| # | Constraint | Consequence |
|---|---|---|
| C1 | **Rust for the GUI; no C, C++, or JavaScript** | Kirigami/Qt is out (needs C++ or Python glue). The GUI is `eframe`/`egui` — pure Rust source. The bash CLI stays bash (it is the tested logic layer, see D1); "Rust as much as possible" applies to the app/GUI layer, not a rewrite of the proven CLI. |
| C2 | **Single source of truth for everything that changes** | Facts live in data files owned by one place; code reads them. No fact is embedded in two layers. |
| C3 | **Modular: logic separate from UI; three change-frequencies, three addresses** | Configuration layer / domain-logic layer / presentation layer, joined only by a stable interface. |
| C4 | **Supply-chain caution** | Nothing is downloaded or compiled without a vetting story and explicit approval. The eframe tree (435 crates at 0.37) is gated behind the vetting protocol (D2), which ran to completion 2026-12-30. |
| C5 | **Quality gates and falsifiable tests** | A green suite that cannot fail is decoration. Linting, mutation/sabotage auditing, and gate receipts are part of "done" (see §7, §8). |
| C6 | **Native on Plasma/Wayland; KDE HIG aspiration** | eframe/winit runs true Wayland. Native *Kirigami* HIG is unattainable under C1; instead the egui UI is themed to feel Plasma-like. If Plasma-native becomes non-negotiable, C1 must be relaxed (see D2). |

## 3. Layer model

In the vocabulary of deep-module design (see the `codebase-design` skill): a **module** has an **interface** (everything a caller must know) and an **implementation** (what's inside). A module is **deep** when much behaviour sits behind a small interface — giving callers **leverage** and maintainers **locality**. A **seam** is where a module's interface lives: the place you can swap behaviour without editing in that place. An **adapter** sits at a seam.

This project has three layers and one seam:

```
┌─────────────────────────────────────────────────────────────┐
│  PRESENTATION (adapters)                                     │
│  terminal CLI · yad dialog · eframe GUI                      │
│  renders facts, triggers commands, computes nothing          │
└───────────────────────────┬─────────────────────────────────┘
                            │  the seam:  --json contract
                            │  corridor-list/v1 · corridor-status/v1
┌───────────────────────────┴─────────────────────────────────┐
│  DOMAIN LOGIC (the deep module — the heart)                  │
│  strata-dsh-corridor.sh + lib/corridor-common.sh             │
│  gate arithmetic · refusals · KV rules · verdicts · drift    │
│  106 assertions through this same interface                  │
└───────────────────────────┬─────────────────────────────────┘
                            │  reads facts from
┌───────────────────────────┴─────────────────────────────────┐
│  CONFIGURATION / FACTS (data, not code)                      │
│  profiles/*.env (policy) · facts/ (model + environment)      │
│  + ~/.config/strata-dsh-corridor/user-overrides.env          │
│  + live reality, probed fresh every run (Strata :47831,      │
│    session logs, instance files)                             │
└─────────────────────────────────────────────────────────────┘
```

**The CLI is a deep module.** Small interface (a handful of commands + `--json`), large tested implementation behind it. Deletion test: delete the CLI and the gate arithmetic reappears scattered across every GUI — so it earns its keep. **The GUI must stay shallow**: it parses JSON into a data model and renders it; it holds copies of facts for display, never copies of rules.

**The configuration chain has three layers, highest precedence first** (Phase B, 2026-12-30): `CORRIDOR_*` env vars (the test hook; never persisted), then the user-overrides file `~/.config/strata-dsh-corridor/user-overrides.env` (this machine's reality — paths, ports, log locations; written by the GUI or by hand; deliberately outside the repo), then the repo-shipped `facts/*.env` (generic defaults that work on a fresh install). The app is agnostic towards incidental facts: move the HDD, rename a folder, build a new machine — only the overrides file changes, never the repo. There are no hardcoded in-code fallbacks; a fact lives in exactly one layer, and a missing facts layer is a clear refusal, never a guess. The line between knowledge and rules holds: the dropdown *values* are facts, the validation *rule* stays in code; the gate arithmetic and the fp16-at-≥256K rule never move. Extraction was proven behavior-neutral by golden-output diff: `list --json` byte-identical; `status --json` changed only by the deliberate additive `engine_warning_classes` field.

**The seam is the JSON contract.** Today it has one adapter family (terminal + tests). The GUI is the second adapter that makes the seam real. This is why the facade rule ("GUI never re-implements corridor math") is load-bearing, not aesthetic.

## 4. Three kinds of truth (and where each lives)

"Single source of truth" splits into three, each with one owner. Confusing them is how facts get embedded in two places and drift.

| Truth | What it is | Owner | Where it lives | Status |
|---|---|---|---|---|
| **Policy** | What the user wants (window, ratio, KV mode, risk) | The user | `profiles/*.env` | ✅ data files |
| **Reality** | What the system is doing *right now* (engine wall, DSH-believed window, warnings) | Strata / DSH | Probed live each run; never trusted from a stale copy | ✅ |
| **Knowledge** | What is true about the model/environment (context ceilings, KV quality tiers, attention behaviour, log signatures, ports, paths) | Whoever learns it | **Today: scattered** across profile prose, `docs/QUALITY.md`, code constants, log-grep patterns | ⚠️ the gap |

**The gap is Knowledge.** The fix (Phase B): move model/environment knowledge into flat data files (`facts/models.env`, `facts/environment.env`) that the logic *reads*. The nuance: **move the knowledge, keep the rules.** The rule "refuse FP16 KV at ≥256K without acknowledgement" is logic — tested, stays in code. The fact "FP16 doubles KV cache memory; INT8 is the near-lossless baseline" is knowledge — moves to the facts file. When a model changes or a new one appears, you edit the facts file (and maybe add a profile); the rule-engine and the UI do not move.

User decision (2026-12-30): extract environment facts too (ports, paths, log patterns), not just model knowledge.

**The capability check follows the same split (2027-01-01, wave 1).** The model-modality comparison has three legs, and `status` labels each: *what the engine reports* (the live models-endpoint probe: Reality, never a stale copy), *what the route declares on disk* (the `input:` list in the patch file: intent, edited by hand outside Corridor's managed block), and *what is in effect* (never claimed: DSH does not log the modality list it applied, so a route edit takes effect only at harness start). The match verdict is scoped to disk-versus-engine and never implies the running harness holds the same list. A missing declaration is not unknown: the provider plugin's default (text-only, recorded in `facts/dsh-defaults.env`, version-coupled) makes it a knowable narrower case. Mismatches are warnings, never drift, because a modality gap is a configuration condition rather than a corridor-arithmetic violation; the verdict and the exit code stay untouched. Full detail: `docs/plan-capability-check.md` and the RUNBOOK capability section.

## 5. The seam: JSON contract rules

- Schemas are versioned: `corridor-list/v1`, `corridor-status/v1`.
- **Additive-only**: new fields may be added; removing or renaming a field is a breaking change → bump the schema version, update every adapter, re-run the contract assertions.
- `status --json` exits 1 on DRIFT (machine-readable failure, same verdict as the human branch — the verdict logic is shared, not duplicated).
- The contract is asserted by the test suite; adapters are tested through the same interface (the interface *is* the test surface).

## 6. Skin candidates (presentation adapters)

The skin decision is deferred to Phase D and is the **only** place the choice matters — Phases A–C are identical under every skin.

| Skin | Rust? | Plasma/Wayland | KDE HIG | New downloads | Status |
|---|---|---|---|---|---|
| **eframe/egui** | ✅ pure Rust | ✅ true Wayland (winit) | ⚠️ themed to feel Plasma-like, not native Kirigami | 435 crates → vetted under D2 (2026-12-30) | **DECIDED + BUILT 2026-12-30 (Path A)** — `gui/` at eframe 0.37, vetted, built against a shared cargo-home (`gui/cargo.sh`) |
| yad dialog | (bash) | ⚠️ X11 via XWayland | ❌ | none (installed) | Zero-friction fallback |
| Qt Quick + Kirigami | ❌ needs C++/Python | ✅ native | ✅ the HIG toolkit itself | system libs present; glue needs a package | **Set aside** — no pure-Rust path; user confirmed native-looking suffices (D2) |
| CLI-only | (bash) | n/a | n/a | none | Always-valid endpoint |

**Why Kirigami is set aside (not rejected forever):** the Kirigami runtime is fully present on this machine (kf6-kirigami 6.33.0 + addons, Qt6 6.12.1, Plasma 6.8.4/Wayland), so the *libraries* are there — but every way to drive them needs C++ (native) or Python (PyQt6/PySide6 glue), and the Rust→Qt bindings that exist require a C++ compiler for codegen or lack Kirigami support. Under constraint C1 (no C/C++/JS), Kirigami has no path. If Plasma-native HIG ever becomes non-negotiable, C1 must be relaxed; the least-bad Qt path would be `rpm-ostree install python3-pyqt6` (Fedora-vetted, system Qt → native Kirigami import, one reboot). That is a future decision, recorded in D2.

**eframe and "no C/C++":** the eframe/egui tree is Rust source. It compiles no C/C++ of its own; it links the system graphics libraries (libGL, libxcb, libwayland) at runtime exactly as any Linux GUI does — Qt, GTK, and yad included. The vetting audit (D2) verified this empirically on 2026-12-30 rather than assuming it: no network-I/O crate compiles for Linux, and of the 34 build-script crates nearly all only probe `rustc --version` — the sole one that invokes a C compiler is `wayland-backend`, building a small `log_shim.c` bundled inside the crate, while two run `pkg-config` to locate system libraries. Nothing downloads and nothing runs foreign code at build time.

## 7. Quality gates (per language)

"Done" means a passing full-tier receipt, not "it compiles." The `gates.toml` convention from CiteWell is adopted in earnest: `gates.toml` declares the chain (a hand-written profile — this repo is bash, which the JS/Rust/Python auto-detection does not cover, and the suite lives at the repo root rather than in a `test/` directory), and the lint-skill's `gate.py` adds the ratchet, receipts, and policy checks. The commands are plain and portable: the repo stands on its own without the skill. Linters map to the languages actually present:

| Layer | Language | Gate | Tool | Status |
|---|---|---|---|---|
| Logic | bash | lint | `shellcheck` | ✅ installed 2026-12-30 (0.12.0, brew via `ujust bazzite-cli`); 6 real findings fixed (c3c70e6) — all three scripts lint-clean; gated via `gates.toml` with a shellcheck adapter (added to the lint-skill) and a floor of zero per code |
| Logic | bash | tests | `test-corridor.sh` (fake tree) | ✅ 106 assertions (B.0-strengthened; 11/11 mutants killed; config-layer + classification + contract key-set tests); frozen by the gate protocol |
| Logic | bash | contract | JSON schema assertions in suite (§13 key sets) | ✅ additive-only, machine-checked |
| GUI | Rust | format | `cargo fmt --check` | ✅ wired as `gui-fmt` in `gates.toml` (`be7efd8`, 2026-12-31) |
| GUI | Rust | lint | `cargo clippy -- -D warnings` | ✅ wired as `gui-clippy` with the clippy adapter, floor zero per finding code (`be7efd8`) |
| GUI | Rust | tests | `cargo test` | ✅ wired as `gui-test` (full tier); zero GUI tests yet — the harness compiles, so the first test written is gate-bound |
| GUI | Rust | deps | vetting protocol (D2) + `cargo vet`/`cargo audit` | ✅ D2 protocol executed 2026-12-30 (fetch → on-disk audit → owner approval); sources in a shared cargo-home, not vendored |
| GUI | Rust | facade rule | "no facts in UI" lint: grep GUI source for known constants (262144, 0.75, 47831, 196608…) → fail if any appear | ✅ wired as `gui-facade` (`be7efd8`); the script is `gui/facade-lint.sh`, shellchecked by the lint gate |
| Any | — | falsifiability | mutation/sabotage audit (§8) | ✅ B.0 done 2026-12-30 — [FALSIFIABILITY.md](FALSIFIABILITY.md) |

`oxlint` (installed, v1.100.0) is a JavaScript/TypeScript linter. This project has no JS/TS, so it does not apply here — confirmed fine by the user (C1). It remains the right tool for JS projects such as CiteWell (which is XULRunner/JS-based and does contain JS + eslint configs).

**Ratchet discipline** (adopted 2026-12-30, user-introduced; precedent: CiteWell's `gates.toml` — "the floor starts there and only goes down", with a protected `baseline.json` and `tools/policy-exceptions.txt`): every gate carries a recorded floor for its defect count, and the floor may stay steady or go down, never up — new findings turn the gate red, fixes lower the floor. Defects accepted for now live in a protected exceptions register, each entry with a reason, a date, and a review trigger; a register without review ossifies. Two refinements on the raw concept: floors are per-finding-code, not just aggregate (an aggregate "stayed steady" can hide a swap — fix two, add two of a different kind), and runtime state is never ratcheted, because drift reasons and corridor alignment are freshly probed each run, not debt.

Applied here: the shellcheck floor aims for zero — the six real findings were all fixable now, and false positives become in-code suppressions with reasons (`# shellcheck disable=SCxxxx # why`) rather than baseline entries. A baseline file only pays for itself when legacy debt is too big to fix immediately (CiteWell started at 909 findings); ours was six, and the adopted floor is zero per code over 3 files in scope (`.gates/baseline.json`). The falsifiability audit (§8) adds a second ratchet: assertion count may only grow, and removing or weakening a test requires a recorded verdict reason — that guards the classic cheat of deleting a test to go green. Phase C encoded the whole discipline: `gates.toml` + the floor, adopted and pinned; the exceptions register for this repo is the in-code reason-tagged suppressions (three, committed) plus the `accept-tests` trail — the runner refuses any changed line of the frozen suite without a recorded reason, so every test edit, even a strengthening one, leaves written evidence. Two honest gaps recorded in AGENTS.md: the runner's suppression scan does not cover bash (`# shellcheck disable` is invisible to it — the protection is manual), and there is no type checker to run (declared `[absent]`).

**Contract discipline** (Phase C): the `--json` output is a contract with scripts and humans as consumers today and the GUI tomorrow, so it is **additive-only**: documented keys may never be removed or renamed, and new keys may be added freely. The rule is enforced in three places, not one: the suite's key-set assertions (section 13 — a removal or rename turns the suite red, additions are free), the frozen test file (the runner refuses any changed line of `test-corridor.sh` without a recorded `accept-tests` reason, so the assertions cannot be quietly weakened), and the golden outputs (`.golden-corridor/NOTES.md`, outside the repo — the historical snapshot each schema evolution diffs against). A breaking change requires a schema version bump (`corridor-status/v2`) and the owner's decision. The optional JSON `watch` form is deliberately deferred to Phase D: designing the event shape before the GUI's consumption needs are concrete invites a schema we immediately revise, and additive-only makes adding it later safe and cheap.

**Receipt discipline:** every handoff runs `gate.py run --tier full` followed by `gate.py verify`; the receipt binds the outcome to the tree's content hash, so "it passed earlier" is not "it passes now." Receipts are local evidence (`.gates/receipts/`, gitignored); the floor is the committed memory.

## 8. Test falsifiability

A green suite proves nothing by itself; a test that cannot fail is decoration that stops you looking. The `test-falsifiability` skill's method applies, with the caveat that its Python mutation tooling does not fit bash or Rust — the *method* transfers, the operators do not, and no bash/Rust mutation tool is installed (and none will be installed just for this).

Three phases, adapted:

1. **Structural read** (seconds): scan the suite for tests that cannot fail by construction — absence-only checks (`ngrep`: "omits the --kv flag" passes if nothing is written at all), assertions on fixture values, swallowed failures, tautologies. Output: a suspect list.
2. **Mutation** (minutes): inject one plausible defect at a time into a scratch copy (never the live checkout; scratch root on disk-backed `/var/tmp`, not tmpfs `/tmp`), run the suite, record kills. For bash: hand-built `sed` mutants (flip `<=`→`<`, perturb a ratio constant, remove the mtime re-arm, break drift detection). A survivor is a worklist entry, not a verdict (some are equivalent mutants no test can catch).
3. **Direct sabotage** (seconds per case, decisive): for each survivor/suspect, break the exact property the test claims to guard, then check the test fails. Fails → falsifiable (artefact). Passes → **verdict: this test does not guard what it advertises** → fix or delete it.

Verdicts are recorded **in this project's docs**, never in the skill.

**Existing evidence the suite bites:** the stale-mtime KV race was caught by the suite (an intermittent defect manual testing missed), then made deterministic. One catch is not a falsifiability verdict — the audit settles it. **Phase B.0 ran 2026-12-30:** 19 mutants (8 killed, 11 survived) and 5 sabotage follow-ups; no lying tests were found, but 11 properties were unguarded or under-guarded. The worklist's 12 strengthenings brought the suite to 88 assertions, and all 11 survivors were re-run against it and killed — M4a is documented as hand-verified instead, being untestable in a single-threaded tree. Full record: [FALSIFIABILITY.md](FALSIFIABILITY.md).

**When to run:** the suite gates commits and will guard the GUI's contract (Phase D), so it must stay falsifiable: re-run the audit after any change that touches a safety property, or whenever a strengthening is suspected of going soft. Last full run: 2026-12-30 (Phase B.0 — results above).

## 9. Phase plan

| Phase | Work | Done when | Skin-dependent |
|---|---|---|---|
| **A** | This architecture doc + change playbook (§10) | Committed, indexed in README | No |
| **B.0** | Falsifiability audit of the bash suite (§8) — ✅ done 2026-12-30 | Verdicts recorded ([FALSIFIABILITY.md](FALSIFIABILITY.md)); 11/11 survivors killed by the 88-assertion suite; nothing deleted | No |
| **B** | Extract model + environment knowledge into `facts/*.env`; CLI reads them; JSON output byte-identical (golden-output diff) — ✅ done 2026-12-30 (commit `448c53b`): three-layer config live, `list --json` byte-identical, `#2090` classification added as `engine_warning_classes`, suite 102/102 | Suite green + identical JSON + docs updated | No |
| **C** | Contract discipline: additive-only rule codified; `gates.toml` + receipt discipline — ✅ done 2026-12-30: gates.toml + floor adopted (lint-skill runner; shellcheck adapter added to the skill + bash pack), suite §13 key-set assertions (106/106), AGENTS.md, first receipts verified; JSON `watch` deferred to Phase D with reason (design against the GUI's real needs; additive-only makes it safe later) | Rules in doc + tests | No |
| **D** | GUI adapter (skin decision here): eframe under vetting protocol — ✅ done 2026-12-30 (commit `7ab7a79`): 0.32→0.37 port, D2 vetting executed (fetch → audit → owner approval), built against a shared cargo-home via `gui/cargo.sh`; "no facts in UI" lint + clippy/fmt gates wired 2026-12-31 (`be7efd8`) | Receipt green; desktop rounds + GUI gates done (`be7efd8`, 2026-12-31) | **Yes** |
| **E** | Archive v2 (session-archive ritual) + packaging — ✅ done 2026-12-31: gates adopted (`be7efd8`), docs reconciled, AppImage triple built and verified per [packaging.md](packaging.md); tag `v2` lands on the closing commit | Tagged snapshot | No |

Phases A–C are useful under any skin, including CLI-only. Phase D can be deferred or skipped forever without leaving debt. Nothing downloads or compiles before the D2 vetting approval.

## 10. Change playbook

**A new model arrives, or a limit changes:**
1. Edit `facts/models.env` (the one home for model knowledge).
2. If the new model needs a different corridor, add `profiles/<name>.env`.
3. Run the suite (`test-corridor.sh`) + gates.
4. Done — the rule-engine and the UI do not move.

**A fact changes (port, path, log signature):** edit `facts/environment.env`, run gates. Same playbook; the UI never holds a copy.

**The GUI skin changes:** write a new adapter at the seam that parses the JSON contract. The logic and facts do not move. (Two adapters = a real seam.)

## 11. Open decisions

- **Skin: DECIDED 2026-12-30 — Path A, egui/eframe in Rust** (themed Plasma-like; Kirigami set aside — no pure-Rust path; yad is the zero-dep fallback). Full record: [DECISIONS.md](DECISIONS.md) D2.
- **Vetting protocol: EXECUTED 2026-12-30 (Phase D, commit `7ab7a79`).** Fetched from upstream crates.io, audited build scripts/network/FFI (clean — no network-I/O; bounded build scripts; GPU/windowing FFI), owner approved, refreshed eframe 0.32 → 0.37, built. Deviation from the original plan, owner-directed: sources are not vendored but live in a shared cargo-home, with `gui/cargo.sh` resolving `CORRIDOR_CARGO_HOME` so relocation does not break the build. Full record: [DECISIONS.md](DECISIONS.md) D2's update.
- **shellcheck:** RESOLVED 2026-12-30 — installed (0.12.0, brew via `ujust bazzite-cli`); first gate run triaged in PROGRESS.md; six real findings fixed, all scripts lint-clean.
