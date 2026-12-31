#!/usr/bin/env bash
# The "no facts in UI" lint — the facade rule (D1) made executable.
#
# The GUI is a thin facade over the tested CLI: every number it displays
# arrives verbatim from the CLI's --json. A corridor constant carried in the
# GUI's own source is a number that goes stale silently when the domain
# moves, and the app would then lie with a straight face. This script greps
# the GUI source for the known constants and fails if any appear.
#
# The list mirrors docs/DECISIONS.md D1 ("known corridor constants") plus
# DSH's default ratio, which the GUI quoted in a help string until the lint
# caught it on its first run (2026-12-31, commit 5668bc3). Prose is not the
# target — numeric literals are; prose explanations are judged by review,
# and the About card's prose facts are deliberately not this script's job.
#
# Usage: gui/facade-lint.sh — exit 0 when clean, 1 with findings, 2 on misuse.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GUI_SRC="$REPO/gui/src"

# 262144 = the 256k wall; 196608 = 192k; 147456 = 144k; 47831 = Strata's
# models port; 0.75 = the verified corridor ratio; 0.9 = DSH's default
# ratio, the zero-margin one. The ratios are matched with boundaries so a
# longer number (0.95, 10.75) does not trip a false positive.
PATTERN='262144|196608|147456|47831|(^|[^0-9.])0\.75([^0-9]|$)|(^|[^0-9.])0\.9([^0-9]|$)'

if [[ ! -d "$GUI_SRC" ]]; then
	echo "facade-lint: no GUI source at $GUI_SRC" >&2
	exit 2
fi

if grep -rnE "$PATTERN" "$GUI_SRC" --include='*.rs'; then
	echo "facade-lint: the GUI source carries corridor constants." >&2
	echo "facade-lint: D1 says no facts in UI — numbers arrive from the CLI's --json, never from memory." >&2
	exit 1
fi

echo "facade-lint: clean — no corridor constants in gui/src."