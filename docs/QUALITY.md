# Relative quality of the corridor options

What each knob costs in output quality, comparatively. `list` prints the short
version per profile; this is the long version.

## What never changes per-token quality

Where expert weights or KV cache **live** (VRAM vs streamed over PCIe) changes
latency and crash risk, not math: the same weights are computed, and
speculative decoding is exact. Measured on this machine: 80–93 tok/s decode at
both 131K and 256K windows, expert-cache hit rates 42–58% in both. The hard
quality failure is a **crash** (session death, 10-minute lockout), not a slower
or dumber token.

## Axis 1 — conversation context window (Strata dropdown)

| window | raw memory horizon | compaction cadence (est.) | relative quality |
|---|---|---|---|
| 8K–64K | tiny | every few turns | the churn trauma: back-to-back condensation; agent memory is mostly summaries |
| 128K | short | ~72K tokens | every retained token inside the model's comfort zone; long-term detail decays **fastest** of the practical three |
| 256K | 2× | ~155K tokens | twice the raw detail before any loss; deep-context attention slightly more diluted than 128K; validated end-to-end 2026-12-30 |
| 512K | 4× | ~311K tokens | maximum raw memory, rarest compaction; pays in attention dilution at depth and in crash risk (VRAM already thin at 256K) |
| 1M | nominal only | — | unreachable in practice on this card; never worked in Strata's own chat either |

Cadence = estimated session growth between compactions (checkpoint + kept tail
assumed). Fewer compactions = less cumulative summary loss; but each compaction
here is heavily lossy (~40:1 observed on a manual `/compact`), so the window
trade is *churn vs dilution vs crash risk*, not free horizon.

## Axis 2 — KV precision (Strata "Context memory")

| mode | relative quality | memory | writable by tool |
|---|---|---|---|
| Automatic · INT8 | baseline; near-lossless | baseline (Strata resolves INT8) | yes (flag omitted) |
| INT8 pinned | identical to Automatic | baseline | yes (`--kv int8`) |
| FP16 | ceiling; ~INT8 in practice | **2× cache bytes** — refused at ≥256K without `--i-know-risks` | no (UI) |
| FP8 | ≈ INT8 at INT8 bytes | baseline | no (UI) |
| K8 / V4 | mild V-cache approximation; cost grows with length | frees ~25% KV bytes | no (UI) |
| Q4 | visible quality loss on long contexts | smallest | no (UI) |

KV precision is a second-order quality axis compared to the window axis; it
matters mainly as the lever that makes a bigger window *survive* (K8/V4 at
512K) or as a no-op (FP16/FP8 vs INT8).

## Axis 3 — compaction policy (DSH side, managed block)

| knob | effect on quality |
|---|---|
| `thresholdRatio` | lower = condense earlier: smaller ranges per event, gentler per-event loss, more events. Higher = rarer but larger, lossier events |
| `retainTail: true` + `retainRatio` | newest ~16% of (W − output) stays **verbatim** after a checkpoint: recent tool results never pass through summary text |
| `headroomTokens` | keeps the trigger away from the wall; interacts with the gate's margin floor |
| `minSummaryTokens` | DSH's load-time rule: a route whose trigger leaves too little room for a summary silently stops compacting — the gate checks it |

## Decision guide

- **Maximum session survival, shortest horizon pain:** `128k-stable`.
- **Verified balance (default):** `256k-corridor` — what today's logs endorse.
- **Longest horizon, accept the exposure:** `512k-experimental` with
  `KV_MODE=k8-v4` set in Strata's UI, `--i-know-risks`, and `watch` running on
  the first heavy requests.
- **Never:** FP16 KV at ≥256K without understanding the VRAM warning, or Q4 KV
  for quality-focused work.

*For the full documentation index, see [README.md](../README.md).*
