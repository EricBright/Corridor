# Falsifiability audit — test-corridor.sh (Phase B.0)

Audited 2026-12-30 against the working tree at commit-time of this write. Method: the `test-falsifiability` skill's three phases, adapted per ARCHITECTURE §8 and DECISIONS D7 — structural read, hand-built mutation on a scratch copy, direct sabotage of every survivor's claimed property. This audit can tell you the suite is weak in specific, measured places. It can never tell you the code under test is correct.

## Scope and method

The suite under audit is `test-corridor.sh` (61 assertions, fake tree built in a `mktemp` dir, everything redirected through `CORRIDOR_*` env overrides — verified by reading the suite that no path reaches the real `~/.dsh` or `~/.strata`). The code under test is `strata-dsh-corridor.sh` and the `lib/corridor-common.sh` helpers it sources. Mutants targeted the safety-critical logic only: corridor-gate arithmetic, drift detection, the mtime concurrency guard, dry-run purity, the `--i-know-risks` refusals, the KV write-mode rules, revert, backups, and the JSON contract fields the GUI will consume. Presentation-only code (banner, palette, usage text) got no mutants — there is no operator that breaks a color code, and the assertions there are presence checks, recorded as such.

Baseline check before any mutation: a pristine scratch copy ran **61/61 green, exit 0**, in about 6 seconds per run.

Scratch note: `/var/tmp` is read-only under this session's sandbox and approval prompts are disabled, so the scratch area used the lead's specified fallback, `<workspace>/.b0-scratch` (disk-backed). Every mutant ran from a fresh full copy of the pristine base; the live checkout was never modified except for this file, which was not committed. The scratch area is deleted after the audit.

What was NOT run, and why:

- The skill's Python tooling (`mutation_check.py`, `check_sabotage.py`, `bounded_run.py`). Its operators are Python-AST-based and do not fit bash; D7 forbids installing a bash mutation tool just for this. All 24 post-baseline runs were hand-crafted exact-string mutants, run sequentially under `timeout 120`.
- `shellcheck` — not installed on this machine; the lint gate is a separate quality gate (ARCHITECTURE §7), out of scope here.
- `test-corridor.sh` itself was never mutated. The audit tests its falsifiability against defects in the CLI and lib, not its own syntax.
- `shipped/` and `profiles/` fixtures were not mutated; new fixtures appear below as worklist proposals, since a mutant must break a property of the code, not of the fixture set.
- The Rust GUI (`gui/`) is out of scope — Phase D is pending and it has no test suite yet.

Counts: **Phase 2 — 19 mutants: 8 killed, 11 survived, 0 hung, 0 could-not-run.** Phase 3 plus one follow-up mutant (M6c) and the corrected M3 re-run: **5 runs, all 5 caught the sabotage.** Total 24 runs after baseline. One caveat on the Phase 2 count: the first M3 mutation was mis-crafted (see the ledger note) and its kill measures something slightly different from what the row's description says.

## Phase 1 — structural suspects

Reading the suite against the CLI produced these suspects, each verified (or not) by the runs below.

**(a) `ngrep "automatic profile omits the --kv flag"` (suite L200) — absence-only in form, but defused by fixture seeding.** The fake instance file ships with `"--kv", "int8"` in its args, so the pattern is present until the tool actively removes it; a tool that never writes fails this assertion. Confirmed by mutation M4b, whose *first* failure is exactly this assertion. Not decoration.

**(b) The dry-run / verify-only "untouched" diffs (L168–173, L180–182) — absence-only.** A no-op tool that exits 0 passes both diffs and their paired rc checks. What makes the pair bite is mutation M5 (dry-run falls through to the real write path): "dry-run modified patch" fails. So the property "dry-run writes nothing" is falsifiable; the complementary property "dry-run actually produced a plan" is untested — no assertion greps the output for `DRY RUN` or the planned block. Minor gap, listed in the worklist.

**(c) jchk-style JSON assertions reading fixture-supplied values.** `wall` is defended: the suite mutates `models.json` mid-run (L246–253) and re-asserts `wall == 262144`, so a hardcoded wall would fail. `believed` is not: the session-log fixture always says 262144 and is never mutated, so mutation M14 (hardcode `believed=262144`) survives. Confirmed below.

**(d) The DRIFT rc=1 assertion (L211) is confounded.** In that state *both* `wall != believed` (131072 vs 262144) and `wall != PF_W` (131072 vs 262144) fire. Removing the first drift reason alone cannot flip the verdict — the corrected mutant M3b confirms this: the suite still exited 1 on that state. What caught M3b was the message-text assertion L212 (`2:1 fill signature`), which only that reason's message prints. So the reason is pinned by its message, not by the verdict; the JSON side only checks `drift_reasons` is non-empty (L242), which the second reason satisfies. Verdict-level isolation is missing.

**(e) L160 "list reports 256k-corridor gate ok" overclaims.** The pattern `256k-corridor` also matches the REFUSED line format; the assertion passes for a refused profile. The real gate check is carried by the JSON assertions (L308 bad-margin `gate_ok` False, L309 256k trigger present). Worth tightening, not deletion.

**(f) The fp16 refusal (L207–208) has no write-absence check.** The 512k-experimental case (L271–275) diffs the patch file before and after the refusal; the fp16 case checks only rc and message. Mutations M6b (fp16 guard moved after the patch write — suite passes) and M6c (the same move for the 512k guard — suite fails on "refusal modified patch") prove the asymmetry: the 512k check bites, fp16 has nothing guarding "refusal writes nothing".

**(g) L43's pattern `gate` is nearly ubiquitous** in tool output (banner text, gate messages, usage). Weak but paired with the rc check; cosmetic.

Reading the CLI also surfaced **three safety properties with no assertion at all** — not lying tests, just untested code: apply's pre-write backups (L461–466), the automatic pristine-baseline capture on first apply (L457–460), and the D4 rule that UI-set KV tokens (fp16/fp8/q4/k8-v4) are verified but never written (the `else` branch of `apply_kv_mode`, L232–234). Mutants M9, M10, M11 target these and all survive.

No tautologies, no assertions inside empty loops, no swallowed failures, no skip-style silent coverage loss were found. The `jchk` helper's `2>/dev/null` turns a JSON parse failure into a failed comparison, not a silent pass — that is sound.

## Phase 2 — mutant ledger

Each mutant: fresh copy of the pristine base, one exact-string edit, full suite under `timeout 120`. CLI = `strata-dsh-corridor.sh`, lib = `lib/corridor-common.sh`.

| Mutant | File | Mutation | Outcome | Note |
|---|---|---|---|---|
| M1 | CLI | gate margin leg `MARGIN_LEFT >= PF_MARGIN` → always true | **survived** | bad-margin fails the gate via the *room* leg too; the margin leg is never exercised in isolation |
| M2a | lib | `trigger_for`: min → max (`t2 < t` → `t2 > t`) | **killed** (25 fails) | gate breaks for 256k; trigger math is load-bearing |
| M2b | lib | `trigger_for`: headroom leg never applied (`if (t2 < t)` → `if (0)`) | **survived** | equivalent over the test tree: every profile has `W×ratio < W−headroom`, so the headroom branch never binds (verified for all 7 profiles) |
| M3 | CLI | `wall != believed` drift reason → `!= "ZZZ_NEVER"` | **killed** (5 fails) | mis-crafted mutation: the new condition is always *true*, so this measures false-positive drift, which the suite catches. Corrected mutant M3b below |
| M3b | CLI | corrected: `wall != believed` reason genuinely disabled in both branches | **killed** (1 fail) | caught only by the message assertion L212; the DRIFT verdict rc=1 still held via the confounded `wall != PF_W` reason (see Phase 1 d) |
| M4a | CLI | mtime concurrency guard in `set_instance_arg` removed | **survived** | the guard fires only when the file changes between capture and write; the single-threaded fake tree never does |
| M4b | CLI | mtime re-arm after our own instance write removed | **killed** (1 fail) | the documented stale-mtime race: `--kv int8` write refused; first fail is the L200 ngrep (confirms suspect a) |
| M5 | CLI | `--dry-run` falls through to the real write path | **killed** (3 fails) | "dry-run modified patch" — the diff bites (suspect b) |
| M6a | CLI | both `--i-know-risks` guards neutered | **killed** (4 fails) | fp16 and 512k refusal rc assertions fail |
| M6b | CLI | fp16 guard moved to *after* `write_block` | **survived** | suite passes with the patch file already written before the refusal; fp16 has no write-absence diff (suspect f) |
| M6c | CLI | experimental guard moved to after `write_block` | **killed** (1 fail) | "refusal modified patch" — the 512k diff (L274) bites; proves the fp16 gap is a real asymmetry |
| M7 | CLI | JSON default verdict `ALIGNED` → `DRIFT` | **killed** (2 fails) | aligned-state JSON rc + verdict fail |
| M8a | CLI | revert's instance-restore block never runs | **killed** (1 fail) | "revert restored instance 262144" fails |
| M8b | CLI | `revert --to shipped` restores the pristine baseline instead | **killed** (6 fails) | wrong-baseline restore caught by ratio + instance assertions |
| M9 | CLI | apply's pre-write backups of patch + instance removed | **survived** | no assertion anywhere checks that backups exist |
| M10 | CLI | `apply_kv_mode` else-branch *writes* the unverified token | **survived** | the else branch is never reached: every UI-set-KV profile in the tree is refused earlier |
| M11 | CLI | automatic pristine-baseline capture on first apply removed | **survived** | nothing in the suite reads `baseline/pristine` (revert is invoked with `--to shipped`) |
| M12 | lib | `is_dropdown_value`: unknown values accepted | **survived** | every profile uses a valid dropdown value; the validation is never exercised |
| M13 | CLI | gate room leg `ROOM >= PF_MINSUM` → always true | **survived** | bad-margin still refused via the margin leg; mirror image of M1 |
| M14 | CLI | `believed` hardcoded `262144` (session-log read removed) | **survived** | the session-log fixture always says 262144 and is never mutated; indistinguishable from a real read (suspect c) |
| M15 | CLI | ratio-mismatch drift check removed (both branches) | **survived** | no tested state ever has patch ratio ≠ profile ratio at status time |

Shape, not grade: the killed mutants cluster exactly where the suite has positive assertions on computed values (trigger math, instance contents, revert outcomes, refusal rc). Every survivor is either a property with no assertion at all (M9–M12), a leg that is redundant in the only bad profile the suite has (M1, M13), a branch unreachable from the fixture set (M2b, M10), a fixture-constant read-back (M14), a check whose negative direction no state exercises (M15), or a guard the single-threaded test environment cannot trigger (M4a). Two survivors are equivalent mutants over the test tree — M2b and M4a — where no test could catch the defect without new fixtures or a concurrency harness; a survivor is a worklist entry, not a verdict of worthlessness.

## Phase 3 — sabotage verdicts per survivor

For each survivor the property was broken more directly where a direct break exists; the mutant itself is the most direct break for pure-removal properties (backups, capture, dropdown validation, unverified-KV write).

**M1 (margin leg) → sabotage S-M1: `gate_check` always returns 0 (refuse nothing).** Suite fails (6 assertions, first: "gate-failing profile refused rc=0 want=1"). Verdict: the gate-refusal property **is falsifiable**; what is not exercised is the margin leg *in isolation* — bad-margin fails both legs, so neither is individually proven. Strengthen with a margin-only violator fixture (worklist 1).

**M13 (room leg) → same sabotage S-M1.** Suite fails. Verdict: identical shape — gate refusal falsifiable, room leg unisolated. Strengthen with a room-only violator fixture (worklist 1).

**M2b (headroom leg) → no further sabotage needed.** The direct break of the *min* property is M2a (min→max), which was killed. The headroom branch specifically is unreachable from any current fixture (analytically verified: for all 7 profiles `int(W×ratio) < W−headroom`). Verdict: **equivalent mutant over the test tree**; the property "trigger = floor(min(W×ratio, W−headroom))" is half-proven. Strengthen with a binding-headroom fixture (worklist 2).

**M3/M3b (wall≠believed drift reason) → sabotage S-M3: all drift detection disabled.** Suite fails (3 assertions). Verdict: drift detection **is falsifiable as a whole**, and M3b shows the specific reason is pinned by its message text — but the *verdict* in the drift state is confounded (two reasons fire), and the JSON side only checks reasons-non-empty. A mutant that removed both the reason and its message while keeping the other reason would survive at verdict level. Strengthen with an isolated state (worklist 4).

**M4a (mtime guard) → the mutant is the direct sabotage.** Removing the guard is the most direct break of the property, and the suite passes. Verdict: **unguarded in the suite, and unguardable by construction** — the guard fires only on a concurrent instance-file edit, which a single-threaded fake tree never produces. Note the companion re-arm (M4b) *is* killed, so the race machinery is half-guarded. This is the one survivor where "fix the test" requires a harness change, not a new assertion; see worklist 11.

**M6b (fp16 refusal ordering) → the mutant is the direct sabotage** of "refusal precedes any write" for fp16, and the suite passed with the patch already written. The "refuses at all" half is guarded (M6a killed), and the analogous 512k diff is proven to bite by M6c. Verdict: **fp16 refusal's write-absence is unguarded**; mirror the 512k diff into the fp16 case (worklist 3).

**M9 (backups) → the mutant is the direct sabotage.** Suite passes with no backup taken. Verdict: **unguarded property** — and note no test ever claimed it either, so this is a coverage gap, not a decoration. Backups are a core safety claim of the tool (the whole revert story rests on them); add the assertion (worklist 7).

**M10 (unverified KV write) → the mutant is the direct sabotage.** Suite passes with the else-branch writing `fp16`-class tokens to the instance file. Verdict: **unguarded property** — D4's "verify but never write" rule has no test, because no applied profile reaches the branch. Add a fixture that does (worklist 8).

**M11 (auto pristine capture) → the mutant is the direct sabotage.** Suite passes with no baseline captured on first apply. Verdict: **unguarded property** — revert's safety net is never checked. The explicit `snapshot` test (L282–285) covers the command, not the automatic capture. Add the assertion (worklist 9).

**M12 (dropdown validation) → the mutant is the direct sabotage.** Suite passes accepting `STRATA_CONTEXT=100000`. Verdict: **unguarded property** — every fixture uses a valid dropdown value. Add an invalid-value fixture (worklist 10).

**M14 (hardcoded believed) → the mutant is the direct sabotage.** Suite passes with the session-log read replaced by a constant, because the fixture's value equals the constant. Verdict: **fixture-constant read-back — the suite cannot distinguish computed from hardcoded for `believed`**. The `wall` field has this defense (models.json is mutated mid-suite and re-read); `believed` needs the same treatment (worklist 6).

**M15 (ratio drift check) → sabotage S-M15: invert the check so it fires when ratios *match*.** Suite fails (3 assertions, first: aligned-state `status --json rc=1 want=0`). Verdict: **one-sidedly falsifiable** — a false-positive ratio drift is caught, a false-negative (the check missing, M15) is not, because no tested state has a real mismatch. Add a state that does (worklist 5).

## Worklist — proposed strengthenings

Proposed only; the lead applies changes after review. Nothing here is a deletion — every current assertion earns its place once its gaps are paired.

1. **Two gate-leg isolation fixtures** (pairs with L278–279 "gate-failing profile refused" and L308 bad-margin `gate_ok`). Margin-only violator: `W=131072 ratio=0.75 headroom=32768 maxout=32768 margin=16384 minsum=16384` → trigger 98304, cap 131072, `margin_left=0 < 16384` fails the margin leg while `room=32768` passes. Room-only violator: `W=131072 ratio=0.9 headroom=4096 maxout=8192 margin=4096 minsum=16384` → trigger 117964, `room=13108 < 16384` fails the room leg while `margin_left=4916 >= 4096` passes. Why: M1 and M13 survive — bad-margin is redundant across both legs, so neither leg is individually exercised; a future edit that drops one leg ships green.
2. **Binding-headroom fixture** (pairs with L309 "list --json 256k trigger"). `W=131072 ratio=0.9 headroom=16384 maxout=4096 margin=8192 minsum=16384` → headroom leg binds: trigger = 114688 (= W−headroom) ≠ 117964 (= int W×ratio); assert `trigger == 114688` in list --json. Bonus: its `room == minsum` (16384) sits exactly on the `>=` boundary, exercising the boundary the gate message documents. Why: M2b survives; the headroom branch never binds in the current tree.
3. **fp16 refusal write-absence diff** (pairs with L207–208, mirroring the 512k case at L271–275). Copy the patch file before `apply kv-fp16`, diff after the refusal. Why: M6b survives — the suite passes with the patch written; M6c proves the 512k analogue of this diff bites, so the fp16 case is missing a check its sibling already has.
4. **Isolated drift state** (pairs with L211–212 and L239–242). After the models.json update at L246–253, set the session log's `contextWindow` to e.g. 196608, then `status 256k-corridor --json`: wall == PF_W == 262144, believed ≠ wall, so the *only* firing reason is wall≠believed. Assert rc 1, verdict DRIFT, and that a `drift_reasons` entry matches `DSH believes`. Why: M3b's verdict stayed 1 via the confounded second reason; today nothing pins the verdict (as opposed to the message) to this specific mismatch.
5. **Ratio-mismatch drift state** (pairs with L296–297). After `apply 128k-stable` (patch ratio 0.7; wall is already 262144 == PF_W and believed == wall at that point), run `status 256k-corridor --json` and assert verdict DRIFT with a `drift_reasons` entry containing `patch ratio`. Why: M15 survives — the check's false-negative direction is unguarded, while S-M15 shows its false-positive direction is caught.
6. **Session-log mutation for `believed`** (pairs with L241, mirroring the models.json mutation at L246–253). Mechanically this is worklist item 4's step: changing `contextWindow` mid-suite and re-asserting `believed` in JSON kills the hardcoded-constant variant. Why: M14 survives — a hardcoded `262144` is indistinguishable from a real log read.
7. **Backup assertion** (new, in section 5 full-apply). After the first full apply, assert `$ROOT/logs/backups/*/cordis.patch.yml` exists and equals the pre-apply patch content, and that the matching `instances/inst-1.json` backup exists. Why: M9 survives — apply writes the user's files with no backup and no test notices; the revert story depends on these copies.
8. **KV write-mode rule test** (new fixture + assertion, pairs with the KV section L199–208). A profile with `KV_MODE=fp8` at `W=131072` (not caught by the fp16 window rule), applied, then assert the instance args contain no `--kv` and the output carries the "set it in Strata" warning. Why: M10 survives — D4's "UI-set tokens are verified but never written" has no test; the branch that enforces it is never reached.
9. **Auto-pristine assertion** (new, in section 5). After the first apply, assert `$ROOT/baseline/pristine/cordis.patch.yml` and `.../instances/inst-1.json` exist and hold the *pre-apply* values (`--max-context 131072`, `--kv int8`). Why: M11 survives — nothing reads `baseline/pristine`, yet revert's whole fallback story rests on that capture.
10. **Dropdown-validation fixture** (new, pairs with the list section L158–162). A profile with `STRATA_CONTEXT=100000`; assert list shows REFUSED and apply exits non-zero. Why: M12 survives — the validation that protects users from typo'd windows is never exercised.
11. **mtime guard: document or hook, don't fake.** No assertion can catch M4a without producing a concurrent instance-file edit between capture and write. Options: (a) a background `touch` between apply start and the instance write — requires a test hook in the CLI and is racy; (b) leave the guard untested and record in RUNBOOK.md that it is verified manually (the original stale-mtime race it guards against was caught here in practice, per ARCHITECTURE §8). Recommendation: (b) now, (a) only if the CLI grows a test hook. Why: M4a survives as an equivalent-in-environment mutant; the honest fix is documentation, not a decorative test.
12. **Minor tightenings** (no mutant needed). L160: the pattern `256k-corridor` also matches REFUSED lines — tighten to exclude REFUSED, or rely on the JSON `gate_ok` (L309) which already carries the real check. L43: the pattern `gate` is nearly ubiquitous — use the full phrase `fails the corridor gate`. Dry-run section: add a positive presence assertion (`agrep "DRY RUN"` on the dry-run output) so the section proves the plan was produced, not just that nothing changed. L159: "list shows all three shipped profiles" checks only rc — the name overclaims; enumeration is covered by the L307 count, so consider renaming the assertion.

## What this audit does not say

It does not say the code is correct — a suite that kills every mutant still cannot prove the absence of defects no mutant reached. It does not call any survivor a worthless test: M2b and M4a are equivalent mutants over the current test tree, and the others are worklist entries with concrete, cheap fixes above. And the kill count is a shape, not a grade: the 8 Phase 2 kills sit exactly where the suite asserts computed values, and the 11 survivors decompose into four distinct, separately-fixable causes (no assertion, redundant legs, unreachable branches, constant read-backs).