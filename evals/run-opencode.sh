#!/usr/bin/env bash
#
# evals/run-opencode.sh — the promptfoo `exec` provider entrypoint.
#
# Runs a single non-interactive opencode session against the eval-scoped
# config (Ollama model + remote themis-lake MCP on 127.0.0.1:8000) and prints
# the assistant's text answer to stdout, which promptfoo then asserts on.
#
# The model is fixed in evals/opencode.json; edit it there to change models.
#
# OPENCODE_TIMEOUT bounds a single opencode run (seconds; default 600, 0 = off).
# On timeout the run is killed and this script exits non-zero so promptfoo
# marks the test failed instead of hanging forever.
#
# Usage: bash evals/run-opencode.sh "<prompt>"

set -euo pipefail

PROMPT="${1:-}"
if [ -z "$PROMPT" ]; then
  echo "usage: bash evals/run-opencode.sh \"<prompt>\"" >&2
  exit 2
fi

# Run from this script's directory so opencode picks up evals/opencode.json.
cd "$(dirname "$0")"

MODEL="${OPENCODE_MODEL:-}"
OPENCODE_TIMEOUT="${OPENCODE_TIMEOUT:-600}"
# Log verbosity for the opencode run. Defaults to INFO; the Makefile sets this
# from LOG_LEVEL so promptfoo and opencode share one level. opencode's
# --log-level wants an upper-case level (DEBUG/INFO/WARN/ERROR), so normalise it.
OPENCODE_LOG_LEVEL="$(printf '%s' "${OPENCODE_LOG_LEVEL:-INFO}" | tr '[:lower:]' '[:upper:]')"

# Build the command incrementally so an unset model doesn't leave an empty
# array to expand (macOS bash 3.2 errors on that under `set -u`).
oc_cmd=(opencode run --agent eval --auto --log-level "$OPENCODE_LOG_LEVEL" --print-logs --format json)
if [ -n "$MODEL" ]; then
  oc_cmd+=(--model "ollama/${MODEL}")
fi
oc_cmd+=("$PROMPT")

# Portable timeout: GNU coreutils `timeout`/`gtimeout` if available, else a
# perl `alarm` fallback (perl ships with macOS, where `timeout` does not).
run_opencode() {
  if [ "$OPENCODE_TIMEOUT" = "0" ]; then
    "${oc_cmd[@]}"
  elif command -v timeout >/dev/null 2>&1; then
    timeout "$OPENCODE_TIMEOUT" "${oc_cmd[@]}"
  elif command -v gtimeout >/dev/null 2>&1; then
    gtimeout "$OPENCODE_TIMEOUT" "${oc_cmd[@]}"
  else
    perl -e 'my $t = shift; alarm $t; exec @ARGV or die "exec failed: $!\n";' \
      "$OPENCODE_TIMEOUT" "${oc_cmd[@]}"
  fi
}

set +e
raw="$(run_opencode)"
rc=$?
set -e
if [ "$rc" -ne 0 ]; then
  echo "run-opencode.sh: opencode failed or timed out (exit $rc) after ${OPENCODE_TIMEOUT}s" >&2
fi

# Set OPENCODE_DEBUG=1 to dump the raw opencode payload to stderr — useful for
# confirming the JSON shape the jq filters below rely on.
if [ -n "${OPENCODE_DEBUG:-}" ]; then
  printf '=== run-opencode.sh raw payload ===\n%s\n=== end payload ===\n' "$raw" >&2
fi

# Emit a compact <tool_trace> block so behavior assertions can verify which
# tools the assistant actually invoked. opencode --format json emits a JSONL
# event stream (one JSON object per line), so we slurp (-s) it into an array
# and recursively scan every object whose "type" mentions "tool" (or that
# carries a tool-name field) for the tool name — e.g. a tool_use event carries
# .part.tool = "themis-lake_answer_from_wiki". We read ONLY structured tool-call
# parts (never the raw text), so a tool name echoed in the prompt can't create
# a false positive.
tool_names="$(printf '%s' "$raw" | jq -rs '
  [ .[] | .. | objects
    | select(
        ((.type? // "" | tostring) | test("tool"; "i"))
        or has("tool") or has("toolName") or has("tool_name")
      )
    | (.tool? // .toolName? // .tool_name? // .name? // empty)
    | tostring
  ] | map(select(. != "" and . != "null")) | unique | .[]
' 2>/dev/null || true)"
tool_trace=""
if [ -n "$tool_names" ]; then
  while IFS= read -r t; do
    [ -n "$t" ] && tool_trace+="<tool_trace>${t}(</tool_trace>"$'\n'
  done <<EOF
$tool_names
EOF
fi

# Concatenate the assistant's answer text. opencode streams the answer as one
# or more `{"type":"text","part":{"text":"…"}}` events in the JSONL stream, so
# we slurp (-s) the whole stream and join the .part.text of every text event.
# Falls back to the raw payload if the shape is unexpected so assertions still
# see something rather than an empty string.
answer="$(printf '%s' "$raw" | jq -rs '
  [ .[]
    | select((.type? // "") == "text")
    | (.part.text? // .text? // empty)
  ] | join("\n")
' 2>/dev/null || printf '%s' "$raw")"

# The graded output = tool trace + the assistant's final answer.
output="${tool_trace}${answer}"
printf '%s' "$output"

# Exit policy: promptfoo treats a non-zero exit as a *provider error* and throws
# the result away instead of grading it. opencode can exit non-zero for benign
# reasons (e.g. the model attempts a denied plan/question action under an
# adversarial prompt) while still having produced a perfectly gradeable answer.
# So: if we extracted any output, succeed and let the assertions judge it; only
# propagate a hard failure when opencode failed AND left us nothing to grade
# (a true timeout/crash), so those still surface as errors rather than silently
# passing on empty output.
if [ -n "$output" ]; then
  exit 0
fi
exit "$rc"
