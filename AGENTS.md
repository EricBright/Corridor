# AGENTS.md — guidance for coding agents in this repo

Read [README.md](README.md) first (documentation index), then [PROGRESS.md](PROGRESS.md) for the current state and the exact resume procedure. The domain lives in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) (layer model, gates, phase plan) and [docs/DECISIONS.md](docs/DECISIONS.md) (decisions D1–D9 and dead ends — do not repeat them). The working repository is SHA-256 object format with `origin` at `https://github.com/EricBright/Corridor` (`main`); push with `git push origin main` and the tags. Baseline captures under `baseline/` are local-only by decision (D8) — never commit them.

## Quality gates

Run the gates in `gates.toml`, cheapest first: the bash lint, the GUI format/clippy/facade lints, then the bash suite. The fast tier takes seconds while warm, so it is the edit gate; the full tier adds the GUI build and test. Before handing the branch back, the full chain must pass on the final tree and `gate.py verify` must exit 0.

- Do not edit `gates.toml` or `.gates/baseline.json` to make a gate pass. A configuration change is a deliberate, visible act through `gate.py adopt` — and only with the owner's agreement.
- Do not add suppression comments to make a lint gate pass. The runner's suppression scan does not cover bash (`# shellcheck disable` is invisible to it), so the protection is manual: a new shellcheck suppression needs the owner's explicit approval and a reason tag (ARCHITECTURE §7). False positives are better solved as a `gates.toml` config decision.
- `test-corridor.sh` is frozen: any changed line fails the run — bash has no imports, so even pure additions fail. The only path is `gate.py accept-tests --reason "..."` with the owner's answer recorded. The project's standing rule: assertion counts may only grow (currently 106); weakening or deleting one needs a recorded verdict, and the falsifiability audit ([docs/FALSIFIABILITY.md](docs/FALSIFIABILITY.md)) is the reference for what "weakened" means.
- The lint floor (`.gates/baseline.json`) may only go down; it starts at zero findings per code. `gate.py bless` refuses to raise it.
- The `--json` contract (`corridor-list/v1`, `corridor-status/v1`) is additive-only: documented keys may never be removed or renamed (suite section 13 fails on that); new keys may be added. Breaking changes require a schema version bump and the owner's decision.
- Receipts go to `.gates/receipts/` (gitignored). If a gate cannot run, say so — `unverified` is never reported as `pass`.

If the `lint-skill` is installed, `gate.py start` before editing and `gate.py run` after each batch; `gate.py run --tier full` then `gate.py verify` is the handoff. Without the skill, run the `gates.toml` commands by hand; the rules above still apply.
