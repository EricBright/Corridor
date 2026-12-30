#!/usr/bin/env bash
# gui/cargo.sh — run cargo for the Corridor GUI against the shared cargo-home.
#
# The dependency sources live in a cargo-home OUTSIDE this repo: a shared cache
# on this machine that other projects reuse. This script keeps the repo from
# depending on that folder's exact location, so relocating it does not break the
# build:
#
#   * Set CORRIDOR_CARGO_HOME to point at a moved (or alternate) cargo-home and
#     everything follows — that is the relocation handle.
#   * Otherwise the current shared home is used.
#   * If neither exists, a fresh cache is created under ~/.cargo-corridor.
#   * If the resolved home has no unpacked registry yet, `cargo fetch` populates
#     it (needs network once; afterwards builds are offline).
#
# Usage:  bash gui/cargo.sh <cargo args…>     e.g.  bash gui/cargo.sh build --release
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

shared_home="My_AI_Tools/cargo-home"
fallback_home="$HOME/.cargo-corridor"

if [[ -n "${CORRIDOR_CARGO_HOME:-}" ]]; then
  export CARGO_HOME="$CORRIDOR_CARGO_HOME"
elif [[ -d "$shared_home" ]]; then
  export CARGO_HOME="$shared_home"
else
  export CARGO_HOME="$fallback_home"
fi

if [[ ! -d "$CARGO_HOME/registry/src" ]]; then
  echo "corridor: no unpacked registry at $CARGO_HOME — fetching sources (needs network)…" >&2
  cargo fetch --manifest-path "$here/Cargo.toml" >&2
fi
echo "corridor: CARGO_HOME=$CARGO_HOME" >&2
cd "$here"
exec cargo "$@"