#!/usr/bin/env bash
# Basic usage examples for the `themis` CLI.
#
# All commands fetch from a GitHub branch — `git` must be on PATH and
# the network must be reachable. Adjust `--repo` / `--branch` for your
# own fork or feature branch.

set -e

REPO=epilif1017a/themis-lake
BRANCH=master

echo "=== Example 1: Install all skills locally for Claude ==="
themis install skills --repo "$REPO" --branch "$BRANCH" --target claude

echo ""
echo "=== Example 2: Install specific skills only ==="
themis install skills --repo "$REPO" --branch "$BRANCH" --target claude \
  --include create-table \
  --include create-metric

echo ""
echo "=== Example 3: Install into a different working directory ==="
themis install skills --repo "$REPO" --branch "$BRANCH" --target claude \
  --dir ~/my-other-project

echo ""
echo "=== Example 4: Install instructions (appends to CLAUDE.md) ==="
themis install instructions --repo "$REPO" --branch "$BRANCH" \
  --target claude --force

echo ""
echo "=== Example 5: Install every asset kind into every local target ==="
themis install all --repo "$REPO" --branch "$BRANCH" --target all

echo ""
echo "=== Example 6: Install skills into a Databricks Genie Code workspace (remote) ==="
themis install skills --repo "$REPO" --branch "$BRANCH" \
  --scope remote --target geniecode

echo ""
echo "=== Example 7: Wire the themis-lake MCP server into opencode.json ==="
themis mcp configure --repo "$REPO" --branch "$BRANCH" \
  --target opencode --transport stdio --include themis-lake

echo ""
echo "Done! Check the respective directories for installed assets."
