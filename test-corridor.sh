#!/usr/bin/env bash
# test-corridor.sh — exercises strata-dsh-corridor.sh against a FAKE tree.
#
# It never touches the real ~/.dsh, ~/.strata, or the real repo baseline/.
# Everything is redirected via CORRIDOR_* env overrides, then the
# safety-critical behaviours are asserted:
#
#   1. list shows every profile with its gate verdict
#   2. --dry-run writes nothing
#   3. apply writes the managed compaction block (idempotently)
#   4. apply --verify-only leaves Strata files untouched
#   5. apply edits the instance file's --max-context
#   6. status reports DRIFT when wall != believed window, ALIGNED when equal
#   7. revert restores the shipped block and the baseline instance value
#   8. experimental profiles are refused without --i-know-risks
#   9. a profile that fails the corridor gate is refused, not written
#  10. snapshot captures a baseline; watch exits cleanly
#  11. --json output is valid JSON with the documented schema (GUI contract)

set -uo pipefail

HERE="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
SCRIPT="$HERE/strata-dsh-corridor.sh"

ROOT=$(mktemp -d)
trap 'rm -rf "$ROOT"' EXIT

# ---------------------------------------------------------------- fake tree
mkdir -p "$ROOT/dsh/profiles/web" "$ROOT/strata/native-instances" \
         "$ROOT/install" "$ROOT/sessions/ws/sess1" "$ROOT/profiles" \
         "$ROOT/baseline" "$ROOT/logs" "$ROOT/back"

# the shipped profiles live in the repo; copy them into the fake profile dir
# so the test tree is hermetic and matches how a user's profiles/ dir looks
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

cat > "$ROOT/profiles/kv-fp16.env" <<'EOF'
NAME=kv-fp16
PROVIDER=p
MODEL_ID=prov:qwen4-35b-a3b-gsq-rco-q4_k_s
STRATA_CONTEXT=262144
DSH_CONTEXT_WINDOW=262144
COMPACTION_RATIO=0.75
COMPACTION_HEADROOM=32768
MAX_OUTPUT_TOKENS=32768
MARGIN_FLOOR=16384
KV_MODE=fp16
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

# ---------------------------------------------------------------- harness
pass=0; fail=0; OUT="$ROOT/out.txt"

run() { bash "$SCRIPT" "$@" > "$OUT" 2>&1; }

t() { # t <desc> <expected rc> <args...>
  local desc="$1" want="$2"; shift 2
  run "$@"
  local rc=$?
  if (( rc == want )); then
    pass=$((pass + 1)); printf '  ok    %s\n' "$desc"
  else
    fail=$((fail + 1)); printf '  FAIL  %s (rc=%s want=%s)\n' "$desc" "$rc" "$want"
    tail -8 "$OUT" | sed 's/^/        /'
  fi
}

agrep() { # agrep <desc> <pattern> <file>
  local desc="$1" pat="$2" f="$3"
  if grep -q "$pat" "$f"; then
    pass=$((pass + 1)); printf '  ok    %s\n' "$desc"
  else
    fail=$((fail + 1)); printf '  FAIL  %s (pattern absent: %s)\n' "$desc" "$pat"
  fi
}

ngrep() { # ngrep <desc> <pattern> <file>
  local desc="$1" pat="$2" f="$3"
  if grep -q "$pat" "$f"; then
    fail=$((fail + 1)); printf '  FAIL  %s (pattern present: %s)\n' "$desc" "$pat"
  else
    pass=$((pass + 1)); printf '  ok    %s\n' "$desc"
  fi
}

val() { python3 -c "import json,sys; d=json.load(open(sys.argv[1])); a=d['args']; print(a[a.index('--max-context')+1])" "$1"; }

printf '%s\n' "test-corridor.sh — fake tree at $ROOT"
printf '%s\n' ""

# ---------------------------------------------------------------- 1. list
t "list shows all three shipped profiles" 0 list
agrep "list reports 256k-corridor gate ok" "256k-corridor" "$OUT"
agrep "list shows quality notes" "quality:" "$OUT"
agrep "list shows compaction cadence" "cadence:" "$OUT"

# ---------------------------------------------------------------- 2. dry-run
cp "$ROOT/dsh/profiles/web/cordis.patch.yml" "$ROOT/back/patch.orig"
cp "$ROOT/strata/native-instances/inst-1.json" "$ROOT/back/inst.orig"
t "apply --dry-run succeeds" 0 apply 256k-corridor --dry-run --skip-poll
diff -q "$ROOT/back/patch.orig" "$ROOT/dsh/profiles/web/cordis.patch.yml" >/dev/null \
  && { pass=$((pass+1)); printf '  ok    dry-run left patch untouched\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  dry-run modified patch\n'; }
diff -q "$ROOT/back/inst.orig" "$ROOT/strata/native-instances/inst-1.json" >/dev/null \
  && { pass=$((pass+1)); printf '  ok    dry-run left instance untouched\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  dry-run modified instance\n'; }

# ---------------------------------------------------------------- 3/4. verify-only apply
t "apply --verify-only succeeds" 0 apply 256k-corridor --verify-only --skip-poll
agrep "managed block written with ratio 0.75" "thresholdRatio: 0.75" "$ROOT/dsh/profiles/web/cordis.patch.yml"
agrep "managed block keeps retainTail" "retainTail: true" "$ROOT/dsh/profiles/web/cordis.patch.yml"
agrep "user's original patch entry survived" "ui-chat" "$ROOT/dsh/profiles/web/cordis.patch.yml"
diff -q "$ROOT/back/inst.orig" "$ROOT/strata/native-instances/inst-1.json" >/dev/null \
  && { pass=$((pass+1)); printf '  ok    --verify-only left instance untouched\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  --verify-only modified instance\n'; }

# ---------------------------------------------------------------- 5. full apply
# sleep so the instance write lands in a different second than the tree's
# creation write: the stale-mtime race (our own edit write moving the mtime
# before the KV write re-checks it) is otherwise timing-dependent.
sleep 1
t "apply (full) succeeds" 0 apply 256k-corridor --skip-poll
[[ "$(val "$ROOT/strata/native-instances/inst-1.json")" == "262144" ]] \
  && { pass=$((pass+1)); printf '  ok    instance --max-context now 262144\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  instance --max-context = %s\n' "$(val "$ROOT/strata/native-instances/inst-1.json")"; }
# idempotency: apply twice, block must appear exactly once
run apply 256k-corridor --skip-poll
n=$(grep -c "strata-dsh-corridor:managed begin" "$ROOT/dsh/profiles/web/cordis.patch.yml")
(( n == 1 )) && { pass=$((pass+1)); printf '  ok    managed block idempotent (one copy)\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  managed block appears %s times\n' "$n"; }

# ---------------------------------------------------------------- 5b. KV mode
ngrep "automatic profile omits the --kv flag" '[-][-]kv' "$ROOT/strata/native-instances/inst-1.json"
run status
agrep "status reports context memory line" "context memory" "$OUT"
# same race guarantee for the KV re-add path
sleep 1
t "apply kv-int8 writes the verified token" 0 apply kv-int8 --skip-poll
agrep "instance now carries --kv int8" '"--kv", "int8"' "$ROOT/strata/native-instances/inst-1.json"
t "fp16 KV at 256K refused without --i-know-risks" 1 apply kv-fp16 --skip-poll
agrep "refusal explains the memory doubling" "doubles cache memory" "$OUT"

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
    pass=$((pass + 1)); printf '  ok    %s\n' "$1"
  else
    fail=$((fail + 1)); printf '  FAIL  %s (got=%s want=%s)\n' "$1" "$got" "$3"
  fi
}
runj status 256k-corridor --json
rc=$?
(( rc == 1 )) && { pass=$((pass+1)); printf '  ok    status --json exits 1 on DRIFT\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  status --json rc=%s want=1\n' "$rc"; }
python3 -m json.tool "$OUT" >/dev/null 2>&1 \
  && { pass=$((pass+1)); printf '  ok    status --json is valid JSON (stdout only)\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  status --json is not valid JSON\n'; }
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

# ---------------------------------------------------------------- 7. revert
run apply 128k-stable --skip-poll
[[ "$(val "$ROOT/strata/native-instances/inst-1.json")" == "131072" ]] \
  && { pass=$((pass+1)); printf '  ok    128k-stable apply set 131072\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  128k-stable apply did not set 131072\n'; }
t "revert to shipped succeeds" 0 revert --to shipped --skip-poll
agrep "revert restored shipped ratio 0.75" "thresholdRatio: 0.75" "$ROOT/dsh/profiles/web/cordis.patch.yml"
[[ "$(val "$ROOT/strata/native-instances/inst-1.json")" == "262144" ]] \
  && { pass=$((pass+1)); printf '  ok    revert restored instance 262144\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  revert left instance at %s\n' "$(val "$ROOT/strata/native-instances/inst-1.json")"; }

# ---------------------------------------------------------------- 8. experimental gate
cp "$ROOT/dsh/profiles/web/cordis.patch.yml" "$ROOT/back/patch.pre512"
t "experimental profile refused without --i-know-risks" 1 apply 512k-experimental --skip-poll
diff -q "$ROOT/back/patch.pre512" "$ROOT/dsh/profiles/web/cordis.patch.yml" >/dev/null \
  && { pass=$((pass+1)); printf '  ok    refusal wrote nothing\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  refusal modified patch\n'; }

# ---------------------------------------------------------------- 9. bad profile
t "gate-failing profile refused" 1 apply bad-margin --skip-poll
agrep "refusal explains the gate" "gate" "$OUT"

# ---------------------------------------------------------------- 10. snapshot + watch
t "snapshot captures baseline" 0 snapshot testtag
[[ -f "$ROOT/baseline/testtag/cordis.patch.yml" ]] \
  && { pass=$((pass+1)); printf '  ok    baseline file captured\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  baseline file missing\n'; }
t "watch exits cleanly with no events" 0 watch 1

# ---------------------------------------------------------------- 11. JSON contract (aligned state, list)
runj status 256k-corridor --json
rc=$?
(( rc == 0 )) && { pass=$((pass+1)); printf '  ok    status --json exits 0 on ALIGNED\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  status --json rc=%s want=0\n' "$rc"; }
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
python3 -m json.tool "$OUT" >/dev/null 2>&1 \
  && { pass=$((pass+1)); printf '  ok    list --json is valid JSON\n'; } \
  || { fail=$((fail+1)); printf '  FAIL  list --json is not valid JSON\n'; }
jchk "list --json schema"             "d['schema']"                    "corridor-list/v1"
jchk "list --json profile count"      "len(d['profiles'])"             "6"
jchk "list --json bad-margin refused" "[p['gate_ok'] for p in d['profiles'] if p['name']=='bad-margin'][0]" "False"
jchk "list --json 256k trigger"       "[p['trigger'] for p in d['profiles'] if p['name']=='256k-corridor'][0]" "196608"
jchk "list --json quality text present" "len([p for p in d['profiles'] if p.get('quality')]) > 0" "True"

printf '\n%s\n' "────────────────────────────────────────────"
printf '  passed: %s   failed: %s\n' "$pass" "$fail"
(( fail == 0 )) || exit 1
printf '  all corridor behaviours verified\n'
