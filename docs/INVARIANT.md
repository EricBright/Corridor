# The corridor invariant

## The failure this encodes (2026-12-29/30, observed live)

1. **Two denominators.** DSH's request header resolved `contextWindow: 262144`
   while Strata's engine ran `--max-context 131072` (`/v1/models` reported
   `context_length: 131072`). Fill percentages read exactly 2:1 (DSH 31% /
   Strata 64%, then 36% / 73%, then Strata 82% ≈ 107K of the real 131K).
2. **The trigger could never fire.** `dsh-compaction-basic` triggers at
   `floor(min(W × ratio, W − headroom))` with `W` = the window **DSH believes**.
   At W=262144 and ratio 0.8 that is ~209,715 — beyond the engine's 131,072
   wall, so pressure compaction was unreachable; the engine died first.
3. **The death was not a clean rejection.** Strata failed with generic
   `500 internal_error` / `503 engine exited` / `prefill: no chunk of this
   request fits the slots that can be lent (#2090)`. DSH's overflow recovery
   doesn't recognise those, so it retried (34 retry events in one session),
   helping trigger Strata's supervisor: *"The engine stopped 4 times in 10
   minutes, so it is not started again for now."*
4. **No escape hatch.** Compaction summaries route to the model that last
   answered — the same local engine. When it was locked out, `/compact` failed
   too. The session survived only by switching to a cloud model.
5. **Manual compaction is brutal.** The one successful `/compact` condensed a
   74,383-token range into a 5,526-character checkpoint (~40:1). Frequency and
   per-event loss are both quality axes — see [QUALITY.md](QUALITY.md).

## The invariant

With `W` = engine's live `n_ctx` (ground truth from `:47831/v1/models`):

```
trigger      = floor(min(W × ratio, W − headroom))
trigger + output_cap + margin_floor  ≤  W
W − trigger  ≥  minSummaryTokens        (DSH rejects the config at load otherwise)
retainRatio  <  thresholdRatio          (when retainTail: true)
DSH contextWindow == W                  (manual knob; gateway exposes no context_length)
```

`apply` recomputes all of these before writing anything; a failing profile is
refused. The gate is arithmetic, not opinion — e.g. `128k-stable` with a 32K
output cap leaves only 6,554 tokens under the wall and fails a 16K margin
floor; with a 24,576 output cap it passes at 14,746.

## Profile math (as shipped)

| profile | W | ratio | trigger | +output | margin left | cadence (est.) |
|---|---|---|---|---|---|---|
| 128k-stable | 131,072 | 0.70 | 91,750 | 116,326 | 14,746 | ~72K |
| 256k-corridor | 262,144 | 0.75 | 196,608 | 229,376 | 32,768 | ~155K |
| 512k-experimental | 524,288 | 0.75 | 393,216 | 425,984 | 98,304 | ~311K |

## Evidence appendix (engine log, 2026-12-30)

- `prompt 111777 tokens = 111772 reused + 5 read` — the pre-reload fill behind
  the "82%" reading.
- `strata start warning: only 928 of 10240 expert slots resident (< 1000);
  decode will be heavily PCIe/CPU bound (consider lowering --max-context)` —
  the 256K run's expert pressure.
- `WARNING: 873 MiB of VRAM free at request start is below the requested
  --vram-reserve-mib 896` — thin reserve while serving.
- Start lines: 00:43 carried `--kv int8`; 01:28 carried no `--kv` (dropdown on
  *Automatic · INT8*, which Strata resolves at start). `automatic` = flag
  omitted; that is the mapping `apply` writes.
- Decode stayed 80–93 tok/s in both runs: expert placement affects latency and
  crash risk, **not** per-token quality.

## Why the DSH side can't self-correct

The Cherry Studio gateway's `/v1/models` omits `context_length` entirely (only
Strata's own endpoint exposes it), and the injected provider config lives where
the gateway app puts it at launch. So `status` **verifies** the believed window
and output cap from the session log and names the knob when they drift; it
never writes them.

*For the full documentation index, see [README.md](../README.md).*
