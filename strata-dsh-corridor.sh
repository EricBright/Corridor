#!/usr/bin/env bash
# ============================================================================
#  strata-dsh-corridor.sh — keep Strata's engine wall and DSH's compaction
#  policy inside one agreed corridor, and switch between corridors safely.
#
#  Run this from a NORMAL terminal (not from inside a DSH session), so it has
#  permission to write to ~/.dsh and ~/.strata:
#
#      bash Cherry_Backups/2nd_claw/strata-dsh-corridor/strata-dsh-corridor.sh status
#
#  The corridor invariant (docs/INVARIANT.md):
#      trigger = floor(min(W*ratio, W - headroom))
#      trigger + output_cap + margin_floor  <=  W   (W = engine's live n_ctx)
#      DSH contextWindow == Strata n_ctx == W
#  A profile that fails the gate is refused, not written.
#
#  What it touches:   ~/.dsh/profiles/web/cordis.patch.yml (managed block only)
#                     ~/.strata/data/native-instances/*.json (--max-context only)
#  What it never touches: sessions, models, keys, Strata state.json, the DSH
#                     install. The Cherry Studio-injected provider contextWindow
#                     and maxTokens are VERIFIED, never written (see status).
#  Irreducible manual step: after a Strata-side change, click Unload then Load
#  in Strata (no control API exists on :47832). The script polls :47831 until
#  n_ctx matches, or says so.
# ============================================================================

set -uo pipefail

SCRIPT_PATH="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)/$(basename -- "${BASH_SOURCE[0]}")"
CORRIDOR_DIR="$(dirname -- "$SCRIPT_PATH")"
# shellcheck source=lib/corridor-common.sh
source "$CORRIDOR_DIR/lib/corridor-common.sh"

# ---------------------------------------------------------------- config layers
# Precedence: CORRIDOR_* env (tests) > user overrides (GUI/hand) > facts (repo defaults)
FACTS_DIR="${CORRIDOR_FACTS_DIR:-$CORRIDOR_DIR/facts}"
USER_OVERRIDES="${CORRIDOR_USER_OVERRIDES:-${XDG_CONFIG_HOME:-$HOME/.config}/strata-dsh-corridor/user-overrides.env}"

# Layer 1: facts (repo-shipped defaults). Every file is required: the toolkit refuses rather than guessing when a fact is missing.
for _ff in environment.env models.env dsh-defaults.env corridor-knobs.env; do
  [[ -f "$FACTS_DIR/$_ff" ]] || c_die "facts/$_ff not found — the toolkit cannot run without its facts layer"
done
# shellcheck source=/dev/null
source "$FACTS_DIR/environment.env"
# shellcheck source=/dev/null
source "$FACTS_DIR/models.env"
# shellcheck source=/dev/null
source "$FACTS_DIR/dsh-defaults.env"
# shellcheck source=/dev/null
source "$FACTS_DIR/corridor-knobs.env"
# Every variable the code consumes must be present after sourcing (overrides can only add or replace, never unset, so checking here covers the whole chain).
for _v in MODELS_URL STRATA_INSTALL DSH_HOME STRATA_DATA ENGINE_LOG_PATTERN \
           SESSION_LOG_PATTERNS ENGINE_WARN_PATTERN WATCH_PATTERN STRATA_DROPDOWN_VALUES \
           SIGNATURE_2090_FATAL SIGNATURE_2090_INFO \
           KV_QUALITY_AUTOMATIC KV_QUALITY_INT8 KV_QUALITY_FP16 KV_QUALITY_FP8 \
           KV_QUALITY_K8V4 KV_QUALITY_Q4 DSH_DEFAULT_INPUT \
           RESOLVE_WINDOW_MIN RESOLVE_WINDOW_MAX RESOLVE_WINDOW_STEP \
           RESOLVE_RATIO_MIN RESOLVE_RATIO_MAX RESOLVE_RATIO_STEP \
           RESOLVE_CAP_MIN RESOLVE_CAP_MAX RESOLVE_CAP_STEP \
           RESOLVE_DEFAULT_HEADROOM RESOLVE_DEFAULT_MINSUM RESOLVE_DEFAULT_MARGIN_FLOOR \
           RESOLVE_DEFAULT_RETAIN_RATIO RESOLVE_DEFAULT_RETAIN_TAIL RESOLVE_DEFAULT_KV \
           RESOLVE_RATIO_TICK_1 RESOLVE_RATIO_TICK_1_LABEL \
           RESOLVE_RATIO_TICK_2 RESOLVE_RATIO_TICK_2_LABEL \
           FP16_RISK_WINDOW_MIN; do
  [[ -n "${!_v:-}" ]] || c_die "facts layer missing required variable: $_v"
done
unset _ff _v

# Layer 2: user overrides (written by the GUI or by hand; survives repo moves)
if [[ -f "$USER_OVERRIDES" ]]; then
  # shellcheck source=/dev/null
  source "$USER_OVERRIDES"
fi

# Layer 3: CORRIDOR_* env overrides (test hook; highest precedence) The facts/overrides above set the defaults; CORRIDOR_* wins if set.
DSH_HOME="${CORRIDOR_DSH_HOME:-$DSH_HOME}"
PATCH_FILE="${CORRIDOR_PATCH_FILE:-$DSH_HOME/profiles/web/cordis.patch.yml}"
STRATA_DATA="${CORRIDOR_STRATA_DATA:-$STRATA_DATA}"
INSTANCES_DIR="${CORRIDOR_INSTANCES_DIR:-$STRATA_DATA/data/native-instances}"
STRATA_INSTALL="${CORRIDOR_STRATA_INSTALL:-$STRATA_INSTALL}"
MODELS_URL="${CORRIDOR_MODELS_URL:-$MODELS_URL}"
MODELS_JSON="${CORRIDOR_MODELS_JSON:-}"
SESSION_LOG="${CORRIDOR_SESSION_LOG:-}"
ENGINE_LOG="${CORRIDOR_ENGINE_LOG:-}"
PROFILES_DIR="${CORRIDOR_PROFILES_DIR:-$CORRIDOR_DIR/profiles}"
SHIPPED_DIR="$CORRIDOR_DIR/shipped"
BASELINE_DIR="${CORRIDOR_BASELINE_DIR:-$CORRIDOR_DIR/baseline}"
LOG_DIR="${CORRIDOR_LOG_DIR:-$CORRIDOR_DIR/logs}"
POLL_SECS="${CORRIDOR_POLL_SECS:-120}"
NO_GIT="${CORRIDOR_NO_GIT:-}"

BLOCK_BEGIN='# >>> strata-dsh-corridor:managed begin >>>'
BLOCK_END='# <<< strata-dsh-corridor:managed end <<<'

# profile fields loaded into PF_* by load_profile
PF_NAME='' PF_PROVIDER='' PF_MODEL='' PF_W='' PF_DSH_W='' PF_RATIO='' PF_HEADROOM=''
PF_MAXOUT='' PF_MARGIN='' PF_MINSUM='' PF_RETAINTAIL='' PF_RETAINRATIO='' PF_RISK='' PF_NOTE=''
PF_QUALITY=''
IF_MODEL=''
TRIGGER='' CAP='' MARGIN_LEFT='' ROOM=''

# ---------------------------------------------------------------- helpers

git_do() {
  [[ -n "$NO_GIT" ]] && return 0
  command -v git >/dev/null 2>&1 || return 0
  git -C "$CORRIDOR_DIR" "$@" >/dev/null 2>&1
}

banner() {
  printf '%s\n' "${C_BLD}╔══════════════════════════════════════════════════════════════╗${C_RST}"
  printf '%s\n' "${C_BLD}║   strata-dsh-corridor — one wall, one trigger, one corridor   ║${C_RST}"
  printf '%s\n' "${C_BLD}╚══════════════════════════════════════════════════════════════╝${C_RST}"
}

load_profile() { # load_profile <name|path.env>
  local f=""
  local extra=()
  [[ "$1" == "shipped" ]] && extra+=("$SHIPPED_DIR/known-good.env")
  for cand in "$PROFILES_DIR/$1.env" "$1" "$SHIPPED_DIR/$1.env" ${extra[@]+"${extra[@]}"}; do
    [[ -f "$cand" ]] && { f="$cand"; break; }
  done
  [[ -n "$f" ]] || c_die "no profile named '$1' (looked in $PROFILES_DIR and $SHIPPED_DIR)"
  unset PF_NAME PF_PROVIDER PF_MODEL PF_W PF_DSH_W PF_RATIO PF_HEADROOM PF_MAXOUT \
        PF_MARGIN PF_MINSUM PF_RETAINTAIL PF_RETAINRATIO PF_RISK PF_NOTE PF_QUALITY PF_KV IF_MODEL
  # shellcheck disable=SC1090
  source "$f"
  PF_NAME="${NAME:?profile $f missing NAME}"
  PF_PROVIDER="${PROVIDER:?profile $f missing PROVIDER}"
  PF_MODEL="${MODEL_ID:?profile $f missing MODEL_ID}"
  PF_W="${STRATA_CONTEXT:?profile $f missing STRATA_CONTEXT}"
  PF_DSH_W="${DSH_CONTEXT_WINDOW:?profile $f missing DSH_CONTEXT_WINDOW}"
  PF_RATIO="${COMPACTION_RATIO:?profile $f missing COMPACTION_RATIO}"
  PF_HEADROOM="${COMPACTION_HEADROOM:-32768}"
  PF_MAXOUT="${MAX_OUTPUT_TOKENS:?profile $f missing MAX_OUTPUT_TOKENS}"
  PF_MARGIN="${MARGIN_FLOOR:?profile $f missing MARGIN_FLOOR}"
  PF_MINSUM="${MIN_SUMMARY_TOKENS:-16384}"
  PF_RETAINTAIL="${RETAIN_TAIL:-false}"
  PF_RETAINRATIO="${RETAIN_RATIO:-0.16}"
  PF_RISK="${RISK:-safe}"
  PF_NOTE="${NOTE:-}"
  PF_KV="${KV_MODE:-automatic}"
  PF_QUALITY="${QUALITY_NOTE:-}"
}

gate_check() { # sets TRIGGER CAP MARGIN_LEFT ROOM; returns 0 when the profile is coherent
  local ok=1
  is_dropdown_value "$PF_W" || { c_err "STRATA_CONTEXT=$PF_W is not one of Strata's dropdown values (see STRATA_DROPDOWN_VALUES in the facts layer)"; ok=0; }
  [[ "$PF_DSH_W" == "$PF_W" ]] || { c_err "DSH_CONTEXT_WINDOW ($PF_DSH_W) must equal STRATA_CONTEXT ($PF_W)"; ok=0; }
  awk -v r="$PF_RATIO" 'BEGIN{exit !(r>0 && r<=1)}' || { c_err "COMPACTION_RATIO=$PF_RATIO outside (0,1]"; ok=0; }
  [[ "$PF_HEADROOM" =~ ^[0-9]+$ ]] || { c_err "COMPACTION_HEADROOM must be a non-negative integer"; ok=0; }
  TRIGGER=$(trigger_for "$PF_W" "$PF_RATIO" "$PF_HEADROOM")
  CAP=$(( TRIGGER + PF_MAXOUT ))
  MARGIN_LEFT=$(( PF_W - CAP ))
  ROOM=$(( PF_W - TRIGGER ))
  (( MARGIN_LEFT >= PF_MARGIN )) || { c_err "gate: trigger $TRIGGER + output $PF_MAXOUT + margin $PF_MARGIN = $(( CAP + PF_MARGIN )) exceeds window $PF_W (left $MARGIN_LEFT)"; ok=0; }
  (( ROOM >= PF_MINSUM )) || { c_err "gate: room above trigger ($ROOM) < minSummaryTokens ($PF_MINSUM) — compaction would be a load-time config error"; ok=0; }
  if [[ "$PF_RETAINTAIL" == "true" ]]; then
    awk -v rr="$PF_RETAINRATIO" -v tr="$PF_RATIO" 'BEGIN{exit !(rr<tr)}' || { c_err "gate: retainRatio $PF_RETAINRATIO must be below thresholdRatio $PF_RATIO (DSH rejects at load)"; ok=0; }
  fi
  return $(( 1 - ok ))
}

render_block() { # → managed YAML block on stdout
  cat <<EOF
$BLOCK_BEGIN
# corridor: W=$PF_W ratio=$PF_RATIO headroom=$PF_HEADROOM → trigger=$TRIGGER, cap=$CAP, margin_left=$MARGIN_LEFT
- id: compaction-basic
  name: "@deepseek-ai/dsh-compaction-basic"
  config:
    modelPolicies:
      - provider: $PF_PROVIDER
        model: $PF_MODEL
        thresholdRatio: $PF_RATIO
        retainTail: $PF_RETAINTAIL
        retainRatio: $PF_RETAINRATIO
$BLOCK_END
EOF
}

write_block() { # write_block <tmpfile-with-block>  (idempotent marker replacement)
  local tmp="$1" new="${PATCH_FILE}.corridor-new"
  awk -v b="$BLOCK_BEGIN" -v e="$BLOCK_END" '
    $0 == b { inb = 1; next }
    $0 == e { inb = 0; next }
    !inb { print }
  ' "$PATCH_FILE" > "$new"
  cat "$tmp" >> "$new"
  mv "$new" "$PATCH_FILE"
}

discover_session_log() {
  [[ -n "$SESSION_LOG" && -f "$SESSION_LOG" ]] && { printf '%s' "$SESSION_LOG"; return 0; }
  # Filename patterns come from facts (SESSION_LOG_PATTERNS, space-separated); DSH's naming has changed across versions, so the list carries the variants.
  local f names=() p
  for p in ${SESSION_LOG_PATTERNS:-}; do
    (( ${#names[@]} )) && names+=(-o)
    names+=(-name "$p")
  done
  f=$(find "$DSH_HOME/sessions" -type f \( "${names[@]}" \) -printf '%T@ %p\n' 2>/dev/null | sort -rn | head -1 | cut -d' ' -f2-)
  printf '%s' "$f"
}

read_log_field() { # read_log_field <event> <json-key> → last occurrence carrying the key in session log
  local f; f=$(discover_session_log)
  [[ -n "$f" && -f "$f" ]] || return 1
  # The key filter precedes tail: not every request/header line carries
  # maxTokens (the current log format omits it from some events), and taking
  # the last event unconditionally would null the read while an earlier event
  # carries the field. The last occurrence carrying the key is the honest read.
  cat_log "$f" | grep -a "\"$1\"" | grep -a "\"$2\"" | tail -1 | grep -oE "\"$2\"[[:space:]]*:[[:space:]]*[0-9]+" | grep -oE '[0-9]+$'
}

discover_engine_log() {
  [[ -n "$ENGINE_LOG" && -f "$ENGINE_LOG" ]] && { printf '%s' "$ENGINE_LOG"; return 0; }
  local id short
  id=$(json_field "$(fetch_models_json)" id) || return 1
  short="${id##*:}"
  # The facts pattern is a generic glob (strata-*.log); the model suffix narrows it. `ls -t` is the concise mtime-sort idiom for "latest engine log"; the glob is tool-generated, so ls's parsing pitfalls cannot bite here.
  # shellcheck disable=SC2012
  ls -t "$STRATA_INSTALL"/"${ENGINE_LOG_PATTERN//\*/$short}" 2>/dev/null | head -1
}

find_instance_file() { # → path of the instance serving the profile model, or empty
  local mj iid short f
  mj=$(fetch_models_json)
  iid=$(json_field "$mj" instanceId 2>/dev/null) || iid=""
  if [[ -n "$iid" && -f "$INSTANCES_DIR/$iid.json" ]]; then printf '%s' "$INSTANCES_DIR/$iid.json"; return 0; fi
  short="${IF_MODEL:-$PF_MODEL}"
  short="${short##*:}"
  [[ -n "$short" ]] || return 1
  for f in "$INSTANCES_DIR"/*.json; do
    [[ -f "$f" ]] || continue
    grep -q "\"model_name\"[[:space:]]*:[[:space:]]*\"$short\"" "$f" 2>/dev/null && { printf '%s' "$f"; return 0; }
  done
  return 1
}

set_instance_arg() { # set_instance_arg <file> <flag> <value|""> <expected_mtime>
  local f="$1" flag="$2" v="$3" m1="$4" m2
  [[ -f "$f" ]] || { c_warn "instance file $f missing — skipping Strata-side write"; return 1; }
  m2=$(mtime_of "$f")
  [[ "$m2" == "$m1" ]] || { c_warn "instance file changed under us (UI edit landed?) — refusing to write"; return 1; }
  python3 - "$f" "$flag" "$v" <<'PY'
import json, sys
p, flag, v = sys.argv[1], sys.argv[2], sys.argv[3]
d = json.load(open(p))
a = d.get("args", [])
try:
    i = a.index(flag)
except ValueError:
    i = -1
if v == "":
    if i >= 0:
        del a[i:i + 2]
elif i >= 0:
    a[i + 1] = v
else:
    a.extend([flag, v])
d["args"] = a
json.dump(d, open(p, "w"))
PY
}

edit_instance_max_context() { set_instance_arg "$1" --max-context "$2" "$3"; }

current_kv_raw() { # current_kv_raw <instance file> → engine token, or "automatic"
  python3 - "$1" 2>/dev/null <<'PY' || printf 'unknown'
import json, sys
a = json.load(open(sys.argv[1])).get("args", [])
print(a[a.index("--kv") + 1] if "--kv" in a else "automatic")
PY
}

apply_kv_mode() { # apply_kv_mode <instance file> <expected_mtime>
  local f="$1" m1="$2" cur
  cur=$(current_kv_raw "$f")
  if [[ "$cur" == "$PF_KV" ]]; then return 0; fi
  if [[ "$PF_KV" == "automatic" ]]; then
    set_instance_arg "$f" --kv "" "$m1" && c_ok "context memory → Automatic (flag omitted; Strata resolves INT8)"
  elif [[ "$PF_KV" == "int8" ]]; then
    set_instance_arg "$f" --kv "int8" "$m1" && c_ok "context memory → INT8"
  else
    c_warn "KV_MODE '$PF_KV': no token verified on this machine — set 'Context memory' in Strata (Expert settings), then re-run '$0 status'"
  fi
}

poll_for_wall() { # poll_for_wall <expected> <seconds>
  local want="$1" secs="$2" i=0 n
  while (( i < secs )); do
    n=$(json_field "$(fetch_models_json)" context_length 2>/dev/null) || n=""
    if [[ "$n" == "$want" ]]; then c_ok "engine wall now $n"; return 0; fi
    sleep 2; i=$(( i + 2 ))
  done
  c_warn "engine wall still ${n:-unknown} after ${secs}s — reload the model in Strata (Unload → Load), then re-run: $0 status"
  return 1
}

# ---------------------------------------------------------------- commands

cmd_list() {
  local json=0
  local a
  for a in "$@"; do [[ "$a" == "--json" ]] && json=1; done
  (( ! json )) && banner
  (( ! json )) && printf '\n  %sprofile%-22s %s%9s %10s %10s %9s %s\n' "$C_DIM" "" "$C_RST" "window" "trigger" "cap" "margin" "risk"
  local f name profiles_json="[" first=1
  for f in "$PROFILES_DIR"/*.env; do
    [[ -f "$f" ]] || continue
    name="$(basename "$f" .env)"
    load_profile "$name"
    local ok=0
    gate_check && ok=1
    if (( ok )); then
      if (( json )); then
        [[ $first -eq 0 ]] && profiles_json+=","
        first=0
        # ratio, pill_label, and kv are additive (wave 2): the GUI's custom
        # card fills its sliders and its KV inheritance from these, so the
        # classification and the pill names stay CLI-owned (D1).
        local pill="${PF_NAME#*-}"; pill="${pill^}"
        profiles_json+=$(printf '{"name":"%s","window":%s,"trigger":%s,"cap":%s,"margin_left":%s,"room":%s,"risk":"%s","quality":"%s","cadence":"%s","kv_quality":"%s","gate_ok":true,"ratio":%s,"pill_label":"%s","kv":"%s","maxout":%s}' \
          "$PF_NAME" "$PF_W" "$TRIGGER" "$CAP" "$MARGIN_LEFT" "$ROOM" "$PF_RISK" \
          "${PF_QUALITY//\"/\\\"}" \
          "$(cycle_estimate "$PF_W" "$PF_RATIO" "$PF_HEADROOM" "$PF_MAXOUT" "$PF_RETAINRATIO" "$PF_RETAINTAIL")" \
          "$(kv_quality_text "$PF_KV")" \
          "$PF_RATIO" "$pill" "$PF_KV" "$PF_MAXOUT")
      else
        printf '  %-24s %10s %10s %10s %9s  %s\n' "$PF_NAME" "$PF_W" "$TRIGGER" "$CAP" "$MARGIN_LEFT" "$PF_RISK"
        [[ -n "$PF_QUALITY" ]] && printf '      %squality:%s  %s\n' "$C_DIM" "$C_RST" "$PF_QUALITY"
        printf '      %scadence:%s  ~%s growth/compaction (est.)  ·  KV: %s\n' "$C_DIM" "$C_RST" \
          "$(cycle_estimate "$PF_W" "$PF_RATIO" "$PF_HEADROOM" "$PF_MAXOUT" "$PF_RETAINRATIO" "$PF_RETAINTAIL")" \
          "$(kv_quality_text "$PF_KV")"
      fi
    else
      if (( json )); then
        [[ $first -eq 0 ]] && profiles_json+=","
        first=0
        profiles_json+=$(printf '{"name":"%s","window":%s,"gate_ok":false}' "$PF_NAME" "$PF_W")
      else
        printf '  %-24s %10s  %sREFUSED%s\n' "$PF_NAME" "$PF_W" "$C_RED" "$C_RST"
      fi
    fi
  done
  if (( json )); then
    profiles_json+="]"
    printf '{"schema":"corridor-list/v1","profiles":%s}\n' "$profiles_json"
  else
    printf '\n  gate: trigger + output_cap + margin_floor <= window;  window - trigger >= minSummaryTokens\n'
  fi
}

cmd_status() { # cmd_status [profile] [--json]
  local prof="" json=0 show_binding=0 a
  for a in "$@"; do
    case "$a" in
      --json) json=1 ;;
      --show-binding) show_binding=1 ;;
      *) prof="$a" ;;
    esac
  done
  [[ -n "$prof" ]] && load_profile "$prof"
  IF_MODEL="$PF_MODEL"
  (( ! json )) && banner
  local mj wall mid believed maxtok ratio_patch elog kv_cur="unknown" instf
  mj=$(fetch_models_json)
  wall=$(json_field "$mj" context_length 2>/dev/null) || wall=""
  mid=$(json_field "$mj" instanceId 2>/dev/null) || mid=""
  instf=$(find_instance_file) || instf=""
  [[ -n "$instf" ]] && kv_cur=$(current_kv_raw "$instf")
  believed=$(read_log_field 'request/context' contextWindow 2>/dev/null) || believed=""
  maxtok=$(read_log_field 'request/header' maxTokens 2>/dev/null) || maxtok=""
  ratio_patch=$(awk -v b="$BLOCK_BEGIN" -v e="$BLOCK_END" '$0==b{inb=1;next} $0==e{inb=0} inb' "$PATCH_FILE" 2>/dev/null | grep -oE 'thresholdRatio: *[0-9.]+' | head -1 | grep -oE '[0-9.]+') || ratio_patch=""
  elog=$(discover_engine_log 2>/dev/null) || elog=""

  # Capability block (docs/plan-capability-check.md, wave 1): the served leg is
  # one parse of the payload already fetched, bound by model id; the declared
  # leg is one awk read of the route YAML; the in-effect leg is never claimed.
  # Nothing here changes the verdict or the exit code.
  local cap_bound cap_class="" cap_sev="" cap_action="" cap_warn_json="[]"
  local cap_served_json="[]" cap_declared_json="[]" cap_state
  local -a cap_served_arr=() cap_declared_arr=() cap_default_arr=()
  # The in-effect leg is never claimed, and the sentence that says so is a full
  # sentence on purpose: the owner signed the interface-prose rule on 2027-01-01
  # (docs/STYLE.md), so explanation-class text carries capital, clauses, and a
  # terminal period, and the value slot next to it carries a CLI-owned token.
  local cap_in_effect="DSH does not log the modality list it applied. Route edits take effect only when the harness starts."
  local cap_in_effect_state="Unknown"
  cap_bound="$(cap_bound_id)"
  cap_served_parse "$cap_bound" "$mj"
  cap_declared_parse "$(cap_norm_base "$MODELS_URL")" "$cap_bound"
  if [[ -n "${DSH_DEFAULT_INPUT:-}" ]]; then read -ra cap_default_arr <<< "$DSH_DEFAULT_INPUT"; fi
  case "$CAP_DECLARED_MODE" in
    no-entry|no-list)
      if (( ${#cap_default_arr[@]} > 0 )); then
        cap_declared_arr=("${cap_default_arr[@]}")
      else
        cap_class="declared-default-unknown"
      fi ;;
    ok) read -ra cap_declared_arr <<< "$CAP_DECLARED_LIST" ;;
    *) cap_class="declared-${CAP_DECLARED_MODE}" ;;
  esac
  if [[ -z "$cap_class" ]]; then
    if [[ "$CAP_SERVED_MODE" != ok ]]; then
      cap_class="served-${CAP_SERVED_MODE}"
    else
      local d s found cap_wider=0 cap_narrower=0
      read -ra cap_served_arr <<< "$CAP_SERVED_LIST"
      for d in ${cap_declared_arr[@]+"${cap_declared_arr[@]}"}; do
        found=0
        for s in ${cap_served_arr[@]+"${cap_served_arr[@]}"}; do [[ "$s" == "$d" ]] && found=1; done
        (( found )) || cap_wider=1
      done
      for s in ${cap_served_arr[@]+"${cap_served_arr[@]}"}; do
        found=0
        for d in ${cap_declared_arr[@]+"${cap_declared_arr[@]}"}; do [[ "$d" == "$s" ]] && found=1; done
        (( found )) || cap_narrower=1
      done
      if (( cap_wider )); then cap_class=wider
      elif (( cap_narrower )); then cap_class=narrower
      else cap_class=match; fi
    fi
  fi
  cap_state="$cap_class"
  case "$cap_class" in match|narrower|wider) ;; *) cap_state=unverifiable ;; esac
  case "$cap_class" in
    match) ;;
    narrower)
      cap_sev=prominent
      cap_action="The route declares fewer modalities than the engine reports, so image attachments are refused by DSH before they send. Add the missing modality to the route input list in $PATCH_FILE, then restart DSH (restarting Cherry Studio restarts DSH)." ;;
    wider)
      cap_sev=warning
      cap_action="The route declares a modality the engine does not report, so DSH accepts the attachment and the engine rejects it. Remove it from the route input list or accept the failure; see docs/RUNBOOK.md, capability section." ;;
    *)
      cap_sev=info
      cap_action="The comparison could not be made (class $cap_class); --show-binding prints the binding reasoning." ;;
  esac
  if [[ "$cap_class" != match ]]; then
    # The five fields travel over stdin, one per line, because a heredoc inside
    # a command substitution is a bash parsing trap (unterminated-here-document
    # warning, silently empty output). None of the fields can contain a newline.
    cap_warn_json=$(printf '%s\n%s\n%s\n%s\n%s' "$cap_class" "$cap_sev" "${CAP_SERVED_LIST}" "${CAP_DECLARED_LIST:-}" "$cap_action" \
      | python3 -c 'import sys, json
a = sys.stdin.read().split("\n")
print(json.dumps([{"class": a[0], "severity": a[1], "served": a[2].split() if a[2] else [],
                   "declared": a[3].split() if a[3] else [],
                   "action": a[4] if len(a) > 4 else ""}]))' 2>/dev/null) || cap_warn_json="[]"
  fi
  cap_served_json=$(printf '%s' "${CAP_SERVED_LIST}" | python3 -c 'import sys, json; print(json.dumps(sys.stdin.read().split()))' 2>/dev/null) || cap_served_json="[]"
  cap_declared_json=$(printf '%s' "${CAP_DECLARED_LIST:-}" | python3 -c 'import sys, json; print(json.dumps(sys.stdin.read().split()))' 2>/dev/null) || cap_declared_json="[]"
  if (( show_binding )); then
    c_info "binding: base $(cap_norm_base "$MODELS_URL"), id $cap_bound; served mode $CAP_SERVED_MODE, declared mode $CAP_DECLARED_MODE"
  fi

  if (( json )); then
    # gate_check runs exactly once here (silently); it sets TRIGGER/CAP/MARGIN_LEFT/ROOM.
    local gate_ok=1
    if [[ -n "$prof" ]]; then
      gate_check >/dev/null 2>&1 || gate_ok=0
    fi
    local prof_json="null"
    if [[ -n "$prof" ]]; then
      local gate_json="false"
      (( gate_ok )) && gate_json="true"
      prof_json=$(printf '{"name":"%s","window":%s,"trigger":%s,"cap":%s,"margin_left":%s,"room":%s,"risk":"%s","quality":"%s","cadence":"%s","gate_ok":%s}' \
        "$PF_NAME" "$PF_W" "${TRIGGER:-0}" "${CAP:-0}" "${MARGIN_LEFT:-0}" "${ROOM:-0}" "$PF_RISK" \
        "${PF_QUALITY//\"/\\\"}" \
        "$(cycle_estimate "$PF_W" "$PF_RATIO" "$PF_HEADROOM" "$PF_MAXOUT" "$PF_RETAINRATIO" "$PF_RETAINTAIL")" \
        "$gate_json")
    fi
    local warn_json="[]" warn_classes='{"fatal":0,"informational":0,"other":0}'
    if [[ -n "$elog" && -f "$elog" ]]; then
      # The displayed window is the latest three matching lines; the class counts cover the same window, so the numbers always describe the array shown. Signatures come from facts: fatal = request stuck (act), informational = the slot manager adapting (no action), other = unrecognized (not blessed).
      local -a wlines=()
      mapfile -t wlines < <(grep -aE "$ENGINE_WARN_PATTERN" "$elog" 2>/dev/null | tail -3)
      if (( ${#wlines[@]} > 0 )); then
        warn_json=$(printf '%s\n' "${wlines[@]}" | python3 -c 'import sys,json; print(json.dumps([l.rstrip() for l in sys.stdin]))' 2>/dev/null) || warn_json="[]"
        local nf=0 ni=0 no=0 wl
        for wl in "${wlines[@]}"; do
          if [[ "$wl" =~ $SIGNATURE_2090_FATAL ]]; then nf=$((nf + 1))
          elif [[ "$wl" =~ $SIGNATURE_2090_INFO ]]; then ni=$((ni + 1))
          else no=$((no + 1))
          fi
        done
        warn_classes=$(printf '{"fatal":%d,"informational":%d,"other":%d}' "$nf" "$ni" "$no")
      fi
    fi
    # Verdict mirrors the human branch's conditions exactly: wall != believed, gate failure, wall != profile window, ratio mismatch -> DRIFT. output-cap / KV mismatches are soft warnings, never drift.
    local verdict="ALIGNED"
    local -a drift_reasons=() soft_warnings=()
    if [[ -n "$wall" && -n "$believed" && "$wall" != "$believed" ]]; then
      drift_reasons+=("DSH believes $believed, engine wall is $wall")
      verdict="DRIFT"
    fi
    if [[ -n "$prof" ]]; then
      if (( ! gate_ok )); then
        drift_reasons+=("profile '$PF_NAME' fails the corridor gate")
        verdict="DRIFT"
      else
        [[ "$wall" == "$PF_W" ]] || { drift_reasons+=("engine wall $wall != profile window $PF_W"); verdict="DRIFT"; }
        [[ "$ratio_patch" == "$PF_RATIO" ]] || { drift_reasons+=("patch ratio ${ratio_patch:-none} != profile $PF_RATIO"); verdict="DRIFT"; }
        [[ "$maxtok" == "$PF_MAXOUT" ]] || soft_warnings+=("DSH output cap $maxtok != profile $PF_MAXOUT")
        [[ "$kv_cur" == "$PF_KV" ]] || soft_warnings+=("context memory '$kv_cur' != profile KV_MODE $PF_KV")
      fi
    fi
    local reasons_json="[]" warnings_json="[]"
    reasons_json=$(python3 -c 'import sys,json; print(json.dumps(sys.argv[1:]))' ${drift_reasons[@]+"${drift_reasons[@]}"} 2>/dev/null) || reasons_json="[]"
    warnings_json=$(python3 -c 'import sys,json; print(json.dumps(sys.argv[1:]))' ${soft_warnings[@]+"${soft_warnings[@]}"} 2>/dev/null) || warnings_json="[]"
    printf '{"schema":"corridor-status/v1","wall":%s,"believed":%s,"max_tokens":%s,"ratio_patch":%s,"instance":"%s","kv":"%s","kv_quality":"%s","profile":%s,"verdict":"%s","drift_reasons":%s,"warnings":%s,"engine_warnings":%s,"engine_warning_classes":%s,"capability_state":"%s","capability_class":"%s","capability_served":%s,"capability_declared":%s,"capability_warnings":%s,"capability_in_effect":"%s","capability_in_effect_state":"%s"}\n' \
      "${wall:-null}" "${believed:-null}" "${maxtok:-null}" "${ratio_patch:-null}" \
      "${mid:-}" "$kv_cur" "$(kv_quality_text "$kv_cur")" "$prof_json" \
      "$verdict" "$reasons_json" "$warnings_json" "$warn_json" "$warn_classes" \
      "$cap_state" "$cap_class" "$cap_served_json" "$cap_declared_json" "$cap_warn_json" \
      "$cap_in_effect" "$cap_in_effect_state"
    if [[ "$verdict" == "DRIFT" ]]; then return 1; fi
    return 0
  fi

  printf '\n  %sengine wall (Strata :47831)%s   %s\n' "$C_DIM" "$C_RST" "${wall:-unreachable}"
  printf '  %sDSH believed window (log)%s    %s\n' "$C_DIM" "$C_RST" "${believed:-no request yet}"
  printf '  %sDSH output cap (log)%s         %s\n' "$C_DIM" "$C_RST" "${maxtok:-unknown}"
  printf '  %scompaction ratio (patch)%s     %s\n' "$C_DIM" "$C_RST" "${ratio_patch:-none}"
  printf '  %sinstance%s                     %s\n' "$C_DIM" "$C_RST" "${mid:-unknown}"
  printf '  %scontext memory (KV)%s         %s\n' "$C_DIM" "$C_RST" \
    "$([[ "$kv_cur" == automatic ]] && echo 'automatic (resolves INT8)' || echo "$kv_cur")"
  printf '  %sKV quality%s                   %s\n' "$C_DIM" "$C_RST" "$(kv_quality_text "$kv_cur")"

  local drift=0
  if [[ -n "$wall" && -n "$believed" && "$wall" != "$believed" ]]; then
    c_err "DRIFT: DSH believes $believed, engine wall is $wall — the 2:1 fill signature of a doomed session"
    drift=1
  elif [[ -n "$wall" && -n "$believed" ]]; then
    c_ok "windows agree at $wall"
  fi
  if [[ -n "$prof" ]]; then
    if gate_check; then
      c_ok "gate: trigger $TRIGGER + output $PF_MAXOUT + margin $PF_MARGIN <= $PF_W (left $MARGIN_LEFT)"
      [[ "$wall" == "$PF_W" ]] || { c_err "wall $wall != profile window $PF_W"; drift=1; }
      [[ "$ratio_patch" == "$PF_RATIO" ]] || { c_err "patch ratio ${ratio_patch:-none} != profile $PF_RATIO — run: apply $prof"; drift=1; }
      [[ "$maxtok" == "$PF_MAXOUT" ]] || c_warn "DSH output cap $maxtok != profile $PF_MAXOUT — set it in Cherry Studio's provider config (max output token)"
      [[ "$kv_cur" == "$PF_KV" ]] || c_warn "context memory '$kv_cur' != profile KV_MODE $PF_KV (unwritable tokens: set in Strata UI)"
      [[ -n "$PF_QUALITY" ]] && printf '  %squality note%s  %s\n' "$C_DIM" "$C_RST" "$PF_QUALITY"
    else
      drift=1
    fi
  fi
  if [[ -n "$elog" && -f "$elog" ]]; then
    local warn
    warn=$(grep -aE "$ENGINE_WARN_PATTERN" "$elog" 2>/dev/null | tail -3)
    if [[ -n "$warn" ]]; then
      printf '\n  %sengine log warnings (latest):%s\n' "$C_DIM" "$C_RST"
      printf '%s\n' "$warn" | sed 's/^/    /' | cut -c1-160
      # The fatal signature is the one that means the request is stuck; the informational variants are the slot manager adapting. Say which we saw.
      if grep -aqE "$SIGNATURE_2090_FATAL" <<< "$warn"; then
        printf '    %sFATAL #2090 above — the request is stuck; see RUNBOOK.%s\n' "$C_RED" "$C_RST"
      fi
    fi
  fi
  printf '\n  %smodel capabilities%s\n' "$C_DIM" "$C_RST"
  printf '    engine reports: %s\n' "${CAP_SERVED_LIST:-${CAP_SERVED_MODE}}"
  printf '    on disk:        %s\n' "${CAP_DECLARED_LIST:-${CAP_DECLARED_MODE}}"
  printf '    in effect:      %s\n' "$cap_in_effect"
  case "$cap_class" in
    match) c_ok "route declaration matches the engine report" ;;
    # The prominent line prints to stdout, not through c_err: the capability
    # state never sets the exit code, so it belongs with the status text (the
    # suite contract reads stdout), and the red marker keeps it prominent.
    narrower) printf '  %s✗%s %s\n' "$C_RED" "$C_RST" "$cap_action" ;;
    wider) c_warn "$cap_action" ;;
    *) printf '    %sunverifiable%s %s\n' "$C_DIM" "$C_RST" "$cap_action" ;;
  esac
  c_hr
  if (( drift )); then printf '  verdict: %sDRIFT%s — see the lines above\n' "$C_RED" "$C_RST"; return 1; fi
  printf '  verdict: %sALIGNED%s\n' "$C_GRN" "$C_RST"
}

cmd_resolve() { # cmd_resolve <window> <ratio> <cap> [--kv <mode>] [--json]
  # Pure arithmetic over a hypothetical composition: nothing is written, the
  # engine is probed read-only for the wall, and every number the GUI shows on
  # its custom card comes from here (D1: the card composes no fact of its own).
  # The gate legs mirror gate_check; the fp16 rule reads the same fact apply
  # reads. Matching is a classification, so it is computed here and displayed,
  # never compared in the GUI; when several profiles match the same triple the
  # first in directory order wins, and the shipped set carries no duplicates.
  local window="" ratio="" cap="" kv="" json=0 a
  while [[ $# -gt 0 ]]; do
    a="$1"; shift
    case "$a" in
      --kv) kv="${1:-}"; shift || true ;;
      --json) json=1 ;;
      -*) c_err "resolve: unknown flag '$a'"; exit 2 ;;
      *)
        if   [[ -z "$window" ]]; then window="$a"
        elif [[ -z "$ratio" ]]; then ratio="$a"
        elif [[ -z "$cap" ]]; then cap="$a"
        else c_err "resolve: unexpected argument '$a'"; exit 2
        fi ;;
    esac
  done
  [[ -n "$window" && -n "$ratio" && -n "$cap" ]] || { c_err "usage: $0 resolve <window> <ratio> <cap> [--kv <mode>] [--json]"; exit 2; }
  [[ "$window" =~ ^[0-9]+$ && "$cap" =~ ^[0-9]+$ ]] || { c_err "resolve: window and cap must be non-negative integers"; exit 2; }
  awk -v r="$ratio" 'BEGIN{exit !(r>0 && r<=1)}' || { c_err "resolve: ratio $ratio outside (0,1]"; exit 2; }

  # Matching preset and inherited knobs. The loop reuses load_profile, the
  # sanctioned profile reader; a composition that matches a preset inherits
  # that profile's knobs, otherwise the facts defaults.
  local f match_name="" match_kv="" match_hr="" match_ms="" match_mf="" match_rr="" match_rt="" match_risk=""
  # Matching compares numbers, not spellings: the GUI formats its held ratio
  # with two decimals, so 0.7 arrives as "0.70" while the profile stores
  # "0.7". Normalising both sides through %.10g keeps a preset lit after its
  # own pill is clicked (owner's observation, 2027-01-01).
  local ratio_norm; ratio_norm=$(printf '%.10g\n' "$ratio")
  for f in "$PROFILES_DIR"/*.env; do
    [[ -f "$f" ]] || continue
    load_profile "$f"
    if [[ -z "$match_name" && "$PF_W" == "$window" && "$(printf '%.10g\n' "$PF_RATIO")" == "$ratio_norm" && "$PF_MAXOUT" == "$cap" ]]; then
      match_name="$PF_NAME"; match_kv="$PF_KV"; match_hr="$PF_HEADROOM"; match_ms="$PF_MINSUM"
      match_mf="$PF_MARGIN"; match_rr="$PF_RETAINRATIO"; match_rt="$PF_RETAINTAIL"; match_risk="$PF_RISK"
    fi
  done
  local headroom="${match_hr:-$RESOLVE_DEFAULT_HEADROOM}"
  local minsum="${match_ms:-$RESOLVE_DEFAULT_MINSUM}"
  local floor="${match_mf:-$RESOLVE_DEFAULT_MARGIN_FLOOR}"
  local rr="${match_rr:-$RESOLVE_DEFAULT_RETAIN_RATIO}"
  local rt="${match_rt:-$RESOLVE_DEFAULT_RETAIN_TAIL}"
  local kv_mode="${kv:-${match_kv:-$RESOLVE_DEFAULT_KV}}"

  local trigger room margin_left input_ceiling cycle wall=""
  trigger=$(trigger_for "$window" "$ratio" "$headroom")
  room=$(( window - trigger ))
  margin_left=$(( window - trigger - cap ))
  input_ceiling=$(( window - cap - minsum ))
  cycle=$(cycle_estimate "$window" "$ratio" "$headroom" "$cap" "$rr" "$rt")
  local mj; mj=$(fetch_models_json 2>/dev/null) || mj=""
  if [[ -n "$mj" ]]; then wall=$(json_field "$mj" context_length 2>/dev/null) || wall=""; fi

  # Gate legs, in blunt language. Modal verbs match what the arithmetic proves:
  # "Will fail" only where the CLI owns the equation that fails, plain proven
  # facts elsewhere (docs/STYLE.md interface prose). The live wall is not a
  # gate leg (D13, 2027-01-02): applying is the action that raises the wall,
  # so gating on the pre-apply wall would block the fix. The margin under the
  # wall stays a readout, and a negative margin carries the wall_note below.
  local -a reasons=()
  if ! is_dropdown_value "$window"; then
    reasons+=("Will fail at apply: window $window is not one of Strata's dropdown values ($STRATA_DROPDOWN_VALUES).")
  fi
  (( margin_left >= floor )) || reasons+=("Will fail at the wall: trigger $trigger plus cap $cap leaves margin left $margin_left, below the floor $floor.")
  (( room >= minsum )) || reasons+=("Compaction cannot summarize: room above trigger $room is below the minimum summary tokens $minsum.")
  local gate_ok=1; (( ${#reasons[@]} == 0 )) || gate_ok=0

  local risk_class="safe" risk_confirm=0 risk_statement=""
  # The window slider's accepted values: Strata's dropdown values filtered to
  # the declared range, emitted additively so the GUI can draw a slider that
  # visits only values the engine accepts (owner's observation, 2027-01-01).
  local choices_json="[" cfirst=1 v
  for v in $STRATA_DROPDOWN_VALUES; do
    if [[ "$v" -ge "$RESOLVE_WINDOW_MIN" && "$v" -le "$RESOLVE_WINDOW_MAX" ]]; then
      (( cfirst )) || choices_json+=","
      cfirst=0
      choices_json+="$v"
    fi
  done
  choices_json+="]"
  if [[ "$kv_mode" == "fp16" && "$window" -ge "$FP16_RISK_WINDOW_MIN" ]]; then
    risk_class="experimental-kv"; risk_confirm=1
    risk_statement="FP16 KV at a $window-token window doubles the KV cache memory over the INT8 baseline."
  fi
  # An experimental profile needs the same acknowledgement apply demands, and
  # the sentence that says so is CLI-owned like every other one. The risk
  # fields follow the classification (D13, 2027-01-02): a matched experimental
  # profile is classified experimental and needs confirmation, so the contract
  # never reports "safe" about a configuration apply refuses without
  # acknowledgement. The fp16 rule above keeps its more specific class when
  # both fire.
  if [[ "$match_risk" == "experimental" ]]; then
    risk_confirm=1
    if [[ "$risk_class" == "safe" ]]; then risk_class="experimental"; fi
    if [[ -z "$risk_statement" ]]; then
      risk_statement="This composition matches an experimental profile; the CLI refuses to apply it without acknowledgement."
    fi
  fi
  # The sentences the custom card displays verbatim: why Apply is or is not
  # actionable, the calm gate-pass line, why Save is disabled this wave, and
  # the card's own explanation of where its numbers come from.
  local apply_note="" gate_pass_note="" save_note="" card_note=""
  if (( ! gate_ok )); then
    apply_note="Apply is locked until the values come back inside the gate."
  elif [[ -z "$match_name" ]]; then
    apply_note="This composition matches no saved profile, and Corridor applies saved profiles only."
  else
    apply_note="Apply corridor runs the saved profile $match_name; the CLI re-checks the gate and writes a backup first."
  fi
  if (( gate_ok )); then
    gate_pass_note="Gate passes at these values: the trigger, the cap, and the margin floor all fit inside the window."
  fi
  save_note="Saving a preset needs the provider and model identity this card does not hold, so the button stays disabled until a later wave wires it."
  card_note="Readouts and risk come from the CLI's resolve for these slider values; this card draws no arithmetic. KV mode is $kv_mode; a composition inherits it from the last preset it matched, or from the facts defaults when none matched."

  # The wall note (D13, 2027-01-02): the one explanation the custom card owes
  # a reader who sees a negative margin under the wall. Empty when the margin
  # is zero or positive, or the wall is unknown. Every word and figure is
  # CLI-owned (D1); the two window figures are whole-K because every window
  # value is a whole multiple of 1024, so K is exact rather than a rounding.
  local wall_note=""
  if [[ -n "$wall" && "$wall" -lt "$window" ]]; then
    wall_note="You are asking for a $(fmt_k "$window")-token window, but the engine, the model server Strata runs, can currently hold only $(fmt_k "$wall") tokens. If you apply it anyway, the assistant is left believing it has more room than the engine actually has. The conversation grows past what the engine can hold and chokes at its real ceiling. The rescue summary that compaction would send also goes to that same choked engine, so your session deadlocks with no automatic way out. Two settings must agree before this window is safe: the engine's room, in Strata's context-window dropdown, and the window your assistant believes it has, in Cherry Studio's provider config or DSH's own config. Corridor's apply walks you through the exact steps. Or choose a window the engine can already hold, and change nothing. Do not start a conversation at this window until the two agree."
  fi

  if (( json )); then
    python3 -c '
import json, sys
a = sys.argv[1:]
out = {
    "schema": "corridor-resolve/v1",
    "window": int(a[0]), "ratio": float(a[1]), "cap": int(a[2]),
    "kv_mode": a[3],
    "matching_preset": a[4] or None,
    "trigger": int(a[5]), "room": int(a[6]), "margin_left": int(a[7]),
    "wall": int(a[9]) if a[9] else None,
    "margin_under_wall": (int(a[9]) - int(a[0])) if a[9] else None,
    "input_ceiling": int(a[8]),
    "cycle_estimate": a[10],
    "gate_ok": bool(int(a[11])),
    "gate_reasons": a[40:],
    "risk_class": a[12],
    "risk_confirm_required": bool(int(a[13])),
    "risk_statement": a[14] or None,
    "named_ticks": [
        {"at": float(a[29]), "label": a[30]},
        {"at": float(a[31]), "label": a[32]},
    ],
    "matched_risk": a[33],
    "apply_note": a[34],
    "gate_pass_note": a[35],
    "save_note": a[36],
    "card_note": a[37],
    "wall_note": a[39],
    "inherited": {"headroom": int(a[15]), "min_summary_tokens": int(a[16]),
                  "margin_floor": int(a[17]), "retain_ratio": float(a[18]),
                  "retain_tail": a[19] == "true"},
    "ranges": {
        "window": {"min": int(a[20]), "max": int(a[21]), "step": int(a[22]),
                   "choices": json.loads(a[38])},
        "ratio": {"min": float(a[23]), "max": float(a[24]), "step": float(a[25])},
        "cap": {"min": int(a[26]), "max": int(a[27]), "step": int(a[28])},
    },
}
print(json.dumps(out))
' "$window" "$ratio" "$cap" "$kv_mode" "$match_name" \
      "$trigger" "$room" "$margin_left" "$input_ceiling" \
      "$wall" "$cycle" "$gate_ok" "$risk_class" "$risk_confirm" "$risk_statement" \
      "$headroom" "$minsum" "$floor" "$rr" "$rt" \
      "$RESOLVE_WINDOW_MIN" "$RESOLVE_WINDOW_MAX" "$RESOLVE_WINDOW_STEP" \
      "$RESOLVE_RATIO_MIN" "$RESOLVE_RATIO_MAX" "$RESOLVE_RATIO_STEP" \
      "$RESOLVE_CAP_MIN" "$RESOLVE_CAP_MAX" "$RESOLVE_CAP_STEP" \
      "$RESOLVE_RATIO_TICK_1" "$RESOLVE_RATIO_TICK_1_LABEL" \
      "$RESOLVE_RATIO_TICK_2" "$RESOLVE_RATIO_TICK_2_LABEL" \
      "$match_risk" "$apply_note" "$gate_pass_note" "$save_note" "$card_note" \
      "$choices_json" \
      "$wall_note" \
      ${reasons[@]+"${reasons[@]}"}
  else
    printf '%s\n' "resolve window=$window ratio=$ratio cap=$cap (kv $kv_mode, inherited from ${match_name:-facts defaults})"
    printf '  trigger             %s\n' "$trigger"
    printf '  room above trigger  %s\n' "$room"
    printf '  margin left         %s\n' "$margin_left"
    if [[ -n "$wall" ]]; then
      printf '  margin under wall   %s\n' "$(( wall - window ))"
    else
      printf '  margin under wall   unknown: the engine is unreachable, so the wall is unknown.\n'
    fi
    printf '  input ceiling       %s\n' "$input_ceiling"
    printf '  estimated cycle     ~%s tokens\n' "$cycle"
    printf '  gate                %s\n' "$( (( gate_ok )) && printf ok || printf FAIL )"
    printf '  risk                %s\n' "$risk_class"
    printf '  matching preset     %s\n' "${match_name:-none}"
    local line
    for line in ${reasons[@]+"${reasons[@]}"}; do
      printf '  %s%s%s\n' "$C_RED" "$line" "$C_RST"
    done
    if [[ -n "$risk_statement" ]]; then
      printf '  %s%s%s\n' "$C_YEL" "$risk_statement" "$C_RST"
    fi
    if [[ -n "$wall_note" ]]; then
      printf '\n  %s%s%s\n' "$C_YEL" "$wall_note" "$C_RST"
    fi
  fi
  (( gate_ok )) || return 1
  return 0
}

cmd_apply() { # cmd_apply <profile> [--dry-run] [--verify-only] [--skip-poll] [--i-know-risks]
  local prof="" dry=0 verify_only=0 skip_poll=0 know=0 a
  for a in "$@"; do
    case "$a" in
      --dry-run) dry=1 ;;
      --verify-only) verify_only=1 ;;
      --skip-poll) skip_poll=1 ;;
      --i-know-risks) know=1 ;;
      -*) c_die "unknown flag '$a' (see: $0 help)" ;;
      *) prof="$a" ;;
    esac
  done
  [[ -n "$prof" ]] || c_die "usage: $0 apply <profile> [--dry-run] [--verify-only] [--skip-poll] [--i-know-risks]"
  load_profile "$prof"
  banner
  printf '\n  profile: %s%s%s  (%s)\n' "$C_BLD" "$PF_NAME" "$C_RST" "$PF_NOTE"
  [[ -n "$PF_QUALITY" ]] && printf '  quality: %s\n' "$PF_QUALITY"
  gate_check || c_die "profile '$PF_NAME' fails the corridor gate — nothing was written"
  c_ok "gate: W=$PF_W trigger=$TRIGGER cap=$CAP margin_left=$MARGIN_LEFT room=$ROOM"
  if [[ "$PF_RISK" == "experimental" && $know -eq 0 ]]; then
    c_die "profile '$PF_NAME' is experimental — re-run with --i-know-risks after reading profiles/$prof.env"
  fi
  if [[ "$PF_KV" == "fp16" && "$PF_W" -ge "$FP16_RISK_WINDOW_MIN" && $know -eq 0 ]]; then
    c_die "FP16 KV at W=$PF_W doubles cache memory on an already-strained card — re-run with --i-know-risks"
  fi
  [[ -f "$PATCH_FILE" ]] || c_die "patch file not found: $PATCH_FILE"

  local inst m1 backup_dir tmp
  IF_MODEL="$PF_MODEL"
  inst=$(find_instance_file) || inst=""
  m1=$( [[ -n "$inst" ]] && mtime_of "$inst" || echo 0 )

  if (( dry )); then
    printf '\n  %sDRY RUN — planned changes:%s\n' "$C_YEL" "$C_RST"
    printf '    patch  : replace managed block in %s\n' "$PATCH_FILE"
    render_block | sed 's/^/      /'
    if [[ -n "$inst" && $verify_only -eq 0 ]]; then
      printf '    strata : %s  --max-context → %s\n' "$inst" "$PF_W"
    else
      printf '    strata : NOT WRITTEN (--verify-only) — pick %s in Strata dropdown, then Unload → Load\n' "$PF_W"
    fi
    printf '    cherry studio (manual if needed): contextWindow=%s, max output token=%s, then restart DSH\n' "$PF_DSH_W" "$PF_MAXOUT"
    return 0
  fi

  # pristine baseline on first apply
  if [[ ! -d "$BASELINE_DIR/pristine" ]]; then
    c_info "first apply: capturing pristine baseline…"
    cmd_snapshot pristine
  fi
  mkdir -p "$LOG_DIR/backups"
  backup_dir="$LOG_DIR/backups/$(ts)"
  mkdir -p "$backup_dir/instances"
  cp "$PATCH_FILE" "$backup_dir/cordis.patch.yml"
  [[ -n "$inst" ]] && cp "$inst" "$backup_dir/instances/"
  c_ok "backups in $backup_dir"

  tmp=$(mktemp)
  render_block > "$tmp"
  write_block "$tmp"; rm -f "$tmp"
  c_ok "compaction policy written (patchReload: live — no DSH restart needed)"

  if [[ -n "$inst" && $verify_only -eq 0 ]]; then
    if edit_instance_max_context "$inst" "$PF_W" "$m1"; then
      c_ok "instance file updated: --max-context $PF_W"
      # our own write just moved the mtime; re-arm the guard so the KV write below is not refused as a "concurrent edit" (stale-mtime race)
      m1=$(mtime_of "$inst")
      apply_kv_mode "$inst" "$m1"
    fi
  elif [[ -n "$inst" ]]; then
    c_warn "--verify-only: Strata files untouched — set Strata dropdown to $PF_W yourself"
  fi

  printf '\n  %smanual step:%s in Strata click %sUnload%s then %sLoad%s for this model (no control API exists).\n' "$C_BLD" "$C_RST" "$C_BLD" "$C_RST" "$C_BLD" "$C_RST"
  if (( skip_poll )); then
    c_info "poll skipped; re-run '$0 status' after the reload to confirm"
  else
    poll_for_wall "$PF_W" "$POLL_SECS"
  fi

  local believed
  believed=$(read_log_field 'request/context' contextWindow 2>/dev/null) || believed=""
  if [[ -n "$believed" && "$believed" != "$PF_DSH_W" ]]; then
    c_warn "DSH still believes $believed (last logged request). The gateway does not expose context_length, so this number lives in Cherry Studio's provider config:"
    c_info "    set contextWindow=$PF_DSH_W and max output token=$PF_MAXOUT there, then restart DSH."
    c_info "    (compaction policy is already live; only the window needs the restart.)"
  fi
  printf '\n'
  # apply's contract is "I wrote what I could"; a DRIFT verdict here is expected until the Strata reload lands and DSH's next request re-resolves the window.
  cmd_status "$prof" || c_warn "DRIFT above — expected until the Strata reload lands; re-run '$0 status' after"
}

cmd_snapshot() { # cmd_snapshot [tag]
  local tag="${1:-pristine}"
  banner
  [[ -f "$PATCH_FILE" ]] || c_die "patch file not found: $PATCH_FILE"
  mkdir -p "$BASELINE_DIR/$tag/instances"
  cp "$PATCH_FILE" "$BASELINE_DIR/$tag/cordis.patch.yml"
  local f
  for f in "$INSTANCES_DIR"/*.json; do
    [[ -f "$f" ]] && cp "$f" "$BASELINE_DIR/$tag/instances/"
  done
  c_ok "captured baseline '$tag' (patch + $(find "$BASELINE_DIR/$tag/instances" -maxdepth 1 -type f 2>/dev/null | wc -l) instance files)"
  if git_do add baseline/"$tag" && git_do commit -m "corridor baseline: $tag" && git_do tag -f "$tag"; then
    c_ok "committed and tagged '$tag' in git"
  else
    c_warn "git commit/tag skipped (files are on disk under baseline/$tag)"
  fi
}

cmd_revert() { # cmd_revert [--to <tag>] [--verify-only] [--skip-poll]
  local to="" verify_only=0 skip_poll=0 a
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --to) to="${2:-}"; shift 2 ;;
      --to=*) to="${1#--to=}"; shift ;;
      --verify-only) verify_only=1; shift ;;
      --skip-poll) skip_poll=1; shift ;;
      *) to="$1"; shift ;;
    esac
  done
  if [[ -z "$to" ]]; then
    # The old tag check (`git_do tag --list pristine | grep -qx pristine`) was dead code: git_do swallows all output (>/dev/null 2>&1), so grep always read nothing. The directory is the real source of truth — snapshot and auto-capture always create it alongside the tag.
    if [[ -d "$BASELINE_DIR/pristine" ]]; then to="pristine"
    else to="shipped"; fi
  fi
  banner
  load_profile "$to"   # shipped/known-good.env resolves via SHIPPED_DIR
  IF_MODEL="$PF_MODEL"
  printf '  reverting to: %s%s%s\n' "$C_BLD" "$to" "$C_RST"
  gate_check || c_die "baseline '$to' fails the corridor gate — refusing"
  [[ -f "$PATCH_FILE" ]] || c_die "patch file not found: $PATCH_FILE"

  mkdir -p "$LOG_DIR/backups"
  local backup_dir
  backup_dir="$LOG_DIR/backups/revert-$(ts)"
  mkdir -p "$backup_dir"
  cp "$PATCH_FILE" "$backup_dir/cordis.patch.yml"

  if [[ -f "$BASELINE_DIR/$to/cordis.patch.yml" ]]; then
    cp "$BASELINE_DIR/$to/cordis.patch.yml" "$PATCH_FILE"
    c_ok "restored cordis.patch.yml from baseline '$to'"
  elif [[ "$to" == "shipped" ]]; then
    local tmp; tmp=$(mktemp)
    render_block > "$tmp"; write_block "$tmp"; rm -f "$tmp"
    c_ok "restored managed block from shipped known-good values"
  else
    c_die "no baseline '$to' found (looked in $BASELINE_DIR/$to)"
  fi

  local inst m1
  inst=$(find_instance_file) || inst=""
  m1=$( [[ -n "$inst" ]] && mtime_of "$inst" || echo 0 )
  if [[ -n "$inst" ]]; then
    if [[ -f "$BASELINE_DIR/$to/instances/$(basename "$inst")" && $verify_only -eq 0 ]]; then
      cp "$BASELINE_DIR/$to/instances/$(basename "$inst")" "$inst"
      c_ok "restored instance file from baseline '$to'"
    elif [[ $verify_only -eq 0 ]]; then
      if edit_instance_max_context "$inst" "$PF_W" "$m1"; then
        c_ok "instance file set to --max-context $PF_W"
        m1=$(mtime_of "$inst")   # re-arm: our own write moved the mtime
        apply_kv_mode "$inst" "$m1"
      fi
    else
      c_warn "--verify-only: Strata untouched — set dropdown to $PF_W yourself"
    fi
  fi
  if (( ! skip_poll )); then
    printf '\n  %smanual step:%s Unload then Load in Strata, then this tool polls for the new wall.\n' "$C_BLD" "$C_RST"
    poll_for_wall "$PF_W" "$POLL_SECS"
  fi
  printf '\n'
  cmd_status "$to" || c_warn "DRIFT above — re-run '$0 status' once the reload lands and a new request is logged"
}

cmd_watch() { # cmd_watch [seconds]
  local secs="${1:-60}" s f e o1 o2 p1 p2
  f=$(discover_session_log)
  [[ -n "$f" && -f "$f" ]] || c_die "no session log found (set CORRIDOR_SESSION_LOG)"
  e=$(discover_engine_log 2>/dev/null) || e=""
  o1=$(mktemp); o2=$(mktemp)
  banner
  printf '\n  watching %s s for request/context + compaction events and engine warnings…\n' "$secs"
  tail -n 0 -F "$f" 2>/dev/null | grep --line-buffered -aE '"request/context"|"compaction/' > "$o1" &
  p1=$!
  if [[ -n "$e" && -f "$e" ]]; then
    tail -n 0 -F "$e" 2>/dev/null | grep --line-buffered -aE "$WATCH_PATTERN" > "$o2" &
    p2=$!
  else
    p2=""
  fi
  sleep "$secs"
  kill "$p1" 2>/dev/null
  [[ -n "$p2" ]] && kill "$p2" 2>/dev/null
  wait 2>/dev/null
  if [[ -s "$o1" || -s "$o2" ]]; then
    printf '\n  %ssession log:%s\n' "$C_DIM" "$C_RST"
    cut -c1-200 "$o1" | sed 's/^/    /'
    if [[ -s "$o2" ]]; then
      printf '  %sengine log:%s\n' "$C_DIM" "$C_RST"
      cut -c1-160 "$o2" | sed 's/^/    /'
    fi
  else
    printf '\n  %sno new request/context or compaction events in %ss%s\n' "$C_DIM" "$secs" "$C_RST"
    c_info "send a message in DSH, or run '$0 status' to read the last logged state"
  fi
  rm -f "$o1" "$o2"
}

usage() {
  cat <<EOF
$(printf '%s' "${C_BLD}strata-dsh-corridor${C_RST}") — switch Strata↔DSH context corridors without hunting settings.

  $0 list                     profiles + gate math
  $0 list --json              machine-readable profiles (GUI contract)
  $0 status [profile]         live 4-way verdict: engine wall, DSH believed window,
                               output cap, compaction ratio (+ engine warnings)
  $0 status [profile] --json  machine-readable verdict (GUI contract)
  $0 status [profile] --show-binding  print which route bound to the engine and why
  $0 resolve <window> <ratio> <cap> [--kv mode] [--json]
                               pure arithmetic for a hypothetical composition:
                               trigger, room, margins, input ceiling, cycle
                               estimate, gate legs, risk class, matching preset,
                               and the slider ranges the GUI draws from.
                               Exits 1 when the gate fails. Writes nothing.
  $0 apply <profile> [flags]  write compaction policy + Strata instance context,
                               verify both sides
  $0 revert [--to tag]        restore baseline (default: pristine, else shipped)
  $0 snapshot [tag]           capture current state as a git-tagged baseline
  $0 watch [seconds]          tail session + engine logs after a change

  apply/revert flags:
    --dry-run        print planned changes, write nothing
    --verify-only    never write Strata files; you click the dropdown yourself
    --skip-poll      do not wait for the engine reload
    --i-know-risks   unlock experimental profiles

  config layers (highest precedence first):
    1. CORRIDOR_* env overrides (tests): CORRIDOR_DSH_HOME, CORRIDOR_PATCH_FILE,
       CORRIDOR_STRATA_DATA, CORRIDOR_STRATA_INSTALL, CORRIDOR_MODELS_JSON,
       CORRIDOR_MODELS_URL, CORRIDOR_SESSION_LOG, CORRIDOR_ENGINE_LOG,
       CORRIDOR_PROFILES_DIR, CORRIDOR_POLL_SECS, CORRIDOR_NO_GIT,
       CORRIDOR_BASELINE_DIR, CORRIDOR_LOG_DIR, CORRIDOR_INSTANCES_DIR,
       CORRIDOR_FACTS_DIR, CORRIDOR_USER_OVERRIDES
    2. user overrides file: ~/.config/strata-dsh-corridor/user-overrides.env
       (written by the GUI or by hand; holds this machine's paths, ports, logs)
    3. facts/*.env in the repo (generic defaults; the app stays host-agnostic)

  profiles may declare KV_MODE: automatic|int8 are verified writable on this
  machine (automatic = omit --kv, Strata resolves INT8); fp16/fp8/q4/k8-v4 are
  UI-set values the tool verifies but never writes. fp16 at W>=262144 needs
  --i-know-risks (doubles cache memory).

  docs: README.md · docs/INVARIANT.md · docs/RUNBOOK.md
EOF
}

cmd="${1:-help}"; shift || true
case "$cmd" in
  list) cmd_list "$@" ;;
  status|doctor) cmd_status "$@" ;;
  resolve) cmd_resolve "$@" ;;
  apply) cmd_apply "$@" ;;
  revert) cmd_revert "$@" ;;
  snapshot) cmd_snapshot "${1:-pristine}" ;;
  watch) cmd_watch "${1:-60}" ;;
  help|-h|--help) usage ;;
  *) usage; exit 2 ;;
esac
