# Decision records & dead ends

Domain-expert doc: what was chosen, why, what was rejected, and which paths led nowhere. Read when asking "why is it this shape?" — or before repeating a dead end. Current state lives in [../PROGRESS.md](../PROGRESS.md).

## D1 — The GUI is a thin facade over the tested CLI (decided 2026-12-30)

**What:** any GUI (eframe, yad, whatever) runs the CLI as a subprocess and parses its `--json` output. It never re-implements corridor math and never writes config files itself. **Why:** the bash CLI is the audited, 61-assertion-tested source of truth. Two implementations of the gate arithmetic would drift, and the GUI would become an untested second brain touching the user's configs. **Rejected:** GUI-native math/write paths (drift risk); webview/Tauri (a browser engine inside a process that touches configs, for no gain here). **Reversibility:** full — the CLI works standalone; the GUI is purely additive.

## D2 — GUI toolkit: DECIDED 2026-12-30 — Path A, egui/eframe in Rust

**History:** eframe was chosen first — the only toolkit the disk-migration feasibility study verified compiling on this machine with zero dev headers (`disk-migration/reconnaissance/feasibility-gui.md`; guiprobe became a 5.8 MB AppImage that opened a window). The user then objected to the dependency surface *before any vetting had been shown*. That objection is upheld: the vetting story should have preceded the download proposal, not followed it.

**Dependency facts (2026-12-30, from `gui/Cargo.lock` ≡ `disk-migration/automation/gui/Cargo.lock`, both resolving eframe 0.32.3):**

- 396 resolved packages. ~120 are platform-dead on Linux x86_64 (`winapi*`, `windows_*`, `objc2-*`, `ndk*`, `jni*`, `wasm-bindge*`); a further block are compile-time proc-macros (`syn`, `quote`, `serde_derive`…); the runtime stack that actually matters is ~70 crates: `egui`/`epaint`/`emath` (rendering), `winit`+`glutin`+`x11rb`/`wayland-*` (windowing), `glow`+ `khronos*` (GL), `serde`/`serde_json` (JSON parsing). None are designed for network I/O; the app's only I/O is the CLI subprocess we control.
- The genuine compile-time vector is **`build.rs` scripts** (arbitrary code at build time — the xz-style hiding place). Hence the vetting protocol, in order, nothing skipped:
1. `cargo fetch` — downloads sources, **runs nothing**;
2. audit on disk: list every crate with a build script, every crate exposing network APIs, every FFI boundary → ~15–25 crate shortlist for user review, each with its role explained;
3. user approves → `cargo vendor` (sources in-repo, offline reproducible builds) + pinned `Cargo.lock` in git;
4. only then `cargo build`.
- **Environment constraints (measured 2026-12-30):** the session sandbox blocks crates.io egress (DNS resolves `index.crates.io`, TCP connections fail); escalation to full access was **rejected by the user**. `MISE_CARGO_HOME` (the mise cargo home under the owner's home directory) does not exist; `~/.cargo/registry` holds ~94 crates, none eframe-related; migrate-gui's 1.8 GB `target/` is a backup leftover (built 2026-10-20), not a reusable cache. Any eframe build needs user-approved network access or a vendored source tree.

**Zero-dependency alternative present on this machine:** `yad`, `kdialog`, and `zenity` (4.2.2-5.fc45) are all installed. A bash+yad GUI adds **no new supply chain** — it reuses the system's shipped GTK toolkit — and covers every planned panel (status tiles, profile lists, dry-run text panes, apply flow with checkbox, revert confirm, watch progress). Trade-off: dialog-style UI, less polish than eframe. This was the assistant's recommendation at deferral time.

**Decision (2026-12-30 daytime session): Path A — egui/eframe in Rust.**

The user first leaned Qt Quick + Kirigami (Plasma 6.8.4 / Wayland native, KDE HIG). Research that session found the Kirigami runtime *is* on this machine (`kf6-kirigami` 6.33.0 + addons, Qt6 6.12.1) and `python3-pyqt6` 6.12.1-1.fc45 is confirmed available (user ran `dnf info`) — but every mature Kirigami path needs C++ (native) or Python glue (PyQt6/PySide6), and the Rust→Qt bindings that exist need a C++ compiler for codegen or lack Kirigami support. Under the user's binding constraints — **no C/C++/JS, Rust as much as possible, memory-safe + statically typed preferred** — Kirigami has no path. The user then clarified **"native-looking is enough"** (not the full framework), removing Kirigami's main advantage, and cloned egui (`storytold/egui` fork, v0.37), noting its **"unsafe forbidden"** badge and `deny.toml` — the memory-safety and supply-chain governance the user values.

Memory-safety note that shaped the call: both paths are memory-safe at the layer we write (Rust unsafe-forbidden; Python/QML managed). Feared C/C++ lives only under the hood in either case (Qt is C++; egui links system C graphics libs) and is never written or maintained by us — so it eliminated native C++ Kirigami but did not separate A from B.

**Chosen:** egui/eframe in Rust, themed to feel Plasma-like. Keeps: statically typed, memory-safe, no reboot, one language, the existing `gui/` scaffold. Accepts: the 396-crate surface, governed by the vetting protocol above and by egui's own `deny.toml`/unsafe-forbidden posture. **Vet from upstream `emilk/egui`, not the `storytold` fork** (same code, trusted origin). Scaffold is eframe 0.32; the cloned repo is 0.37 — the version refresh is a Phase-D detail settled during vetting. yad stays the zero-dependency fallback; CLI-only a valid endpoint.

**Update — Phase D executed (2026-12-30, commit `7ab7a79`):** the protocol above ran to completion before any compile, with two owner-directed deviations. The environment changed: crates.io egress, recorded above as blocked with escalation rejected, now works un-escalated (`MISE_CARGO_HOME` exists but is empty). The fetch-and-audit found the surface clean and as predicted — no network-I/O crate compiles for Linux; of 34 build-script crates nearly all only probe `rustc --version`, the only C-compiling script is `wayland-backend` building a small bundled `log_shim.c`, and two run `pkg-config` to locate system libraries; FFI is the standard GPU/windowing stack (0.37's default renderer is wgpu/Vulkan; glow/OpenGL stays a non-default feature). The owner approved the fetch and chose the 0.32 → 0.37 refresh (the scaffold ported cleanly). Sources are **not** vendored: they live in a shared cargo-home reused across projects, and `gui/cargo.sh` resolves it via `CORRIDOR_CARGO_HOME` so relocation does not break the build. Debug and release both build and link; the gate chain passed. Still open: a real-desktop smoke test (this session was headless), wiring the GUI gates (fmt/clippy/`cargo test` + the facade lint) into `gates.toml`, and packaging.

## D3 — Strata's side is semi-automated (decided 2026-12-30)

**What:** `apply` edits `--max-context` in `~/.strata/data/native-instances/*.json` (mtime-guarded), then prompts the single irreducible Unload → Load click, and polls `:47831/v1/models` until `n_ctx` matches. **Why:** no control API exists — `:47832` returns 404 on every probed route (2026-12-30). The instance JSON is the source of truth: its mtime precedes the engine start line by ~10 s (observed 01:28:46 vs 01:28:56), proving Strata writes it when the dropdown changes. **Rejected:** verify-only as the default (more manual, user chose flag-gated "both"); editing `state.json` (not the source of truth for engine args).

## D4 — KV modes: only `automatic` and `int8` are script-writable (decided 2026-12-30)

**Evidence:** the engine start line at 00:43:35 carries `--kv int8` (pinned); the start line at 01:28:56 carries **no** `--kv` flag — that was the Automatic dropdown, and Strata resolved INT8 at startup. Those are the only two tokens verified on this machine, so `apply` writes only those; `fp16`/`fp8`/`q4`/`k8-v4` are verified-but-never-written (status reports drift, the UI sets them). **FP16 guard:** `fp16` at W ≥ 262,144 requires `--i-know-risks` — it doubles cache bytes, and both observed runs already sit below their VRAM reserves (482/512 MiB at 131K; 873/896 MiB at 256K, engine log WARNING lines).

## D5 — Dual baselines (decided 2026-12-30; user chose "Both")

Shipped known-good (`shipped/known-good.env` = the 256k-corridor values verified healthy 2026-12-30) **and** re-capturable `pristine` via `snapshot`. `revert` with no argument restores `pristine` if captured, else shipped. Every apply/revert additionally drops timestamped backups under `logs/backups/`.

## D6 — `512k-experimental` ships behind `--i-know-risks` (decided 2026-12-30; user chose)

The gate math passes (trigger 393,216 + 32,768 ≤ 524,288, margin 98,304), but the engine-side exposure is real: Strata already warns "only 928 of 10240 expert slots resident … consider lowering --max-context" at 256K, and 512K doubles KV pressure on top. The DSH route has no compaction escape hatch — summaries route to the same engine that would be choked. The user tolerated 512K in Strata's *own* chat (different compactor, shorter prompts, graceful fallback); that experience does not transfer to the gateway route. Hence: shipped, but gated and documented.

## D7 — Quality gates and falsifiable tests are part of "done" (decided 2026-12-30)

**What:** a change is not done until its gate chain passes and its tests are proven falsifiable.

- **Lint per language:** bash → `shellcheck` (installed 2026-12-30, v0.12.0 via brew/`ujust bazzite-cli`; first gate run triaged — 6 real findings queued in PROGRESS.md); Rust → `cargo fmt --check` + `cargo clippy -- -D warnings` (clippy present via rustup); dependencies → the D2 vetting protocol + `cargo deny`/`cargo vet`. `oxlint` (installed, v1.100.0) is a JS/TS linter and does **not** apply — this project has no JS/TS; the user confirmed that is fine.
- **Falsifiability audit** (the `test-falsifiability` skill's method, adapted: its Python mutation tooling does not fit bash/Rust and no bash/Rust mutation tool is installed — none will be installed just for this). Three phases: structural read for tests that cannot fail by construction → mutation (hand-built `sed` mutants on a scratch copy under `/var/tmp`, never the live checkout) → direct sabotage of each survivor's claimed property, checking the test then fails. Verdicts are recorded in this project's docs, never in the skill. A survivor is a worklist entry, not a verdict (some are equivalent mutants no test can catch).
- **Facade lint:** grep the GUI source for known corridor constants (262144, 0.75, 47831, 196608…) and fail if any appear — the "no facts in UI" rule, enforced.
- **gates.toml + receipt discipline** (the convention CiteWell already uses): one file declares the gate chain; "done" means a passing full-tier receipt.

**When:** the falsifiability audit runs as **Phase B.0**, before facts are extracted and before the GUI trusts the JSON contract — the suite is about to become load-bearing, and a gate that cannot fail is not a gate. Existing evidence the suite bites: it caught the stale-mtime KV race (an intermittent defect manual testing missed). One catch is not a verdict; the audit shows which of the 61 are decoration.

## D8 — Baseline captures stay on the local disk (2026-12-31)

The `snapshot` command copies the patch and the instance JSONs into `baseline/<tag>/` and commits them by design. The publication scrub found why that cannot continue in a repository meant to be public: Strata's instance captures embed the gateway's `api_key` and absolute personal paths, so a committed baseline is a published secret. The captures stay on disk — `revert --to pristine` reads them from there, never from git — and `baseline/` is gitignored; the snapshot command's git step takes its existing warning path when there is nothing to add. Redacting at capture time, committing sanitized copies while writing the real ones to disk, is open work should a public baseline ever be wanted.

## D9 — License, attribution, and the offline claim (2026-12-31)

GitHub offered AGPL-3.0 when the repository was created; the owner adopted it as-is rather than choosing otherwise, and the license text ships unchanged. Git attribution across the whole history is Eric Bright with the GitHub noreply address his published repositories already carry, set by a pre-publication rewrite that also stripped the baseline captures and a stray personal email from every commit. The README's authorship section claims the work was done entirely offline by the local model with the owner as the human in every loop; that claim is the project's, made by its owner, and the only network use in the project's life is the vetted dependency fetch of D2.

## D10 — The layer-2 secrets file stays plaintext, with enforced permission bits (2027-01-01)

The owner asked whether a plaintext API key file is too insecure. It is weaker than an OS keyring; that is the honest trade, not an oversight. The secret guards a loopback engine endpoint on a single-user machine; Strata itself stores the same gateway key in plaintext in its instance captures (D8); and the CLI-secrets norm (~/.netrc, ~/.npmrc, ~/.aws/credentials) is plaintext with permission bits. What carries weight is therefore the bits and the borders: every GUI save writes the file owner-only (0600, and 0700 when the GUI creates the directory), the file lives outside the repository, the key never enters logs, receipts, or git, and the Settings field hides it by default and refuses copies while hidden. The unit tests in `gui/src/overrides.rs` assert the bits, including that a save tightens a world-readable file. An OS-keyring transport (secret-tool for the bash CLI, a keyring reader for the GUI, one storage location both obey) is named follow-up work, not a default smuggled in: it adds a runtime dependency and a headless failure mode, and Strata's own plaintext copy would remain regardless.

## D11 — python3 is a sanctioned, scoped, sunsetting exception in the bash CLI (2027-01-01)

The concern was why Python appears in a project whose recorded constraints are no C/C++/JS, Rust as much as possible, memory-safe and statically typed preferred. The history answers plainly: python3 entered in the first commit and grew with the `--json` contract, documented only in the `lib/corridor-common.sh` header and never recorded as a decision here. The absence of a record is ours, and the exception is now recorded and bounded. Scope: JSON only inside the bash CLI, parsing engine and instance JSON and emitting the `--json` contract; standard library only; no network; no third-party packages; no subprocess beyond stdin and stdout; type annotations where they carry meaning, never as ritual. This is the only exception of its kind: introducing a new language or interpreter requires the owner's explicit approval, recorded here with the reason. Enforcement is at build time, not by honor: a language-set gate fails the chain on any tracked file outside the allowed extension set or any interpreter invocation outside the sanctioned scope, and each crate's build script fails compilation on the same condition, so an inadvertent breach breaks `cargo build` as well as the gates. The sanctioned scope is the python3 heredocs in `strata-dsh-corridor.sh` and nowhere else. Sunset: when the CLI port to Rust lands, the Python snippets are deleted with it, and this decision's terminal condition is that deletion.

## D12 — Lock-to-safe slider coupling parked (decided 2027-01-02; owner chose "park")

The custom card's three sliders stay free. Two lock forms were considered and neither was built. Coupled lockstep (moving one slider recalculates the others to stay inside the gate) must choose which knob yields when several values would keep the gate safe; that precedence is a new classification policy the corridor has never owned, and it hides the coupling the card exists to reveal. Clamping (restricting each slider to the feasible interval given the others) invents no precedence but hides the shape of the unsafe set, and cannot rescue the dropdown leg since a clamped window can still land off-dropdown. The safety contract stays where it is: at commit time, Apply locked while the gate fails, with the readouts showing coupling live as the owner drags. Reversible: if the owner ever wants a guard, the clamping form with CLI-computed safe intervals (a resolve additive key plus suite coverage) is the honest shape and deserves its own plan round. Recorded in PROGRESS item 29 and in the RUNBOOK's banner section.

## D13 — Experimental tension resolved: align resolve with apply; negative-margin explanation is an always-present collapsed expander (decided 2027-01-02; owner chose)

**The tension.** The same 524,288 / 0.75 / 32,768 configuration appeared twice on the Corridors page with opposite verdicts. The library card's Experimental profile applied (gate is internal arithmetic only; applying raises the wall). The custom card's Experimental pill was blocked because `resolve`'s gate adds a live-wall leg (window must be at most the current wall) that `apply` does not have, and because `resolve` mislabels the experimental risk: it sets the risk statement but not `risk_confirm_required` or `risk_class`, so the card showed the danger banner and never the ack row.

**The decision (Option A).** Align resolve with apply. Drop the live-wall leg from resolve's hard gate, keeping margin-under-wall as the readout it already is. Fix the experimental risk fields so `risk_confirm_required` is true and `risk_class` is "experimental" when the composition matches an experimental profile. Experimental then applies from the custom card behind the same ack as the library card. This honors D6 and the original design. The GUI already has the ack machinery, so this is a CLI-side fix plus the suite.

**The explanation.** A negative margin is explained by an always-present collapsed expander on the custom card, not a banner, so the card never jumps. Collapsed it is one line in every state; a click expands it. The belly varies per state with a per-state header. The safe state's belly is a generic reading guide that absorbs the current gray provenance line. Alarm-banner stability (fixed slots so class switches never reshape layout) is in scope for the same work.

**Number format.** Human-facing prose uses K figures (512K, 256K), not exact integers, because every window value is a whole multiple of 1024, so K is exact, not a rounding. Exact integers stay in the readouts and the JSON contract. The CLI owns the formatting (D1).

## Dead ends — do not repeat

- **`cargo fetch` inside the session sandbox:** DNS resolves but TCP egress fails (cargo reports "Could not resolve host: index.crates.io"). Needs user-approved full access; the escalation was rejected 2026-12-30. Plan around it (yad route) or get explicit approval first (eframe route).
- **The failed fetch still wrote `gui/Cargo.lock`** (dependency resolution precedes the registry write). Kept and committed — it is a pinned, offline-usable resolution of the exact tree, useful for step 3 of the D2 protocol.
- **Hunting the DSH-injected `contextWindow`:** not present in patch files, `agents.db`, `cherrystudio.sqlite`, IndexedDB, or Partitions (all searched 2026-12-30). Cherry Studio injects it at DSH launch; `status` therefore *verifies* it from the session log and never writes it.
- **Port-scanning for a Strata management API:** `:47832` 404s on health/ openapi/api/v1/instances/instances/config/settings. Don't waste a turn on it.

*For the full documentation index, see [README.md](../README.md).*
