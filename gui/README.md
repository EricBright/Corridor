# gui/ — dormant eframe scaffold

A complete eframe 0.32 app (parses `list --json` / `status --json` from the
corridor CLI; never re-implements corridor math; worker-thread subprocesses;
status/profiles/apply/baselines/watch tabs + raw-output details pane) —
written 2026-12-30, **never compiled**: the session sandbox blocks crates.io
egress, and the dependency-surface decision is open.

Before resuming, read [../PROGRESS.md](../PROGRESS.md) ("Open decision") and
[../docs/DECISIONS.md](../docs/DECISIONS.md) (D2 — the vetting protocol that
must precede any compile). `Cargo.lock` is committed (pinned 396-package
tree) so an offline, vendor-based build is possible once the route is
approved. The zero-dependency alternative (bash+yad) needs none of this.