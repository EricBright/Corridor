# Runbook — when the corridor misbehaves

## `status` says DRIFT

Read the verdict lines in order; each names its knob.

| drift | fix |
|---|---|
| `wall != profile window` | Strata side: set the dropdown (or let `apply <profile>` do it), then Unload → Load; the tool polls `:47831` until `n_ctx` matches |
| `DSH believed window` differs from wall | Cherry Studio provider config for the gateway model: set contextWindow to the wall, **then restart DSH** (the number is injected at launch) |
| `DSH output cap` differs from profile | Same place: max output token |
| `patch ratio != profile ratio` | `apply <profile>` (compaction policy hot-reloads; no restart) |
| `context memory != KV_MODE` | Strata → Expert settings → Context memory; `automatic`/`int8` can be written by `apply`, others are UI-only |

After any Strata-side change, always re-run `status` before trusting a session: the two fill percentages should read 1:1 again.

## The engine choked mid-session

1. **Stop sending.** Retries are what escalated yesterday's incident into Strata's 4-crashes-in-10-minutes lockout. One failed request is information; five are a funeral.
2. Wait out the lockout (~10 min) or restart the model from Strata (Unload → Load). Then `status` to confirm the wall.
3. If the session is alive but huge: run `/compact` **now**, while the engine answers. Summaries route to the same engine; a dead engine means no compaction.
4. If the session is dead: open a new session on a cloud model (the escape hatch used on 2026-12-29), or on the local model after the reload, and re-enter the task from a fresh context. The corridor tool's job is to make step 4 rare.

## Changing the corridor

```bash
./strata-dsh-corridor.sh apply 128k-stable --dry-run   # see the plan
./strata-dsh-corridor.sh apply 128k-stable             # write + verify
./strata-dsh-corridor.sh watch 120                     # confirm on real traffic
```

Then in Cherry Studio, if `status` names the window or output cap: set them and restart DSH. `watch` should show one `request/context` at the new window.

## Undo

```bash
./strata-dsh-corridor.sh revert                 # pristine (or shipped if never captured)
./strata-dsh-corridor.sh revert --to <tag>      # a captured baseline
./strata-dsh-corridor.sh snapshot my-tag        # capture a new baseline anytime
```

Revert restores the patch and instance files, re-does the Strata reload click poll, and prints a fresh verdict. Every `apply`/`revert` backs up first into `logs/backups/<timestamp>/`.

## Known traps

- **DSH restarts change injected numbers; patch changes do not.** Compaction policy hot-reloads (`patchReload: live`); provider contextWindow / output cap need a restart.
- **The instance JSON can be clobbered** by a Strata UI edit landing between the tool's read and write; the mtime guard refuses in that case — re-run. The guard itself is verified by hand, not by the test suite: the fake tree is single-threaded, so no test can make the file change mid-write (docs/FALSIFIABILITY.md, mutant M4a and worklist item 11). The re-arm after our own write IS suite-covered (mutant M4b).
- **`--verify-only`** exists for when you want to drive Strata's UI yourself but still want the verification and the DSH-side policy written.
- **Experimental profiles and FP16 KV at ≥256K** need `--i-know-risks`; read the profile's comment block first (VRAM and `#2090` exposure).

## Concurrent sessions and subagents

Subagents (and any second DSH session) run in their own context: the main session's fill estimate stays still while Strata's count climbs. That is expected — each session has its own usage accounting, and the corridor invariant is per-session. Two things to know:

- **Engine load is shared; the corridor is not.** If two sessions run near their triggers at once, the engine sees two large prefills competing for slots. Strata's slot manager handles this — the informational `#2090` "starting it earlier" lines in the engine log are it doing its job. The signal to act on is the *fatal* `#2090` variant ("no chunk of this request fits the slots that can be lent") or VRAM-below-reserve WARNINGs while both sessions are high: that is aggregate load, and the fix is to let one session compact or finish before pushing the other. The corridor tool guarantees per-session invariants; it deliberately does not schedule engine slots.
- **Unverified assumption:** subagent sessions are assumed to inherit the managed compaction policy (`profiles/web/cordis.patch.yml`; trigger 196,608 at ratio 0.75). Watch a long-running subagent's fill: if it crosses ~196K without a compaction event, subagents are not under the managed policy and this section needs a correction. (Observed 2026-12-30: a background subagent climbed Strata-side while the main fill stayed still; it finished before reaching the trigger, so the question is still open.)

*For the full documentation index, see [README.md](../README.md).*
