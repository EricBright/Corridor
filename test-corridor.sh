#!/usr/bin/env bash
# test-corridor.sh — exercises strata-dsh-corridor.sh against a FAKE tree.
#
# It never touches the real ~/.dsh, ~/.strata, or the real repo baseline/. Everything is redirected via CORRIDOR_* env overrides, then the safety-critical behaviours are asserted:
#
#   1. list shows every profile with its gate verdict
#   2. --dry-run writes nothing and prints its plan
#   3. apply writes the managed compaction block (idempotently)
#   4. apply --verify-only leaves Strata files untouched
#   5. apply edits the instance file's --max-context
#   6. status reports DRIFT when wall != believed window, ALIGNED when equal
#   7. revert restores the shipped block and the baseline instance value
#   8. experimental profiles are refused without --i-know-risks
#   9. a profile that fails the corridor gate is refused, not written
#  10. snapshot captures a baseline; watch exits cleanly
#  11. --json output is valid JSON with the documented schema (GUI contract)
#  12. each corridor-gate leg refuses on its own (margin, room, dropdown)
#  13. the headroom leg of the trigger formula actually binds
#  14. UI-set KV tokens (fp8) are verified and warned about, never written
#  15. apply backs up the pre-write state and captures the pristine baseline
#  16. refusals (fp16 at >=256K) write nothing
#  17. drift reasons are asserted in isolation (believed-window, patch ratio)
#
# Strengthened 2026-12-30 per docs/FALSIFIABILITY.md (Phase B.0 worklist): the fixtures and assertions below were added so every mutant that survived the audit is now killed by something specific.

set -uo pipefail

HERE="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
SCRIPT="$HERE/strata-dsh-corridor.sh"

ROOT=$(mktemp -d)
trap 'rm -rf "$ROOT"' EXIT

# ---------------------------------------------------------------- fake tree
mkdir -p "$ROOT/dsh/profiles/web" "$ROOT/strata/native-instances" \
         "$ROOT/install" "$ROOT/sessions/ws/sess1" "$ROOT/profiles" \
         "$ROOT/baseline" "$ROOT/logs" "$ROOT/back"

# the shipped profiles live in the repo; copy them into the fake profile dir so the test tree is hermetic and matches how a user's profiles/ dir looks
cp "$HERE/profiles/"*.env "$ROOT/profiles/"

cat > "$ROOT/dsh/profiles/web/cordis.patch.yml" <<'EOF'
- id: ui-chat
  name: "@deepseek-ai/dsh-client-ui-chat"
  config:
    transcriptView: standard
EOF

cat > "$ROOT/strata/native-instances/inst-1.json" <<'EOF'
{"exe": "component:strata-q4-lite",
 "args": ["--serve", "--prefill", "4096", "--max-context", "131072", "--kv", "int8"],
 "cwd": "/somewhere", "model_name": "qwen4-35b-a3b-gsq-rco-q4_k_s", "port": 18500}
EOF

cat > "$ROOT/models.json" <<'EOF'
{"object": "list", "data": [{"id": "f98dc23d-a975-4aa7-8536-baebdd8fbd08:qwen4-35b-a3b-gsq-rco-q4_k_s",
  "object": "model", "context_length": 131072,
  "meta": {"instanceId": "inst-1", "n_ctx": 131072}}]}
EOF

cat > "$ROOT/sessions/ws/sess1/session.v4.jsonl.zstd" <<'EOF'
{"type": "request/header", "seq": 17, "data": {"header": {"config": {"provider": "cherry-studio-codemate-gateway", "model": "f98dc23d-a975-4aa7-8536-baebdd8fbd08:qwen4-35b-a3b-gsq-rco-q4_k_s", "maxTokens": 32768}}}}
{"type": "request/context", "seq": 18, "data": {"provider": "cherry-studio-codemate-gateway", "model": "f98dc23d-a975-4aa7-8536-baebdd8fbd08:qwen4-35b-a3b-gsq-rco-q4_k_s", "contextWindow": 262144}}
EOF

cat > "$ROOT/install/strata-qwen4-35b-a3b-gsq-rco-q4_k_s.log" <<'EOF'
[strata] 2026-12-30 01:28:56 engine started: --serve --max-context 262144
strata start warning: only 928 of 10240 expert slots resident (< 1000); decode will be heavily PCIe/CPU bound (consider lowering --max-context)
EOF

cat > "$ROOT/profiles/kv-int8.env" <<'EOF'
NAME=kv-int8
PROVIDER=p
MODEL_ID=prov:qwen4-35b-a3b-gsq-rco-q4_k_s
STRATA_CONTEXT=262144
DSH_CONTEXT_WINDOW=262144
COMPACTION_RATIO=0.75
COMPACTION_HEADROOM=32768
MAX_OUTPUT_TOKENS=32768
MARGIN_FLOOR=16384
KV_MODE=int8
EOF

# Ratio 0.8 (not 0.75) so kv-fp16's rendered managed block is byte-different from every other fixture block: a refusal that writes anything must then change the patch content, which is what the write-absence diff below checks. The fp16 rule keys on KV_MODE + window only, and the gate still passes at ratio 0.8 (trigger 209715, margin_left 19661 >= 16384).
cat > "$ROOT/profiles/kv-fp16.env" <<'EOF'
NAME=kv-fp16
PROVIDER=p
MODEL_ID=prov:qwen4-35b-a3b-gsq-rco-q4_k_s
STRATA_CONTEXT=262144
DSH_CONTEXT_WINDOW=262144
COMPACTION_RATIO=0.8
COMPACTION_HEADROOM=32768
MAX_OUTPUT_TOKENS=32768
MARGIN_FLOOR=16384
KV_MODE=fp16
EOF

# KV fixture: fp8 is a UI-set token — apply must verify and warn, never write. Same window/ratio as 256k-corridor so the patch ratio stays 0.75 downstream.
cat > "$ROOT/profiles/kv-fp8.env" <<'EOF'
NAME=kv-fp8
PROVIDER=p
MODEL_ID=prov:qwen4-35b-a3b-gsq-rco-q4_k_s
STRATA_CONTEXT=262144
DSH_CONTEXT_WINDOW=262144
COMPACTION_RATIO=0.75
COMPACTION_HEADROOM=32768
MAX_OUTPUT_TOKENS=32768
MARGIN_FLOOR=16384
MIN_SUMMARY_TOKENS=16384
KV_MODE=fp8
EOF

cat > "$ROOT/profiles/bad-margin.env" <<'EOF'
NAME=bad-margin
PROVIDER=p
MODEL_ID=prov:qwen4-35b-a3b-gsq-rco-q4_k_s
STRATA_CONTEXT=131072
DSH_CONTEXT_WINDOW=131072
COMPACTION_RATIO=0.9
COMPACTION_HEADROOM=4096
MAX_OUTPUT_TOKENS=32768
MARGIN_FLOOR=16384
EOF

# Gate fixture: fails ONLY the margin leg. trigger 98304 + output 32768 + margin 16384 = 147456 > window 131072 (margin_left 0 < 16384), while the room leg passes (room 32768 >= minsum 16384). bad-margin fails both legs, so neither was exercised in isolation before this fixture existed.
cat > "$ROOT/profiles/gate-margin.env" <<'EOF'
NAME=gate-margin
PROVIDER=p
MODEL_ID=prov:qwen4-35b-a3b-gsq-rco-q4_k_s
STRATA_CONTEXT=131072
DSH_CONTEXT_WINDOW=131072
COMPACTION_RATIO=0.75
COMPACTION_HEADROOM=32768
MAX_OUTPUT_TOKENS=32768
MARGIN_FLOOR=16384
MIN_SUMMARY_TOKENS=16384
EOF

# Gate fixture: fails ONLY the room leg. trigger 117964 → room 13108 < minsum 16384, while the margin leg passes (margin_left 4916 >= 4096).
cat > "$ROOT/profiles/gate-room.env" <<'EOF'
NAME=gate-room
PROVIDER=p
MODEL_ID=prov:qwen4-35b-a3b-gsq-rco-q4_k_s
STRATA_CONTEXT=131072
DSH_CONTEXT_WINDOW=131072
COMPACTION_RATIO=0.9
COMPACTION_HEADROOM=4096
MAX_OUTPUT_TOKENS=8192
MARGIN_FLOOR=4096
MIN_SUMMARY_TOKENS=16384
EOF

# Gate fixture: PASSES, and the headroom leg of the trigger formula binds: trigger = 114688 (= W - headroom), NOT the ratio-leg value 117964. The room sits exactly on the minsum boundary (16384 >= 16384). Every other profile in the tree has W*ratio < W-headroom, so the headroom branch never ran.
cat > "$ROOT/profiles/bind-headroom.env" <<'EOF'
NAME=bind-headroom
PROVIDER=p
MODEL_ID=prov:qwen4-35b-a3b-gsq-rco-q4_k_s
STRATA_CONTEXT=131072
DSH_CONTEXT_WINDOW=131072
COMPACTION_RATIO=0.9
COMPACTION_HEADROOM=16384
MAX_OUTPUT_TOKENS=4096
MARGIN_FLOOR=8192
MIN_SUMMARY_TOKENS=16384
EOF

# Gate fixture: STRATA_CONTEXT is not one of Strata's dropdown values. Every other leg would pass (trigger 67232 + output 8192 + margin 8192 <= 100000, room 32768 >= 8192) — only the dropdown check can refuse this one.
cat > "$ROOT/profiles/bad-window.env" <<'EOF'
NAME=bad-window
PROVIDER=p
MODEL_ID=prov:qwen4-35b-a3b-gsq-rco-q4_k_s
STRATA_CONTEXT=100000
DSH_CONTEXT_WINDOW=100000
COMPACTION_RATIO=0.75
COMPACTION_HEADROOM=32768
MAX_OUTPUT_TOKENS=8192
MARGIN_FLOOR=8192
MIN_SUMMARY_TOKENS=8192
EOF

export CORRIDOR_DSH_HOME="$ROOT/dsh"
export CORRIDOR_PATCH_FILE="$ROOT/dsh/profiles/web/cordis.patch.yml"
export CORRIDOR_STRATA_DATA="$ROOT/strata"
export CORRIDOR_INSTANCES_DIR="$ROOT/strata/native-instances"
export CORRIDOR_STRATA_INSTALL="$ROOT/install"
export CORRIDOR_MODELS_JSON="$ROOT/models.json"
export CORRIDOR_SESSION_LOG="$ROOT/sessions/ws/sess1/session.v4.jsonl.zstd"
export CORRIDOR_ENGINE_LOG="$ROOT/install/strata-qwen4-35b-a3b-gsq-rco-q4_k_s.log"
export CORRIDOR_PROFILES_DIR="$ROOT/profiles"
export CORRIDOR_BASELINE_DIR="$ROOT/baseline"
export CORRIDOR_LOG_DIR="$ROOT/logs"
export CORRIDOR_POLL_SECS=2
export CORRIDOR_NO_GIT=1
# Hermeticity: pin the user-overrides layer at a nonexistent path so a real ~/.config/strata-dsh-corridor/user-overrides.env on the host can never leak into the suite. Section 12 points it at deliberate fixtures per-test.
export CORRIDOR_USER_OVERRIDES="$ROOT/no-such-user-overrides.env"

# ---------------------------------------------------------------- harness
pass=0; fail=0; OUT="$ROOT/out.txt"

ok()  { pass=$((pass + 1)); printf '  ok    %s\n' "$1"; }
bad() { fail=$((fail + 1)); printf '  FAIL  %s\n' "$1"; }

run() { bash "$SCRIPT" "$@" > "$OUT" 2>&1; }

t() { # t <desc> <expected rc> <args...>
  local desc="$1" want="$2"; shift 2
  run "$@"
  local rc=$?
  if (( rc == want )); then
    ok "$desc"
  else
    bad "$desc (rc=$rc want=$want)"
    tail -8 "$OUT" | sed 's/^/        /'
  fi
}

agrep() { # agrep <desc> <pattern> <file>
  local desc="$1" pat="$2" f="$3"
  if grep -q "$pat" "$f"; then
    ok "$desc"
  else
    bad "$desc (pattern absent: $pat)"
  fi
}

ngrep() { # ngrep <desc> <pattern> <file>
  local desc="$1" pat="$2" f="$3"
  if grep -q "$pat" "$f"; then
    bad "$desc (pattern present: $pat)"
  else
    ok "$desc"
  fi
}

val() { python3 -c "import json,sys; d=json.load(open(sys.argv[1])); a=d['args']; print(a[a.index('--max-context')+1])" "$1"; }

printf '%s\n' "test-corridor.sh — fake tree at $ROOT"
printf '%s\n' ""

# ---------------------------------------------------------------- 1. list
t "list exits 0" 0 list
if grep -q "256k-corridor" "$OUT" && ! grep -q "256k-corridor.*REFUSED" "$OUT"; then
  ok "list reports 256k-corridor gate ok"
else
  bad "list reports 256k-corridor gate ok"
fi
if grep -q "bad-window.*REFUSED" "$OUT"; then
  ok "list refuses bad-window (invalid dropdown value)"
else
  bad "list refuses bad-window (invalid dropdown value)"
fi
agrep "list shows quality notes" "quality:" "$OUT"
agrep "list shows compaction cadence" "cadence:" "$OUT"

# ---------------------------------------------------------------- 2. dry-run
cp "$ROOT/dsh/profiles/web/cordis.patch.yml" "$ROOT/back/patch.orig"
cp "$ROOT/strata/native-instances/inst-1.json" "$ROOT/back/inst.orig"
t "apply --dry-run succeeds" 0 apply 256k-corridor --dry-run --skip-poll
agrep "dry run prints its plan" "DRY RUN" "$OUT"
if diff -q "$ROOT/back/patch.orig" "$ROOT/dsh/profiles/web/cordis.patch.yml" >/dev/null; then
  ok "dry-run left patch untouched"
else
  bad "dry-run modified patch"
fi
if diff -q "$ROOT/back/inst.orig" "$ROOT/strata/native-instances/inst-1.json" >/dev/null; then
  ok "dry-run left instance untouched"
else
  bad "dry-run modified instance"
fi

# ---------------------------------------------------------------- 3/4. verify-only apply
t "apply --verify-only succeeds" 0 apply 256k-corridor --verify-only --skip-poll
agrep "managed block written with ratio 0.75" "thresholdRatio: 0.75" "$ROOT/dsh/profiles/web/cordis.patch.yml"
agrep "managed block keeps retainTail" "retainTail: true" "$ROOT/dsh/profiles/web/cordis.patch.yml"
agrep "user's original patch entry survived" "ui-chat" "$ROOT/dsh/profiles/web/cordis.patch.yml"
if diff -q "$ROOT/back/inst.orig" "$ROOT/strata/native-instances/inst-1.json" >/dev/null; then
  ok "--verify-only left instance untouched"
else
  bad "--verify-only modified instance"
fi

# ---------------------------------------------------------------- 5. full apply
# sleep so the instance write lands in a different second than the tree's creation write: the stale-mtime race (our own edit write moving the mtime before the KV write re-checks it) is otherwise timing-dependent.
sleep 1
t "apply (full) succeeds" 0 apply 256k-corridor --skip-poll
if [[ "$(val "$ROOT/strata/native-instances/inst-1.json")" == "262144" ]]; then
  ok "instance --max-context now 262144"
else
  bad "instance --max-context = $(val "$ROOT/strata/native-instances/inst-1.json")"
fi
# the backup must hold the PRE-write state: instance still at its original 131072
bdir=$(find "$ROOT/logs/backups" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | head -1)
if [[ -n "$bdir" && -f "$bdir/cordis.patch.yml" && -f "$bdir/instances/inst-1.json" ]] \
   && [[ "$(val "$bdir/instances/inst-1.json")" == "131072" ]]; then
  ok "apply backed up the pre-write patch + instance (131072) first"
else
  bad "apply did not back up the pre-write patch + instance (131072)"
fi
# first apply must also capture the pristine baseline (revert's safety net)
if [[ -f "$ROOT/baseline/pristine/cordis.patch.yml" && -f "$ROOT/baseline/pristine/instances/inst-1.json" ]] \
   && [[ "$(val "$ROOT/baseline/pristine/instances/inst-1.json")" == "131072" ]]; then
  ok "first apply captured the pristine baseline (instance 131072)"
else
  bad "first apply did not capture a pristine baseline"
fi
# idempotency: apply twice, block must appear exactly once
run apply 256k-corridor --skip-poll
n=$(grep -c "strata-dsh-corridor:managed begin" "$ROOT/dsh/profiles/web/cordis.patch.yml")
if (( n == 1 )); then
  ok "managed block idempotent (one copy)"
else
  bad "managed block appears $n times"
fi

# ---------------------------------------------------------------- 5b. KV mode
ngrep "automatic profile omits the --kv flag" '[-][-]kv' "$ROOT/strata/native-instances/inst-1.json"
run status
agrep "status reports context memory line" "context memory" "$OUT"
# same race guarantee for the KV re-add path
sleep 1
t "apply kv-int8 writes the verified token" 0 apply kv-int8 --skip-poll
agrep "instance now carries --kv int8" '"--kv", "int8"' "$ROOT/strata/native-instances/inst-1.json"
# D4 rule: fp8 is a UI-set token — apply verifies and warns, never writes it
t "apply kv-fp8 succeeds (warns, writes no KV)" 0 apply kv-fp8 --skip-poll
agrep "instance keeps --kv int8 (fp8 not written)" '"--kv", "int8"' "$ROOT/strata/native-instances/inst-1.json"
agrep "unverified KV token warned" "no token verified" "$OUT"
# refusal must also write nothing (the 512k case below diffs its patch too)
cp "$ROOT/dsh/profiles/web/cordis.patch.yml" "$ROOT/back/patch.pre-fp16"
t "fp16 KV at 256K refused without --i-know-risks" 1 apply kv-fp16 --skip-poll
agrep "refusal explains the memory doubling" "doubles cache memory" "$OUT"
if diff -q "$ROOT/back/patch.pre-fp16" "$ROOT/dsh/profiles/web/cordis.patch.yml" >/dev/null; then
  ok "fp16 refusal wrote nothing"
else
  bad "fp16 refusal modified patch"
fi

# ---------------------------------------------------------------- 6. status drift / aligned
t "status reports DRIFT while wall (131072) != believed (262144)" 1 status 256k-corridor
agrep "drift names both numbers" "2:1 fill signature" "$OUT"

# ---------------------------------------------------------------- 6b. JSON contract (drift state)
runj() { bash "$SCRIPT" "$@" > "$OUT" 2>"$ROOT/err.txt"; }
jget() { # jget <python-expr over d> → prints value from $OUT
  python3 -c "
import json,sys
d=json.load(open(sys.argv[1]))
print($1)
" "$OUT"
}
jchk() { # jchk <desc> <expr> <expected>
  local got; got=$(jget "$2" 2>/dev/null)
  if [[ "$got" == "$3" ]]; then
    ok "$1"
  else
    bad "$1 (got=$got want=$3)"
  fi
}
runj status 256k-corridor --json
rc=$?
if (( rc == 1 )); then
  ok "status --json exits 1 on DRIFT"
else
  bad "status --json rc=$rc want=1"
fi
if python3 -m json.tool "$OUT" >/dev/null 2>&1; then
  ok "status --json is valid JSON (stdout only)"
else
  bad "status --json is not valid JSON"
fi
jchk "status --json schema"        "d['schema']"                    "corridor-status/v1"
jchk "status --json verdict DRIFT" "d['verdict']"                   "DRIFT"
jchk "status --json wall number"   "d['wall']"                      "131072"
jchk "status --json believed"      "d['believed']"                  "262144"
jchk "status --json drift reasons non-empty" "len(d['drift_reasons']) > 0" "True"
jchk "status --json profile gate_ok"  "d['profile']['gate_ok']"     "True"
jchk "status --json profile trigger"  "d['profile']['trigger']"     "196608"

python3 - "$ROOT/models.json" <<'PY'
import json, sys
p = sys.argv[1]
d = json.load(open(p))
d["data"][0]["context_length"] = 262144
d["data"][0]["meta"]["n_ctx"] = 262144
json.dump(d, open(p, "w"))
PY
t "status reports ALIGNED once wall matches" 0 status 256k-corridor
agrep "aligned verdict shown" "ALIGNED" "$OUT"
run status 256k-corridor
agrep "status shows KV quality line" "KV quality" "$OUT"

# ---------------------------------------------------------------- 6c. isolated drift reasons
# Isolated drift state: wall == profile window == 262144, but DSH's last logged request believes 196608. Only the wall!=believed reason can fire, which pins the verdict (not just the message) to that mismatch — and proves `believed` is read from the session log rather than hardcoded.
python3 - "$ROOT/sessions/ws/sess1/session.v4.jsonl.zstd" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
open(p, "w").write(s.replace('"contextWindow": 262144', '"contextWindow": 196608'))
PY
runj status 256k-corridor --json
rc=$?
if (( rc == 1 )); then
  ok "isolated wall!=believed drift: status --json exits 1"
else
  bad "isolated wall!=believed drift: status --json rc=$rc want=1"
fi
jchk "isolated drift verdict"                "d['verdict']"                                            "DRIFT"
jchk "isolated drift believed read from log" "d['believed']"                                           "196608"
jchk "isolated drift reason names the believed window" "any('DSH believes' in r for r in d['drift_reasons'])" "True"
jchk "isolated drift has exactly one reason" "len(d['drift_reasons'])"                                 "1"
# restore the log so the aligned-state contract tests below still hold
python3 - "$ROOT/sessions/ws/sess1/session.v4.jsonl.zstd" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
open(p, "w").write(s.replace('"contextWindow": 196608', '"contextWindow": 262144'))
PY

# ---------------------------------------------------------------- 7. revert
run apply 128k-stable --skip-poll
if [[ "$(val "$ROOT/strata/native-instances/inst-1.json")" == "131072" ]]; then
  ok "128k-stable apply set 131072"
else
  bad "128k-stable apply did not set 131072"
fi
# Ratio-mismatch state: the patch now carries 128k-stable's 0.7 while the profile asks for 0.75; wall and believed agree at 262144, so the ratio reason is the ONLY one that can fire.
runj status 256k-corridor --json
rc=$?
if (( rc == 1 )); then
  ok "ratio mismatch: status --json exits 1"
else
  bad "ratio mismatch: status --json rc=$rc want=1"
fi
jchk "ratio mismatch verdict"                   "d['verdict']"                                            "DRIFT"
jchk "ratio mismatch reason names the patch ratio" "any('patch ratio' in r for r in d['drift_reasons'])"  "True"
jchk "ratio mismatch has exactly one reason"    "len(d['drift_reasons'])"                                 "1"
t "revert to shipped succeeds" 0 revert --to shipped --skip-poll
agrep "revert restored shipped ratio 0.75" "thresholdRatio: 0.75" "$ROOT/dsh/profiles/web/cordis.patch.yml"
if [[ "$(val "$ROOT/strata/native-instances/inst-1.json")" == "262144" ]]; then
  ok "revert restored instance 262144"
else
  bad "revert left instance at $(val "$ROOT/strata/native-instances/inst-1.json")"
fi

# ---------------------------------------------------------------- 8. experimental gate
cp "$ROOT/dsh/profiles/web/cordis.patch.yml" "$ROOT/back/patch.pre512"
t "experimental profile refused without --i-know-risks" 1 apply 512k-experimental --skip-poll
if diff -q "$ROOT/back/patch.pre512" "$ROOT/dsh/profiles/web/cordis.patch.yml" >/dev/null; then
  ok "refusal wrote nothing"
else
  bad "refusal modified patch"
fi

# ---------------------------------------------------------------- 9. bad profiles
t "gate-failing profile refused" 1 apply bad-margin --skip-poll
agrep "refusal explains the gate" "fails the corridor gate" "$OUT"

# each gate leg must refuse on its own (bad-margin fails two legs at once, so it could never tell us WHICH leg is load-bearing)
t "margin-leg violator refused" 1 apply gate-margin --skip-poll
agrep "refusal names the margin leg" "exceeds window" "$OUT"
t "room-leg violator refused" 1 apply gate-room --skip-poll
agrep "refusal names the room leg" "minSummaryTokens" "$OUT"
t "invalid dropdown value refused" 1 apply bad-window --skip-poll
agrep "refusal names the dropdown rule" "dropdown" "$OUT"

# ---------------------------------------------------------------- 10. snapshot + watch
t "snapshot captures baseline" 0 snapshot testtag
if [[ -f "$ROOT/baseline/testtag/cordis.patch.yml" ]]; then
  ok "baseline file captured"
else
  bad "baseline file missing"
fi
t "watch exits cleanly with no events" 0 watch 1

# ---------------------------------------------------------------- 11. JSON contract (aligned state, list)
runj status 256k-corridor --json
rc=$?
if (( rc == 0 )); then
  ok "status --json exits 0 on ALIGNED"
else
  bad "status --json rc=$rc want=0"
fi
jchk "status --json schema (aligned)" "d['schema']"                    "corridor-status/v1"
jchk "status --json verdict ALIGNED"  "d['verdict']"                   "ALIGNED"
jchk "status --json wall"             "d['wall']"                      "262144"
jchk "status --json ratio_patch"      "d['ratio_patch']"               "0.75"
jchk "status --json no drift reasons" "len(d['drift_reasons'])"        "0"
jchk "status --json profile window"   "d['profile']['window']"         "262144"
jchk "status --json profile cadence"  "d['profile']['cadence']"        "156K"
runj status --json
jchk "status --json without profile is null" "d['profile'] is None"    "True"
runj list --json
if python3 -m json.tool "$OUT" >/dev/null 2>&1; then
  ok "list --json is valid JSON"
else
  bad "list --json is not valid JSON"
fi
jchk "list --json schema"             "d['schema']"                    "corridor-list/v1"
jchk "list --json profile count"      "len(d['profiles'])"             "11"
jchk "list --json bad-margin refused" "[p['gate_ok'] for p in d['profiles'] if p['name']=='bad-margin'][0]" "False"
jchk "list --json gate-margin refused" "[p['gate_ok'] for p in d['profiles'] if p['name']=='gate-margin'][0]" "False"
jchk "list --json gate-room refused"  "[p['gate_ok'] for p in d['profiles'] if p['name']=='gate-room'][0]" "False"
jchk "list --json bad-window refused" "[p['gate_ok'] for p in d['profiles'] if p['name']=='bad-window'][0]" "False"
jchk "list --json 256k trigger"       "[p['trigger'] for p in d['profiles'] if p['name']=='256k-corridor'][0]" "196608"
jchk "list --json bind-headroom trigger (headroom leg binds)" "[p['trigger'] for p in d['profiles'] if p['name']=='bind-headroom'][0]" "114688"
jchk "list --json quality text present" "len([p for p in d['profiles'] if p.get('quality')]) > 0" "True"

# ---------------------------------------------------------------- 12. config layers + #2090 classification
# The chain is facts (repo defaults) → user overrides (~/.config/...) → CORRIDOR_* env. Default runs above all pin CORRIDOR_USER_OVERRIDES at a nonexistent path, so these tests exercise each layer deliberately instead of by accident.

# 12a. Missing facts layer: clear refusal, never a guess.
mkdir -p "$ROOT/no-facts"
if CORRIDOR_FACTS_DIR="$ROOT/no-facts" bash "$SCRIPT" list > "$OUT" 2>&1; then
  bad "missing facts layer refuses (rc=0 want nonzero)"
else
  ok "missing facts layer refuses"
fi
agrep "missing facts names the layer" "facts layer" "$OUT"

# 12b. User overrides beat facts: the overrides file rewrites a KV quality text.
printf "KV_QUALITY_AUTOMATIC='OVERRIDDEN-TEXT'\n" > "$ROOT/overrides.env"
if CORRIDOR_USER_OVERRIDES="$ROOT/overrides.env" bash "$SCRIPT" status 256k-corridor --json > "$OUT" 2>&1; then
  ok "user-overrides status run exits 0"
else
  bad "user-overrides status run failed"
fi
jchk "user overrides beat facts (kv_quality)" "d['kv_quality']" "OVERRIDDEN-TEXT"

# 12c. Env beats user overrides: the overrides file points DSH_HOME at a bogus tree; CORRIDOR_DSH_HOME must win. CORRIDOR_PATCH_FILE is unset inside the subshell so the patch location derives from DSH_HOME — the observable consequence. If the overrides file leaked past the env layer, the patch file would be missing and the verdict would DRIFT.
printf 'DSH_HOME="%s/bogus-dsh"\n' "$ROOT" > "$ROOT/overrides2.env"
out12c=$( unset CORRIDOR_PATCH_FILE
          CORRIDOR_USER_OVERRIDES="$ROOT/overrides2.env" bash "$SCRIPT" status 256k-corridor --json 2>/dev/null )
rc12c=$?
if (( rc12c == 0 )) && [[ "$out12c" == *'"verdict":"ALIGNED"'* ]]; then
  ok "env beats user overrides (CORRIDOR_DSH_HOME wins over overrides DSH_HOME)"
else
  bad "env beats user overrides (rc=$rc12c — overrides file leaked past the env layer?)"
fi

# 12d. Dropdown values come from facts: mutate a copy of the facts (drop 262144 and above); 256k-corridor must then fail the gate. Kills a hardcoded dropdown. GNU cp -r onto a nonexistent destination copies the directory itself, which is what the test needs; a different semantic would fail the jchk assertions below loudly, never silently.
# shellcheck disable=SC2336
cp -r "$HERE/facts" "$ROOT/facts-mutated"
sed -i "s/^STRATA_DROPDOWN_VALUES=.*/STRATA_DROPDOWN_VALUES='8192 32768 65536 131072'/" "$ROOT/facts-mutated/environment.env"
# stderr goes to err.txt, not $OUT: cmd_list prints gate refusals via c_err even in JSON mode, and the JSON contract is stdout-only (same split runj uses).
CORRIDOR_FACTS_DIR="$ROOT/facts-mutated" bash "$SCRIPT" list --json > "$OUT" 2>"$ROOT/err.txt"
jchk "dropdown values come from facts (mutated facts refuse 262144)" \
  "[p['gate_ok'] for p in d['profiles'] if p['name']=='256k-corridor'][0]" "False"

# 12e. Default classification: the untouched fake log's expert-slots line is neither fatal nor an adaptation note — it lands in "other", not blessed away.
bash "$SCRIPT" status 256k-corridor --json > "$OUT" 2>&1
jchk "default classes: expert-slots line is other" "d['engine_warning_classes']['other']" "1"
jchk "default classes: nothing fatal"              "d['engine_warning_classes']['fatal']" "0"

# 12f. #2090 classification: with a fatal and an informational line in the log window, the class counts split them; the human branch flags the fatal.
elog="$ROOT/install/strata-qwen4-35b-a3b-gsq-rco-q4_k_s.log"
cp "$elog" "$elog.bak"
cat >> "$elog" <<'EOF'
strata serve: the loan for a chunk of 4096 tokens (988 slots) is larger than the auto chunk's (834 slots): starting it earlier (#2090)
strata serve: prefill failed: no chunk of this request fits the slots that can be lent (#2090)
EOF
bash "$SCRIPT" status 256k-corridor --json > "$OUT" 2>&1
jchk "engine_warning_classes: fatal counted"   "d['engine_warning_classes']['fatal']"         "1"
jchk "engine_warning_classes: informational"   "d['engine_warning_classes']['informational']" "1"
jchk "engine_warning_classes: other"           "d['engine_warning_classes']['other']"         "1"
bash "$SCRIPT" status 256k-corridor > "$OUT" 2>&1
agrep "human status flags the fatal #2090" "FATAL #2090" "$OUT"

# 12g. Classification signatures come from facts: with SIGNATURE_2090_INFO neutered in the mutated facts, the informational line falls into "other".
sed -i "s/^SIGNATURE_2090_INFO=.*/SIGNATURE_2090_INFO='nomatch-signature'/" "$ROOT/facts-mutated/environment.env"
CORRIDOR_FACTS_DIR="$ROOT/facts-mutated" bash "$SCRIPT" status 256k-corridor --json > "$OUT" 2>&1
jchk "classification signatures come from facts (info neutered)" "d['engine_warning_classes']['informational']" "0"
jchk "neutered INFO signature moves the line to other"           "d['engine_warning_classes']['other']"          "2"
cp "$elog.bak" "$elog" && rm "$elog.bak"

# ---------------------------------------------------------------- 13. contract: additive-only key sets
# The --json contract is additive-only: every documented key must stay present (a removal or rename fails these subset assertions), while new keys may be added freely. This is the machine-checked form of the rule ARCHITECTURE §7 records; the golden outputs (.golden-corridor, outside the repo) are the historical snapshot the schema evolves from.
runj status 256k-corridor --json
jchk "status --json contract keys all present (additive-only)" \
  "{'schema','wall','believed','max_tokens','ratio_patch','instance','kv','kv_quality','profile','verdict','drift_reasons','warnings','engine_warnings','engine_warning_classes'} <= set(d.keys())" "True"
# Note the recorded asymmetry: list's profile objects carry kv_quality (the profile's declared KV_MODE quality); status's profile objects do not — status reports the instance's current kv_quality at the top level instead. Adding the key to status would be a free additive change if Phase D ever wants symmetry.
jchk "status --json profile keys all present (additive-only)" \
  "{'name','window','trigger','cap','margin_left','room','risk','quality','cadence','gate_ok'} <= set(d['profile'].keys())" "True"
runj list --json
jchk "list --json contract keys all present (additive-only)" \
  "{'schema','profiles'} <= set(d.keys())" "True"
jchk "list --json profile keys all present (additive-only; kv_quality lives here)" \
  "{'name','window','trigger','cap','margin_left','room','risk','quality','cadence','kv_quality','gate_ok'} <= set([p for p in d['profiles'] if p['name']=='256k-corridor'][0].keys())" "True"

# ---------------------------------------------------------------- 14. capability misalignment check
# Wave 1 of docs/plan-capability-check.md: the served leg binds by model id from
# one payload parse; the declared leg reads the route YAML; the in-effect leg is
# never claimed. The fixtures vary both legs independently, and the contract
# keys below are additive-only per section 13's rule.
cat > "$ROOT/patch-match" <<'EOF'
- id: llm-pi-ai
  name: "@deepseek-ai/dsh-llm-pi-ai"
  config:
    providers:
      strata:
        api: openai-completions
        baseURL: http://127.0.0.1:47831/v1
        models:
          - id: qwen4-35b-a3b-gsq-rco-q4_k_s
            name: qwen4-35b-a3b-gsq-rco-q4_k_s
            contextWindow: 262144
            input:
              - text
              - image
EOF
cat > "$ROOT/patch-narrow" <<'EOF'
- id: llm-pi-ai
  name: "@deepseek-ai/dsh-llm-pi-ai"
  config:
    providers:
      strata:
        api: openai-completions
        baseURL: http://127.0.0.1:47831/v1
        models:
          - id: qwen4-35b-a3b-gsq-rco-q4_k_s
            name: qwen4-35b-a3b-gsq-rco-q4_k_s
            contextWindow: 262144
            input:
              - text
# >>> strata-dsh-corridor:managed begin >>>
thresholdRatio: 0.75
# <<< strata-dsh-corridor:managed end <<<
EOF
cat > "$ROOT/patch-noentry" <<'EOF'
- id: llm-pi-ai
  name: "@deepseek-ai/dsh-llm-pi-ai"
  config:
    providers:
      strata:
        api: openai-completions
        baseURL: http://127.0.0.1:47831/v1
        models:
          - id: qwen4-35b-a3b-gsq-rco-q4_k_s
            name: qwen4-35b-a3b-gsq-rco-q4_k_s
            contextWindow: 262144
EOF
cat > "$ROOT/payload-match" <<'EOF'
{"object": "list", "data": [{"id": "qwen4-35b-a3b-gsq-rco-q4_k_s", "object": "model", "context_length": 262144, "architecture": {"input_modalities": ["text", "image"], "output_modalities": ["text"]}, "meta": {"instanceId": "inst-1", "n_ctx": 262144}}]}
EOF
cat > "$ROOT/payload-text" <<'EOF'
{"object": "list", "data": [{"id": "qwen4-35b-a3b-gsq-rco-q4_k_s", "object": "model", "context_length": 262144, "architecture": {"input_modalities": ["text"], "output_modalities": ["text"]}, "meta": {"instanceId": "inst-1", "n_ctx": 262144}}]}
EOF
cat > "$ROOT/payload-noarch" <<'EOF'
{"object": "list", "data": [{"id": "qwen4-35b-a3b-gsq-rco-q4_k_s", "object": "model", "context_length": 262144, "meta": {"instanceId": "inst-1", "n_ctx": 262144}}]}
EOF
runj_env() { # runj_env <patch> <payload> <args...>: both legs overridden for one run
  CORRIDOR_PATCH_FILE="$1" CORRIDOR_MODELS_JSON="$2" bash "$SCRIPT" "${@:3}" > "$OUT" 2>"$ROOT/err.txt"
}
runj_env "$ROOT/patch-match" "$ROOT/payload-match" status 256k-corridor --json
jchk "capability: match state"     "d['capability_state']"    "match"
jchk "capability: in-effect token is CLI-owned" "d['capability_in_effect_state']" "Unknown"
jchk "capability: match class"     "d['capability_class']"    "match"
jchk "capability: match served"    "d['capability_served']"   "['text', 'image']"
jchk "capability: match declared"  "d['capability_declared']" "['text', 'image']"
jchk "capability: match no warnings" "len(d['capability_warnings'])" "0"
# The narrow fixture carries a managed block matching the profile ratio and a
# payload whose wall equals the believed window, so no other drift leg can
# fire; rc 0 here proves the capability warning alone never drifts.
runj_env "$ROOT/patch-narrow" "$ROOT/payload-match" status 256k-corridor --json
rc14=$?
jchk "capability: narrower state"    "d['capability_state']"                 "narrower"
jchk "capability: narrower severity" "d['capability_warnings'][0]['severity']" "prominent"
if (( rc14 == 0 )); then ok "capability: narrower does not drift"
else bad "capability: narrower rc=$rc14 want=0"; fi
runj_env "$ROOT/patch-match" "$ROOT/payload-text" status 256k-corridor --json
jchk "capability: wider state"    "d['capability_state']"                    "wider"
jchk "capability: wider severity" "d['capability_warnings'][0]['severity']"  "warning"
runj_env "$ROOT/patch-noentry" "$ROOT/payload-match" status 256k-corridor --json
jchk "capability: absent declaration is narrower via the plugin default" "d['capability_state']" "narrower"
runj_env "$ROOT/patch-match" "$ROOT/payload-noarch" status 256k-corridor --json
jchk "capability: silent engine is unverifiable" "d['capability_state']" "unverifiable"
jchk "capability: silent engine class"           "d['capability_class']" "served-lacks-key"
runj_env "$ROOT/dsh/profiles/web/cordis.patch.yml" "$ROOT/payload-match" status 256k-corridor --json
jchk "capability: unbound route is unverifiable" "d['capability_state']" "unverifiable"
jchk "capability: unbound class"                 "d['capability_class']" "declared-binding-failed"
sed 's/"id": "qwen4-/"id": "f98dc23d-a975-4aa7-8536-baebdd8fbd08:qwen4-/' "$ROOT/payload-match" > "$ROOT/payload-prefixed"
runj_env "$ROOT/patch-match" "$ROOT/payload-prefixed" status 256k-corridor --json
jchk "capability: prefixed id binds the same" "d['capability_state']" "match"
runj_env "$ROOT/patch-narrow" "$ROOT/payload-match" status 256k-corridor
agrep "capability: narrower human line names the fix" "restart DSH" "$OUT"
runj_env "$ROOT/patch-match" "$ROOT/payload-text" status 256k-corridor
agrep "capability: wider human line points at the RUNBOOK" "RUNBOOK" "$OUT"
runj_env "$ROOT/patch-match" "$ROOT/payload-match" status 256k-corridor
agrep "capability: standing in-effect row always present" "does not log the modality list" "$OUT"
runj_env "$ROOT/patch-match" "$ROOT/payload-match" status 256k-corridor --json
jchk "capability: contract keys additive" \
  "{'capability_state','capability_class','capability_served','capability_declared','capability_warnings','capability_in_effect','capability_in_effect_state'} <= set(d.keys())" "True"

# ---------------------------------------------------------------- 15. resolve: the corridor-resolve/v1 contract (wave 2, 2027-01-01)
# Pure arithmetic over a hypothetical composition; the GUI draws every number
# on its custom card from this output, so the math, the gate legs, the blunt
# modal verbs, the matching classification, and the slider ranges are asserted
# here at the CLI where they live. The wall in this tree is 262144 (section 6b
# raised it and nothing later lowers it), which is what makes the window-above-
# wall case assertable as a readout and a note rather than a gate leg (D13,
# 2027-01-02): applying is the action that raises the wall, so the wall is not
# a gate leg.
runj resolve 262144 0.75 32768 --json
jchk "resolve: schema"                  "d['schema']"                       "corridor-resolve/v1"
jchk "resolve: trigger"                 "d['trigger']"                      "196608"
jchk "resolve: room"                    "d['room']"                         "65536"
jchk "resolve: margin left"             "d['margin_left']"                  "32768"
jchk "resolve: input ceiling"           "d['input_ceiling']"                "212992"
jchk "resolve: gate passes"             "d['gate_ok']"                      "True"
jchk "resolve: matching preset"         "d['matching_preset']"              "256k-corridor"
jchk "resolve: knobs inherit the preset" "d['inherited']['margin_floor']"   "16384"
jchk "resolve: ranges carry steps"      "d['ranges']['window']['step']"     "131072"
jchk "resolve: cycle is a K figure"     "d['cycle_estimate'].endswith('K')" "True"
jchk "resolve: wall note empty at zero margin" "d['wall_note']"              ""
runj resolve 196608 0.7 32768 --json
jchk "resolve: custom matches no preset" "d['matching_preset']"             "None"
runj resolve 262144 0.9 65536 --json
jchk "resolve: gate violation fails"    "d['gate_ok']"                      "False"
jchk "resolve: blunt modal verb"        "d['gate_reasons'][0].startswith('Will fail')" "True"
runj resolve 524288 0.75 32768 --json
jchk "resolve: window above wall passes the gate" "d['gate_ok']"              "True"
jchk "resolve: wall margin is a negative readout" "d['margin_under_wall']"    "-262144"
jchk "resolve: wall note names the window in K" "d['wall_note'].startswith('You are asking for a 512K-token window')" "True"
jchk "resolve: wall note names the wall in K" "'can currently hold only 256K tokens' in d['wall_note']" "True"
jchk "resolve: experimental risk class" "d['risk_class']"                     "experimental"
jchk "resolve: experimental needs confirmation" "d['risk_confirm_required']"  "True"
jchk "resolve: matched risk reports experimental" "d['matched_risk']"         "experimental"
runj resolve 262144 0.75 32768 --kv fp16 --json
jchk "resolve: fp16 risk class"         "d['risk_class']"                   "experimental-kv"
jchk "resolve: fp16 needs confirmation" "d['risk_confirm_required']"        "True"
jchk "resolve: risk statement is a sentence" "d['risk_statement'].endswith('.')" "True"
jchk "resolve: named ticks come from facts" "len(d['named_ticks'])" "2"
jchk "resolve: matched risk is CLI-owned" "d['matched_risk']" "safe"
jchk "resolve: apply note is a sentence" "d['apply_note'].startswith('Apply corridor runs')" "True"
jchk "resolve: card note names the kv mode" "d['card_note'].startswith('Readouts and risk')" "True"
jchk "resolve: window choices are the dropdown values in range" "d['ranges']['window']['choices']" "[131072, 262144, 524288]"
runj resolve 131072 0.70 24576 --json
jchk "resolve: ratio match tolerates trailing-zero formatting" "d['matching_preset']" "128k-stable"
runj resolve 262144 0.75 32768
agrep "resolve: human branch prints readouts" "margin left" "$OUT"
runj resolve 262144 0.9 65536
agrep "resolve: human branch is blunt" "Will fail" "$OUT"
runj resolve 524288 0.75 32768
agrep "resolve: human branch carries the wall note" "deadlocks with no automatic way out" "$OUT"
t "resolve exits 1 on gate violation" 1 resolve 262144 0.9 65536
t "resolve exits 0 when the gate passes" 0 resolve 262144 0.75 32768
runj list --json
jchk "list: contract keys additive" "{'ratio','pill_label','kv','maxout'} <= set(d['profiles'][0].keys())" "True"

printf '\n%s\n' "────────────────────────────────────────────"
printf '  passed: %s   failed: %s\n' "$pass" "$fail"
(( fail == 0 )) || exit 1
printf '  all corridor behaviours verified\n'
