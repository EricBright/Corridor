#!/usr/bin/env bash
# gui/cargo.sh: run cargo for the Corridor GUI against a cargo-home outside the repo.
#
# The dependency sources live in a cargo-home OUTSIDE this repo: a cache on the
# build machine that projects can reuse. This script keeps the repo free of any
# machine-specific folder, so the build also works on a clean machine:
#
#   * Set CORRIDOR_CARGO_HOME to point at a cargo-home (a shared cache on this
#     machine, or any other home) and everything follows; that is the
#     relocation handle.
#   * Otherwise a project-local home at ~/.cargo-corridor is used, created on
#     first use.
#   * If the resolved home has no unpacked registry yet, `cargo fetch`
#     populates it (needs network once; afterwards builds are offline).
#
# Usage:  bash gui/cargo.sh <cargo args...>     e.g.  bash gui/cargo.sh build --release
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

fallback_home="$HOME/.cargo-corridor"

if [[ -n "${CORRIDOR_CARGO_HOME:-}" ]]; then
  export CARGO_HOME="$CORRIDOR_CARGO_HOME"
else
  export CARGO_HOME="$fallback_home"
fi

if [[ ! -d "$CARGO_HOME/registry/src" ]]; then
  echo "corridor: no unpacked registry at $CARGO_HOME; fetching sources (needs network)..." >&2
  cargo fetch --manifest-path "$here/Cargo.toml" >&2
fi
echo "corridor: CARGO_HOME=$CARGO_HOME" >&2
cd "$here"
exec cargo "$@"