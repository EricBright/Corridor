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

`status` now tells the two `#2090` worlds apart for you: `engine_warning_classes` in the JSON (and a red FATAL marker in the human output) counts the displayed warning window as fatal / informational / other, using the `SIGNATURE_2090_*` patterns from the facts layer. Fatal → act (stop sending, see "The engine choked mid-session" above). Informational → the slot manager adapting, no action. Other → an unrecognized variant; treat it as worth a look, because an unclassified warning is a warning the tool cannot yet bless. The patterns are facts: if Strata ships a new variant, add it to `facts/environment.env` (or your overrides file), not to the code.

## User overrides — this machine's reality

The repo is host-agnostic: `facts/*.env` ships generic defaults, and everything incidental to *this* machine lives in one file outside the repo:

```
~/.config/strata-dsh-corridor/user-overrides.env
```

It is sourced after the facts and before the `CORRIDOR_*` env vars, so precedence is: env (tests) > this file > facts. Hand-edit it like any env file — `KEY=value`, one per line, comments with `#`. Typical contents after moving an HDD or renaming a folder: `STRATA_INSTALL=/new/path`, maybe `DSH_HOME` or `MODELS_URL` if a port changed. The file is optional; an empty or absent file means "no overrides, facts apply as shipped". The CLI never creates or writes it (the GUI will, in Phase D) — hand-editing is a supported path. When in doubt which layer a value came from: the facts defaults are readable in `facts/environment.env`, and anything not there is yours.

*For the full documentation index, see [README.md](../README.md).*

## Banner classes, modal verbs, and the custom card (wave 2, 2027-01-02)

The custom corridor card on the Corridors page shows one banner class at a time, and the class is decided by what the CLI can prove, not by how alarming the composition looks.

- Danger class, Apply locked: the gate arithmetic fails. The banner is the CLI's own gate reason, blunt and numeric, and Apply stays disabled until the values come back inside the gate. Nothing reassures beside it.
- Warning class plus acknowledgement: the gate passes but the composition carries a risk class, fp16 KV at or above the fact `FP16_RISK_WINDOW_MIN`, or a matched experimental profile. The banner is the CLI's risk statement and the checkbox mirrors `--i-know-risks`.
- No banner: the calm gate-pass line appears only in the absence of both classes above. Reassurance never sits beside danger.

The modal verbs match the proof. "Will fail" appears only where the CLI owns the equation that fails, trigger plus cap versus the window, or window versus Strata's dropdown. Elsewhere the sentences state proven facts plainly, with numbers, and no invented certainty: fp16 doubling the cache is proven, but a freeze is conditional on VRAM headroom the resolve path does not measure, so the banner says the doubling and stops there. When headroom becomes measurable, the sentence may be upgraded with the comparison shown.

Readouts refresh on slider release, one resolve call per release, never mid-drag, and the value label echoes the held value only. The preset pills' lit state is resolve's `matching_preset`; the GUI compares nothing. Save as preset stays disabled this wave by the owner's decision: writing a preset needs the provider and model identity the card does not hold, a named follow-up.

The prose rules behind all of this live in docs/STYLE.md, section "Interface prose", which cites the KDE Human Interface Guidelines (https://develop.kde.org/hig/text_and_labels/) for the sentence-case and terminal-period classes.

The owner's observations on the installed bundle (2027-01-02) produced a polish batch. The three banner classes now share one widget: the gate-pass line renders through widgets::banner tinted OK, same box and same type scale as danger and warn, so switching class never reshapes the layout; what remains of the height change is the line count of the CLI's own sentence, which is content, not class. The window slider became an index over resolve's ranges.window.choices, Strata's dropdown values inside the declared range, tick-marked at each accepted value, so the slider never visits an intermediate the engine would refuse. The cap slider fills from the profile's own maxout, a new additive list key, rather than the bound route's ceiling, which is what had kept every preset pill dark, and resolve now compares ratios numerically, so the two-decimal formatting the GUI sends cannot miss a match. Sliders take the full available width and their ticks inset to the handle's travel. The drawn track follows because egui's Slider sizes itself from Spacing::slider_width and ignores the rect handed to it, so each row pushes the row width into the style before adding the slider (owner's second slider observation, 2027-01-02).

## Model capability misalignment (wave 1, 2027-01-01)

`status` compares what the engine reports about the loaded model's input
modalities against what the DSH route on disk declares for that model, and
prints the result as a labeled row beside the verdict. The comparison never
changes the verdict or the exit code.

- **match**: the route declares exactly what the engine reports.
- **narrower**: the route declares fewer modalities than the engine reports,
  including the case where the route declares nothing and the plugin default
  (text-only) applies. Image attachments are refused by DSH before they send.
  Fix: add the missing modality to the route `input:` list in
  `~/.dsh/profiles/web/cordis.patch.yml`, then restart DSH. Restarting Cherry
  Studio restarts DSH.
- **wider**: the route declares a modality the engine does not report. DSH
  accepts the attachment and the engine rejects it, and error cascades against
  a rejecting engine are how the founding failure escalated (INVARIANT.md).
  Fix: remove the modality from the route `input:` list, or accept the failure.
- **unverifiable**: the comparison could not be made. The class names which
  side is unknown and why: `served-unreachable`, `served-unparseable`,
  `served-error-body`, `served-lacks-key` (the engine build predates the
  modality report), `served-wrong-endpoint`, `declared-binding-failed` (no
  route declares the engine's base URL), `declared-unparseable`,
  `declared-default-unknown`. An unverifiable row is never green and never
  pass.

The in-effect leg is never claimed: DSH does not log the modality list it
applied, so a route edit takes effect only at harness start. The standing row
says so on every run. `status --show-binding` prints which route was bound to
the engine and why.
