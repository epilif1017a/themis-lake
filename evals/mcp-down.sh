#!/usr/bin/env bash
#
# evals/mcp-down.sh — remove the themis-lake eval container.

set -euo pipefail

EVAL_CONTAINER="${EVAL_CONTAINER:-themis-lake-eval}"

docker rm -f "$EVAL_CONTAINER" >/dev/null 2>&1 \
  && echo "✓ removed $EVAL_CONTAINER" \
  || echo "· no $EVAL_CONTAINER container running"
