#!/usr/bin/env bash
#
# evals/mcp-up.sh — (re)start the themis-lake MCP server as a local Docker
# container in HTTP mode on 127.0.0.1:8000, then block until it answers an
# MCP `initialize` handshake. Idempotent: an existing eval container is
# removed first.

set -euo pipefail

EVAL_CONTAINER="${EVAL_CONTAINER:-themis-lake-eval}"
EVAL_PORT="${EVAL_PORT:-8000}"
# Build the image locally from the current source rather than pulling GHCR
# `:latest`: the published image targets linux/amd64 (mismatched on Apple
# Silicon) and may predate the HTTP transport, which makes it exit in stdio
# mode with "connection closed: initialize request". A local `runtime` build
# is native-arch and always matches the checked-out source.
EVAL_IMAGE="${EVAL_IMAGE:-themis-lake:eval}"
THEMIS_CONFIG="${THEMIS_CONFIG:-$HOME/.themis/config}"
MCP_URL="http://127.0.0.1:${EVAL_PORT}/mcp"

if [ ! -f "$THEMIS_CONFIG" ]; then
  echo "✗ $THEMIS_CONFIG not found — run preflight (make evals-up) first." >&2
  exit 1
fi

# Build the runtime image if it isn't already present. Docker layer caching
# keeps re-runs fast; force a rebuild with `docker rmi themis-lake:eval`.
if ! docker image inspect "$EVAL_IMAGE" >/dev/null 2>&1; then
  echo "→ building $EVAL_IMAGE (native arch) from mcp-servers/themis-lake/Dockerfile"
  docker build \
    --target runtime \
    -t "$EVAL_IMAGE" \
    -f mcp-servers/themis-lake/Dockerfile .
fi

echo "→ (re)starting $EVAL_CONTAINER from $EVAL_IMAGE on 127.0.0.1:$EVAL_PORT"
docker rm -f "$EVAL_CONTAINER" >/dev/null 2>&1 || true
docker run -d \
  --name "$EVAL_CONTAINER" \
  -p "127.0.0.1:${EVAL_PORT}:8000" \
  -e THEMIS_TRANSPORT=http \
  -e THEMIS_HTTP_HOST=0.0.0.0 \
  -e THEMIS_HTTP_PORT=8000 \
  --env-file "$THEMIS_CONFIG" \
  "$EVAL_IMAGE" >/dev/null

echo "→ waiting for MCP initialize on $MCP_URL"
init_body='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"evals-mcp-up","version":"0"}}}'
for _ in $(seq 1 60); do
  code="$(curl -s -o /dev/null -w '%{http_code}' \
    -H 'Content-Type: application/json' \
    -H 'Accept: application/json, text/event-stream' \
    -d "$init_body" "$MCP_URL" 2>/dev/null || true)"
  if [ "$code" = "200" ]; then
    echo "✓ themis-lake MCP up at $MCP_URL"
    exit 0
  fi
  sleep 1
done

echo "✗ MCP server did not become ready — check 'docker logs $EVAL_CONTAINER'." >&2
exit 1
