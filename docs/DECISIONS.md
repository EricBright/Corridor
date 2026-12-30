# Decision records & dead ends

Domain-expert doc: what was chosen, why, what was rejected, and which paths
led nowhere. Read when asking "why is it this shape?" — or before repeating a
dead end. Current state lives in [../PROGRESS.md](../PROGRESS.md).

## D1 — The GUI is a thin facade over the tested CLI (decided 2026-12-30)

**What:** any GUI (eframe, yad, whatever) runs the CLI as a subprocess and
parses its `--json` output. It never re-implements corridor math and never
writes config files itself.
**Why:** the bash CLI is the audited, 61-assertion-tested source of truth. Two
implementations of the gate arithmetic would drift, and the GUI would become an
untested second brain touching the user's configs.
**Rejected:** GUI-native math/write paths (drift risk); webview/Tauri (a
browser engine inside a process that touches configs, for no gain here).
**Reversibility:** full — the CLI works standalone; the GUI is purely additive.

## D2 — GUI toolkit: OPEN, deferred 2026-12-30 ~03:15 AST

**History:** eframe was chosen first — the only toolkit the disk-migration
feasibility study verified compiling on this machine with zero dev headers
(`disk-migration/reconnaissance/feasibility-gui.md`; guiprobe became a 5.8 MB
AppImage that opened a window). The user then objected to the dependency
surface *before any vetting had been shown*. That objection is upheld: the
vetting story should have preceded the download proposal, not followed it.

**Dependency facts (2026-12-30, from `gui/Cargo.lock` ≡
`disk-migration/automation/gui/Cargo.lock`, both resolving eframe 0.32.3):**

- 396 resolved packages. ~120 are platform-dead on Linux x86_64
  (`winapi*`, `windows_*`, `objc2-*`, `ndk*`, `jni*`, `wasm-bindge*`); a
  further block are compile-time proc-macros (`syn`, `quote`, `serde_derive`…);
  the runtime stack that actually matters is ~70 crates: `egui`/`epaint`/`emath`
  (rendering), `winit`+`glutin`+`x11rb`/`wayland-*` (windowing), `glow`+
  `khronos*` (GL), `serde`/`serde_json` (JSON parsing). None are designed for
  network I/O; the app's only I/O is the CLI subprocess we control.
- The genuine compile-time vector is **`build.rs` scripts** (arbitrary code at
  build time — the xz-style hiding place). Hence the vetting protocol, in
  order, nothing skipped:
  1. `cargo fetch` — downloads sources, **runs nothing**;
  2. audit on disk: list every crate with a build script, every crate exposing
     network APIs, every FFI boundary → ~15–25 crate shortlist for user review,
     each with its role explained;
  3. user approves → `cargo vendor` (sources in-repo, offline reproducible
     builds) + pinned `Cargo.lock` in git;
  4. only then `cargo build`.
- **Environment constraints (measured 2026-12-30):** the session sandbox blocks
  crates.io egress (DNS resolves `index.crates.io`, TCP connections fail);
  escalation to full access was **rejected by the user**. `MISE_CARGO_HOME`
  (`$HOME/.config/CherryStudio/Toolchain/mise/cargo`) does not exist;
  `~/.cargo/registry` holds ~94 crates, none eframe-related; migrate-gui's
  1.8 GB `target/` is a backup leftover (built 2026-10-20), not a reusable
  cache. Any eframe build needs user-approved network access or a vendored
  source tree.

**Zero-dependency alternative present on this machine:** `yad`, `kdialog`, and
`zenity` (4.2.2-5.fc45) are all installed. A bash+yad GUI adds **no new supply
chain** — it reuses the system's shipped GTK toolkit — and covers every planned
panel (status tiles, profile lists, dry-run text panes, apply flow with
checkbox, revert confirm, watch progress). Trade-off: dialog-style UI, less
polish than eframe. This was the assistant's recommendation at deferral time.

**Decision pending:** user picks the route (see PROGRESS.md "Open decision").

## D3 — Strata's side is semi-automated (decided 2026-12-30)

**What:** `apply` edits `--max-context` in `~/.strata/data/native-instances/*.json`
(mtime-guarded), then prompts the single irreducible Unload → Load click, and
polls `:47831/v1/models` until `n_ctx` matches.
**Why:** no control API exists — `:47832` returns 404 on every probed route
(2026-12-30). The instance JSON is the source of truth: its mtime precedes the
engine start line by ~10 s (observed 01:28:46 vs 01:28:56), proving Strata
writes it when the dropdown changes.
**Rejected:** verify-only as the default (more manual, user chose flag-gated
"both"); editing `state.json` (not the source of truth for engine args).

## D4 — KV modes: only `automatic` and `int8` are script-writable (decided 2026-12-30)

**Evidence:** the engine start line at 00:43:35 carries `--kv int8` (pinned);
the start line at 01:28:56 carries **no** `--kv` flag — that was the Automatic
dropdown, and Strata resolved INT8 at startup. Those are the only two tokens
verified on this machine, so `apply` writes only those; `fp16`/`fp8`/`q4`/`k8-v4`
are verified-but-never-written (status reports drift, the UI sets them).
**FP16 guard:** `fp16` at W ≥ 262,144 requires `--i-know-risks` — it doubles
cache bytes, and both observed runs already sit below their VRAM reserves
(482/512 MiB at 131K; 873/896 MiB at 256K, engine log WARNING lines).

## D5 — Dual baselines (decided 2026-12-30; user chose "Both")

Shipped known-good (`shipped/known-good.env` = the 256k-corridor values
verified healthy 2026-12-30) **and** re-capturable `pristine` via `snapshot`.
`revert` with no argument restores `pristine` if captured, else shipped.
Every apply/revert additionally drops timestamped backups under `logs/backups/`.

## D6 — `512k-experimental` ships behind `--i-know-risks` (decided 2026-12-30; user chose)

The gate math passes (trigger 393,216 + 32,768 ≤ 524,288, margin 98,304), but
the engine-side exposure is real: Strata already warns "only 928 of 10240
expert slots resident … consider lowering --max-context" at 256K, and 512K
doubles KV pressure on top. The DSH route has no compaction escape hatch —
summaries route to the same engine that would be choked. The user tolerated
512K in Strata's *own* chat (different compactor, shorter prompts, graceful
fallback); that experience does not transfer to the gateway route. Hence:
shipped, but gated and documented.

## Dead ends — do not repeat

- **`cargo fetch` inside the session sandbox:** DNS resolves but TCP egress
  fails (cargo reports "Could not resolve host: index.crates.io"). Needs
  user-approved full access; the escalation was rejected 2026-12-30. Plan
  around it (yad route) or get explicit approval first (eframe route).
- **The failed fetch still wrote `gui/Cargo.lock`** (dependency resolution
  precedes the registry write). Kept and committed — it is a pinned, offline-
  usable resolution of the exact tree, useful for step 3 of the D2 protocol.
- **Hunting the DSH-injected `contextWindow`:** not present in patch files,
  `agents.db`, `cherrystudio.sqlite`, IndexedDB, or Partitions (all searched
  2026-12-30). Cherry Studio injects it at DSH launch; `status` therefore
  *verifies* it from the session log and never writes it.
- **Port-scanning for a Strata management API:** `:47832` 404s on health/
  openapi/api/v1/instances/instances/config/settings. Don't waste a turn on it.

*For the full documentation index, see [README.md](../README.md).*