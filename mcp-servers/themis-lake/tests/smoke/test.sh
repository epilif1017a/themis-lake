#!/usr/bin/env bash
# Smoke-test the themis-lake MCP server by speaking JSON-RPC over stdio.
# Usage:
#   ./test.sh             # runs against `cargo run --release` in mcp-servers/themis-lake/
#   ./test.sh docker      # runs against the docker image
#                         # (build first from repo root: docker build -t themis-lake -f mcp-servers/themis-lake/Dockerfile .)
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MANIFEST="$SCRIPT_DIR/../../Cargo.toml"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../../.." && pwd)"

if [[ "${1:-}" == "docker" ]]; then
  CONFIG_FILE="${THEMIS_CONFIG:-$HOME/.themis/config}"
  if [[ ! -f "$CONFIG_FILE" ]]; then
    echo "$CONFIG_FILE not found — run \`themis config set --repo … --branch … --themis-git-token …\` first" >&2
    exit 1
  fi
  CMD=(docker run --rm -i --env-file "$CONFIG_FILE" themis-lake)
else
  export THEMIS_SOURCE=local
  export THEMIS_LOCAL_ROOT="$REPO_ROOT"
  CMD=(cargo run --quiet --release --manifest-path "$MANIFEST")
fi

# Walk the protocol: initialize → list+call each tool → list resources.
read -r -d '' SESSION <<'JSON' || true
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test.sh","version":"0"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"answer_from_wiki","arguments":{}}}
{"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":"themis://wiki/standards/data_modeling"}}
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"hello_world_with_python","arguments":{"name":"World"}}}
{"jsonrpc":"2.0","id":6,"method":"resources/list"}
JSON

printf '%s\n' "$SESSION" | "${CMD[@]}" 2>/dev/null
