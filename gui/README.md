# gui/ — Corridor GUI (eframe 0.37, Rust)

A Rust/eframe app over the corridor CLI. It parses `list --json` / `status --json`, never re-implements corridor math, runs the CLI on worker-thread subprocesses, and presents status / profiles / apply / baselines / watch tabs plus a raw-output details pane.

## Status

Refreshed from eframe 0.32 to **0.37** during Phase D vetting (2026-12-30). The dependency tree was fetched and audited against the D2 protocol before any build: no network-I/O crate is compiled, the build scripts are bounded (compiler-version probes plus one bundled C log shim and a couple of `pkg-config` library locators), and the FFI surface is the standard GPU/windowing stack. eframe 0.37's default renderer is **wgpu** (Vulkan/Metal/DX12); `glow` (OpenGL) remains available as a non-default feature if a smaller surface is ever wanted.

## Building

Dependencies are **not** vendored into the repo. They live in a cargo-home outside the repo: a cache on the build machine, shared across projects when the operator points the resolver at one. Build through the resolver so the repo never depends on any machine-specific folder:

```
bash gui/cargo.sh build --release
```

`gui/cargo.sh` resolves `CARGO_HOME` in this order: `$CORRIDOR_CARGO_HOME` (the relocation handle: point it at a shared cache or any other home), else a project-local `~/.cargo-corridor`, created on first use. If the resolved home has no unpacked registry it runs `cargo fetch` once (needs network); afterwards builds are offline. `Cargo.lock` is committed and pins the resolved tree, so the build is reproducible given the same cache.

## Headless GUI verification — gui/test-nested

`gui/test-nested` runs the GUI inside a private virtual KWin Wayland session
(`kwin_wayland --virtual`), so smoke runs and UI checks never open a window on
the owner's desktop, steal focus, or ring the host's notification daemon. The
idea and most of the discipline — a per-run private directory, a private
`XDG_RUNTIME_DIR`, a wait-for-socket loop so the app never races a
half-started compositor, a bounded TERM-then-KILL, a loud host fallback — are
carried over from CiteWell's `scripts/test-nested` (commits `93edcf301` and
`95beebdf0`). Three divergences, each deliberate:

1. The run directory lives under `logs/` (gitignored), not under `/tmp`: this
   shell's `/tmp` is a per-command tmpfs, so a failed run's diagnostics would
   vanish with the command that produced them. The Wayland socket runtime dir
   stays short under `/tmp` anyway, because kwin refuses socket paths over 108
   bytes — the lesson that cost the first probe its run.
2. Nothing is ever deleted. Successful runs are *moved* to `logs/.trash/` and
   failed runs stay in `logs/` for inspection; CiteWell's runner `rm -rf`s its
   directory, and the owner's standing rule of 2026-12-31 forbids irreversible
   deletion of files and folders.
3. The session gets a private D-Bus bus (`dbus-run-session`). Two KWins on one
   session bus fight over `org.kde.KWin`, and the portal services a nested
   session spawns (keyboard, document portal, notifications) would otherwise
   ring the host's notification daemon — the interruption this tool exists to
   prevent. A second trap found the hard way: the inner script must log to a
   file, never to a pipe into `tee`, because those portal children inherit the
   write end and hold it open after the script exits. The same inheritance
   applies one level up — the private bus daemon inherits the wrapper's own
   stdout and outlives the session script, so `gui/test-nested | grep` hung
   exactly like the tee pipe did, until the bus got its own log and nothing
   outside the wrapper inherits its stdout. Piping the wrapper is safe now.

Usage: `gui/test-nested [--seconds N] [--capture out.png] [-- binary args...]`.
The exit status is the app's own when it dies early, 0 when it survives the
whole window; the session log prints after every run.

What it verifies today: the app starts, renders for N seconds under a real
compositor with real fonts, and exits cleanly; panics land in `app.log` inside
the run directory. What it does not verify: pixels. `--capture` shells out to
spectacle, which has been observed to hang against a `--virtual` KWin (KWin
6.8.4, measured 2026-12-31), so the capture is wrapped in a timeout and its
failure warns instead of failing the run. A pixel path — KWin's screenshot D-Bus
interface called directly, or an app-side GL readback — is open work, tracked as
a side quest in [PROGRESS.md](../PROGRESS.md).

## Before resuming

Read [../PROGRESS.md](../PROGRESS.md) and [../docs/DECISIONS.md](../docs/DECISIONS.md) (D2 — the vetting protocol and the route decision). The scaffold was written for eframe 0.32 and ported to 0.37 during Phase D — the API updates are applied and it builds and links cleanly. The zero-dependency fallback (bash+yad) needs none of this and stays available.
