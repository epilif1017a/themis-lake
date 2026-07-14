# mcp-server (ai-dev-kit)

Thin Docker wrapper around the [Databricks AI Dev Kit](https://github.com/databricks-solutions/ai-dev-kit/tree/main/databricks-mcp-server) MCP server. No abstraction on top of the upstream — the image clones the upstream repo at a pinned tag, installs its two packages into an isolated venv, and runs `run_server.py` over stdio.

---

## Table of contents

- [What this gives you](#what-this-gives-you)
- [Version tracking](#version-tracking)
- [Getting the image](#getting-the-image)
- [Run](#run)
- [Cutting a release](#cutting-a-release-upstream-bump)

---

## What this gives you

Once wired into your AI client, the upstream Databricks AI Dev Kit exposes tools for interacting with a Databricks workspace directly from your agent session. Broadly:

- **Unity Catalog lookups** — browse catalogs, schemas, tables, and volumes; inspect columns, tags, and lineage without leaving the chat.
- **SQL warehouse queries** — run read queries against a SQL warehouse and get results back inline.
- **Workspace + notebook ops** — list, read, and manage workspace files, jobs, clusters, and DBFS content.
- **Vector search & Genie** — query vector indexes and Databricks Genie spaces.

See the [upstream README](https://github.com/databricks-solutions/ai-dev-kit/tree/main/databricks-mcp-server) for the authoritative tool list — this wrapper adds no tools of its own, only OAuth token minting and platform pinning (see [Run](#run)).

## Version tracking

The wrapper's image tag matches the upstream `AI_DEV_KIT_REF` in the [`Dockerfile`](./Dockerfile) exactly — grep for it to see the current pin. The image is published to `ghcr.io/epilif1017a/themis-lake/ai-dev-kit` by the [`release-mcp-ai-dev-kit`](../../.github/workflows/release-mcp-ai-dev-kit.yml) workflow on every `ai-dev-kit-v*` tag push; the workflow verifies the two match before publishing.

See [upstream releases](https://github.com/databricks-solutions/ai-dev-kit/releases) for change history.

## Getting the image

End users don't need to build anything — `docker run` will pull the image from GHCR on first launch. If you're iterating on the Dockerfile locally, build with:

```bash
docker build -t ai-dev-kit-mcp mcp-servers/ai-dev-kit/
```

To pin a different upstream release for a local build:

```bash
docker build --build-arg AI_DEV_KIT_REF=v0.1.13 -t ai-dev-kit-mcp mcp-servers/ai-dev-kit/
```

> [!NOTE]
> The Dockerfile pins both build and runtime stages to `linux/amd64` because `plutoprint` (a transitive dependency of `databricks-tools-core`) only ships prebuilt wheels for that architecture. On Apple Silicon and other arm64 hosts the container runs under Rosetta / QEMU emulation — fine for an I/O-bound MCP server but slower than native.

## Run

The server speaks MCP over stdio and expects `DATABRICKS_HOST` + `DATABRICKS_TOKEN` in its env. The `mcp.toml` in this folder wraps a credential resolver into a single `sh -c` invocation: it reads a profile name from `~/.themis/config`, calls the host [`databricks` CLI](https://docs.databricks.com/dev-tools/cli/) to mint a fresh OAuth token from that profile, then execs `docker run` with the resolved values — so short-lived OAuth tokens refresh per session.

### Prerequisites

- `databricks` CLI installed and the profile authenticated (`databricks auth login --profile <name>`).
- Docker daemon reachable.
- The `themis` CLI installed (see [`cli/`](../../cli/README.md)).

### Wire it up

The image auto-pulls from GHCR on first launch. Store the profile name once, then configure whichever host(s) you use:

```bash
themis config set --databricks-profile my-profile
```

```bash
# opencode
themis mcp configure --target opencode --transport stdio --include ai-dev-kit

# Claude Code
themis mcp configure --target claude   --transport stdio --include ai-dev-kit

# VS Code Copilot Chat
themis mcp configure --target copilot  --transport stdio --include ai-dev-kit

# All three at once
themis mcp configure --target all      --transport stdio --include ai-dev-kit
```

`themis config set` stores the profile name in `~/.themis/config` alongside the GitHub token used by the themis-lake server. The generated MCP entry sources that file at launch, so the MCP host doesn't need `DATABRICKS_CONFIG_PROFILE` in its own environment.

### Startup timeout — a note for opencode users

> [!WARNING]
> **Symptom:** opencode marks the server dead within ~5 seconds of first launch, before it ever sees `initialize` complete.
>
> **Cause:** the Rosetta / QEMU cold-start on Apple Silicon. opencode defaults MCP request timeouts to 5 s, and the amd64-emulated container needs ~30 s to boot FastMCP under emulation.
>
> **Fix:** `mcp.toml` sets `timeout = 60000` (60 s) on the stdio transport. Claude Code and VS Code aren't affected — their MCP clients don't enforce a startup timeout, and the CLI drops the `timeout` field in their dialects. On native `linux/amd64` hosts the override is effectively a no-op.

### Under the hood

The generated `sh -c "..."` boils down to:

```bash
set -a; . ~/.themis/config; set +a

H=$(databricks auth describe --profile "$DATABRICKS_CONFIG_PROFILE" \
    | sed -n 's|.*host: *\(https://[^ ]*\).*|\1|p' | head -1)

T=$(databricks auth token --profile "$DATABRICKS_CONFIG_PROFILE" \
    | sed -n 's/.*"access_token": *"\([^"]*\)".*/\1/p')

exec docker run --rm -i --platform linux/amd64 \
  -e DATABRICKS_HOST="$H" \
  -e DATABRICKS_TOKEN="$T" \
  ghcr.io/epilif1017a/themis-lake/ai-dev-kit:latest
```

`sed` parses the `databricks` CLI's stable output shape — no `jq` dependency.

> [!TIP]
> Prefer passing a token directly? The upstream image also accepts `-e DATABRICKS_HOST=... -e DATABRICKS_TOKEN=...` verbatim — just edit `mcp.toml` to drop the wrapper.

## Cutting a release (upstream bump)

The wrapper image tracks the upstream `AI_DEV_KIT_REF` exactly, so "bumping the upstream ref" and "cutting a release" are the same action. Pick a version from [upstream releases](https://github.com/databricks-solutions/ai-dev-kit/releases) and run:

```bash
make release-ai-dev-kit VERSION=<x.y.z>   # e.g. 0.1.13
```

That opens a PR on `release/ai-dev-kit-v<x.y.z>` that bumps the Dockerfile's `ARG AI_DEV_KIT_REF=` line to `v<x.y.z>` (if it isn't already). On merge the [`release-mcp-ai-dev-kit`](../../.github/workflows/release-mcp-ai-dev-kit.yml) workflow:

1. Verifies the pin matches.
2. Publishes `ghcr.io/<owner>/<repo>/ai-dev-kit:v<x.y.z>` and `:latest`.
3. Smoke-tests the image.
4. Pushes the `ai-dev-kit-v<x.y.z>` tag.
