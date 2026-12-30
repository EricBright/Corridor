# gui/ — Corridor GUI (eframe 0.37, Rust)

A Rust/eframe app over the corridor CLI. It parses `list --json` / `status --json`, never re-implements corridor math, runs the CLI on worker-thread subprocesses, and presents status / profiles / apply / baselines / watch tabs plus a raw-output details pane.

## Status

Refreshed from eframe 0.32 to **0.37** during Phase D vetting (2026-12-30). The dependency tree was fetched and audited against the D2 protocol before any build: no network-I/O crate is compiled, the build scripts are bounded (compiler-version probes plus one bundled C log shim and a couple of `pkg-config` library locators), and the FFI surface is the standard GPU/windowing stack. eframe 0.37's default renderer is **wgpu** (Vulkan/Metal/DX12); `glow` (OpenGL) remains available as a non-default feature if a smaller surface is ever wanted.

## Building

Dependencies are **not** vendored into the repo. They live in a shared cargo-home on this machine (`My_AI_Tools/cargo-home`) that other projects reuse. Build through the resolver so the repo never depends on that folder's exact location:

```
bash gui/cargo.sh build --release
```

`gui/cargo.sh` resolves `CARGO_HOME` in this order: `$CORRIDOR_CARGO_HOME` (the relocation handle — point it at a moved folder), else the current shared home, else a fresh `~/.cargo-corridor`. If the resolved home has no unpacked registry it runs `cargo fetch` once (needs network); afterwards builds are offline. `Cargo.lock` is committed and pins the resolved tree, so the build is reproducible given the same cache.

## Before resuming

Read [../PROGRESS.md](../PROGRESS.md) and [../docs/DECISIONS.md](../docs/DECISIONS.md) (D2 — the vetting protocol and the route decision). The scaffold was written for eframe 0.32 and ported to 0.37 during Phase D — the API updates are applied and it builds and links cleanly. The zero-dependency fallback (bash+yad) needs none of this and stays available.