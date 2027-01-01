# shellcheck shell=bash
# corridor-common.sh — shared helpers for strata-dsh-corridor. Sourced by strata-dsh-corridor.sh and by test-corridor.sh. Keep it dependency-light: bash, grep, awk, sed, python3 (JSON only).

# ---------------------------------------------------------------- palette

# The palette is consumed by the sourcing script, not this file; standalone analysis cannot see cross-file use, hence the disable.
# shellcheck disable=SC2034
if [[ -t 1 ]]; then
  C_BLD=$'\033[1m'; C_DIM=$'\033[2m'; C_RED=$'\033[31m'
  C_GRN=$'\033[32m'; C_YEL=$'\033[33m'; C_RST=$'\033[0m'
else
  C_BLD=''; C_DIM=''; C_RED=''; C_GRN=''; C_YEL=''; C_RST=''
fi

# ---------------------------------------------------------------- logging

c_info() { printf '  %s\n' "$*"; }
c_ok()   { printf '  %s✓%s %s\n' "$C_GRN" "$C_RST" "$*"; }
c_warn() { printf '  %s!%s %s\n' "$C_YEL" "$C_RST" "$*"; }
c_err()  { printf '  %s✗%s %s\n' "$C_RED" "$C_RST" "$*" >&2; }
c_die()  { c_err "$*"; exit 1; }
c_hr()   { printf '  %s──────────────────────────────────────────────────────────────%s\n' "$C_DIM" "$C_RST"; }
ts()     { date '+%Y%m%d-%H%M%S'; }

# ---------------------------------------------------------------- files

mtime_of() { stat -c %Y "$1" 2>/dev/null || echo 0; }

# Decompress a session log whether or not it is zstd-compressed (tests use plain files).
cat_log() {
  local f="$1"
  if head -c 4 "$f" 2>/dev/null | od -An -tx1 2>/dev/null | tr -d ' \n' | grep -q '28b52ffd'; then
    zstdcat -q "$f" 2>/dev/null
  else
    cat "$f"
  fi
}

# ---------------------------------------------------------------- models API

# fetch_models_json — the engine's ground truth. Tests point CORRIDOR_MODELS_JSON at a file; live runs curl the serving endpoint (MODELS_URL from facts/overrides).
fetch_models_json() {
  if [[ -n "${MODELS_JSON:-}" && -f "${MODELS_JSON:-}" ]]; then
    cat "$MODELS_JSON"
  elif [[ -n "${STRATA_API_KEY:-}" ]]; then
    # The engine may demand a key (401 without one). When the operator has
    # supplied STRATA_API_KEY (environment or user-overrides.env), send it as
    # a bearer token; engines that do not demand a key ignore the header.
    curl -s -m "${CURL_TIMEOUT:-5}" -H "Authorization: Bearer ${STRATA_API_KEY}" "${MODELS_URL:-}" 2>/dev/null
  else
    curl -s -m "${CURL_TIMEOUT:-5}" "${MODELS_URL:-}" 2>/dev/null
  fi
}

json_field() { # json_field <json> <key> → first "key": "string" or "key": number
  local k="$2" s
  s=$(printf '%s' "$1" | grep -oE "\"$k\"[[:space:]]*:[[:space:]]*\"[^\"]*\"" | head -1)
  if [[ -n $s ]]; then printf '%s' "$s" | sed -E 's/.*:[[:space:]]*"([^"]*)".*/\1/'; return 0; fi
  s=$(printf '%s' "$1" | grep -oE "\"$k\"[[:space:]]*:[[:space:]]*[0-9]+" | head -1)
  if [[ -n $s ]]; then printf '%s' "$s" | grep -oE '[0-9]+$'; return 0; fi
  return 1
}

# ---------------------------------------------------------------- corridor math

# trigger_for <W> <ratio> <headroom> → floor(min(W*ratio, W-headroom))
trigger_for() {
  awk -v w="$1" -v r="$2" -v h="$3" 'BEGIN { t = int(w * r); t2 = w - h; if (t2 < t) t = t2; printf "%d", t }'
}

# is_dropdown_value <W> → 0 if W is one of Strata's conversation-context options (values from facts/environment.env: STRATA_DROPDOWN_VALUES)
is_dropdown_value() {
  local v
  for v in ${STRATA_DROPDOWN_VALUES:-}; do
    [[ "$1" == "$v" ]] && return 0
  done
  return 1
}

# kv_quality_text <token|automatic> → relative quality sentence for display. Text from facts/models.env (KV_QUALITY_* variables). Per-token quality is unaffected by WHERE experts/KV live (same weights, same math); KV precision is a mild attention-approximation axis, and the hard quality failure is a crash, not a slower token. The KV_QUALITY_* variables are required facts (the CLI refuses without them); no in-code fallbacks, so no fact lives in two layers.
kv_quality_text() {
  case "$1" in
    automatic) echo "$KV_QUALITY_AUTOMATIC" ;;
    int8)      echo "$KV_QUALITY_INT8" ;;
    fp16)      echo "$KV_QUALITY_FP16" ;;
    fp8)       echo "$KV_QUALITY_FP8" ;;
    k8-v4)     echo "$KV_QUALITY_K8V4" ;;
    q4)        echo "$KV_QUALITY_Q4" ;;
    *)         echo "unknown KV token ($1)" ;;
  esac
}

# cycle_estimate <W> <ratio> <headroom> <maxout> <retainRatio> <retainTail> → "NNK": estimated session growth between compactions (checkpoint + kept tail assumed ≈ tail budget + 4K summary). Fewer, less-frequent compactions = less cumulative summary loss; this is the relative-quality knob on the DSH side.
cycle_estimate() {
  awk -v w="$1" -v r="$2" -v h="$3" -v o="$4" -v rr="$5" -v rt="$6" 'BEGIN {
    t = int(w * r); t2 = w - h; if (t2 < t) t = t2;
    tail = (rt == "true") ? rr * (w - o) : 4096;
    printf "%.0fK", (t - tail - 4096) / 1000
  }'
}
