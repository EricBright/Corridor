# Plan: model-capability misalignment check (wave 1, draft v4; adopted and shipped in commit 54049eb, 2027-01-01; retained as the planning record)

Supersedes the chat drafts v2 and v3. Incorporates the independent adversarial review of 2027-01-01 (MiMo, via the owner) and four read-only verifications run the same day: the session-log header carries no modality list; `patchReload` appears nowhere in the DSH install; the CLI's existing test seams (`CORRIDOR_MODELS_JSON`, patch-file path fact) exist; and the binding keys mismatch verbatim on the shipped config.

## 1. What the feature does and does not do

Does: compare what the engine reports about the loaded model's input modalities (live GET of `MODELS_URL`) against what the DSH route on disk declares for that same model (the `input:` list in the provider config), and surface any mismatch as a labeled, actionable warning in `status` output and in the GUI, plus a structured state in the status JSON.

Does not: change the exit code or the verdict; write any file; probe with an image; infer what the running harness holds beyond a labeled unknown; compare output modalities.

## 2. Legs, labels, honesty

Three legs, each labeled where it appears:

- **engine reports**: the live probe. One fetch, one parse, one bound entry (section 5).
- **on disk**: the route's `input:` list in the patch file, read whole from memory.
- **in effect**: not logged by DSH. Verified: the session-log `request/header` event carries only `model` and `provider` under `config`. Therefore this leg is reported as unknown, with a standing row stating that DSH loads route model config at start and that after editing the route the harness must be restarted (restarting Cherry Studio restarts DSH). The row never claims the harness holds the on-disk list, so a stale harness can never read as a match.

Match verdicts are scoped "disk versus engine" everywhere they appear, including the row text and the JSON state name.

## 3. Cases and severities

- **match**: state row, no warning.
- **declared narrower** (on-disk list a strict subset of reported, or the declaration absent because the plugin defaults to text-only): prominent. Rendered adjacent to the verdict, as a structured state plus the exact fix (which file, which key, which app to restart). The absent-declaration case is the most urgent of all: the user never declared anything and image attachments have been failing silently all along.
- **declared wider** (on-disk list promises a modality the engine does not report): its own severity label and predicted-failure wording (DSH accepts the attachment, the engine rejects it, and per INVARIANT.md error cascades against a rejecting engine are how the founding failure escalated), plus a RUNBOOK pointer.
- **unverifiable**, subclassed by cause: payload lacks the modality key (engine build predates it); endpoint unreachable or timed out (never double-reported: the wall already reports unreachable); auth failure; `MODELS_URL` not pointing at the engine. Each subclass names which side is unknown and why.

Severity never touches the exit code or the DRIFT verdict (contract, ARCHITECTURE section 5; the soft-warning precedent at status line 391).

## 4. Binding

The route is bound to the engine by normalized host:port (baseURL with a trailing `/v1` or `/v1/models` stripped) and model id (the facts `MODEL_ID` after its UUID prefix). Verbatim equality fails on the shipped config and must not be used: the route declares `qwen4-35b-a3b-gsq-rco-q4_k_s` while `facts/models.env` records `f98dc23d-…:qwen4-35b-a3b-gsq-rco-q4_k_s`, and the route's `baseURL` ends `/v1` while `MODELS_URL` ends `/v1/models`.

`status` gains a verbose flag (name open, section 14) that prints which route was bound and why. No separate probe command: the check lives inside status's existing fetch, so the two paths that both mean "what does the engine report" can never drift apart, and a silent-failure class of bug must run where users already look. An opt-in command run once during development and never again is a demo, not a guard.

## 5. Parsing and the dependency question

The models payload is parsed with python3, which is already a documented dependency of the CLI: `lib/corridor-common.sh` line 2 states the set as bash, grep, awk, sed, python3 (JSON only), and `status` already calls python3 for JSON work (warning and reason serialization at lines 380, 410, 411; instance flag checks at lines 232 and 256). No new language enters the pile; the parse stays inside the existing JSON-only role.

Alternatives considered and rejected: `jq` is present on this machine but absent from the documented dependency set, so adopting it would add a runtime dependency for no gain. Pure-bash array extraction fights compact-JSON object isolation and would recreate the fragility that `json_field`'s first-match limits already demonstrate.

One fetch, one parse, one bound entry: `context_length` and `input_modalities` come from the same object, so a model swap can never produce wall-from-one-model next to modalities-from-another in one row.

The declared side parses from a whole in-memory read (a concurrent edit cannot tear it). Any parse failure degrades the declared leg to labeled-unknown with the reason named; `status` never acquires a new failure path, because `status` is the command people run when things are already broken.

## 6. JSON contract additions

Additive only, per the contract rule: a new key `capability_state` (enum: `match`, `narrower`, `wider`, `unverifiable`) and `capability_warnings`, an array of objects with `class`, `severity`, `served`, `declared`, `action`. The existing `warnings` array stays an array of plain strings; no element type changes; no exit-code change. The state enum is computed by the CLI; the GUI displays and never recomputes (D1 forbids the GUI deriving narrower-versus-wider itself).

## 7. Facts and retirement

`facts/dsh-defaults.env` records the plugin default input modality (`text`) with a version-coupling comment (verified against DSH 0.4.0-rc.2; re-verify on any harness upgrade), so the plugin default is knowledge in the facts layer, not a code constant. `MODEL_INPUTS` is retired from all profiles: the engine endpoint is the single source, and a second hand-authored source of the same fact is the drift class this project exists to prevent.

## 8. Docs

RUNBOOK gains a capability section: each class, its exact fix, the restart procedure naming the exact application. README's status row gains the verbose flag. ARCHITECTURE gains a paragraph on the three legs and the honesty row.

## 9. GUI facade

The status page renders the capability row (engine reports versus on disk, plus the in-effect unknown row) and folds `capability_warnings` into the banner with severity styling. The GUI parses and displays; it computes nothing.

## 10. Tests

`test-corridor.sh` gains fixtures: the patch file in three states (present and matching, present and mismatching, absent) times the models payload in three states (with modalities, without, error body), through the existing `CORRIDOR_MODELS_JSON` hook and a patch-file path fact. Assertion counts grow from 106 via `gate.py accept-tests` with the reason recorded at commit. Shellcheck stays at the zero floor. The contract assertions (suite section 13) must still pass on the additive keys.

## 11. Failure-mode invariants

Torn reads: single payload, single parse (section 5). Report flapping: state is computed per fetch and displayed with the fetch age; no auto-resolved green the user did not cause. Input versus output: input compared to input only. Parse failure of an unowned YAML file must never read as "missing declaration"; missing declaration is its own case (narrower, plugin default). Warning fatigue is a design constraint: state plus exact action, only when actionable; a row that stays yellow for a state the user cannot act on is wallpaper, and habituation recreates the silence this feature exists to break.

## 12. Deferred, named, not built

Restart-pending inference (declaration content-hash versus harness process start): v1.1, with port-owner process identification degrading to unknown, because `apply` rewrites the same patch file and a naive mtime signal false-positives on Corridor's own runs. Behavioral image probe: out of scope (cost, hang risk, tokens); wording says "engine reports", never "serves". OS keyring transport (D10). Provider-scoped cap read (the 65536 soft warning).

## 13. Wave 1 work order

1. `lib/corridor-common.sh`: models parse helper (single parse, bound entry, array extraction inside the documented python3 JSON-only role) and binding normalization.
2. `strata-dsh-corridor.sh`: capability block in `status`; the cases and subclasses; prominent narrower warning adjacent to the verdict; wider warning with RUNBOOK pointer; additive JSON keys; degradation paths; verbose binding reasoning.
3. `facts/dsh-defaults.env`: plugin default with the version-coupling comment.
4. `docs/RUNBOOK.md`: capability section. README: status verbose flag row. `docs/ARCHITECTURE.md`: three-legs paragraph.
5. `gui/src/pages/status.rs`: capability row and banner folding (facade only).
6. `test-corridor.sh`: fixtures and assertions (accept-tests reason recorded).
7. Gates: fast tier per batch; full tier once at the wave's end; `verify` rc=0. Then commit, push, rebuilt and verified triple, install over the owner's AppImages copy.

## 14. Open items for discussion

1. Confirm the python3 parse inside the existing documented dependency set is acceptable (this plan's position: yes, no new language enters the pile).
2. Verbose flag name: `--show-binding` versus `--verbose`.
3. Exact wording of the standing in-effect row.
4. Severity class names in JSON: `narrower` / `wider` / `unverifiable`, or `declared-narrower` and so on.
5. Whether the narrower warning appears in the GUI banner, the status row, or both.
6. RUNBOOK section placement, and whether README's command table needs a new row.
