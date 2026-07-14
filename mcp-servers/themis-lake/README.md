# mcp-server (themis-lake)

[Model Context Protocol](https://modelcontextprotocol.io/) server, written in Rust on top of [`rmcp`](https://crates.io/crates/rmcp). Exposes two MCP primitives — **tools** and **resources** — over either stdio JSON-RPC (default) or streamable HTTP.

The production image is published to [GHCR](https://github.com/epilif1017a/themis-lake/pkgs/container/themis-lake) at `ghcr.io/epilif1017a/themis-lake:latest`; end users don't need to build it locally. Most consumers wire it in via [`themis mcp configure`](../../cli/README.md#themis-mcp-configure) — the CLI writes a `docker run --env-file ~/.themis/config ghcr.io/epilif1017a/themis-lake:latest` command into each MCP host's config file, and docker lazy-pulls the image on first use.

The rest of this README covers **how to build, run, and hack on the server itself** — useful for contributors and forkers. For a first-time user quickstart, see the [root README](../../README.md).

---

## Table of contents

- [Why Rust with embedded Python?](#why-rust-with-embedded-python)
- [For end users — add this to your AI client](#for-end-users--add-this-to-your-ai-client)
- [Layout](#layout)
- [Configuration](#configuration)
- [Tools](#tools)
- [Resources](#resources)
- [Build](#build)
- [Run](#run)
- [Tests](#tests)
- [Deploy as a Databricks App](#deploy-as-a-databricks-app)

---

## Why Rust with embedded Python?

Rust is the shell — a fast, memory-safe, single-binary MCP server with minimal startup overhead over stdio. Python is embedded in-process via [PyO3](https://pyo3.rs/) so tools can reach into the lakehouse / data / AI library ecosystem (pyspark, pandas, `databricks-sdk`, ML libraries) where Rust bindings are missing or lag behind upstream. The alternative — shelling out to a Python subprocess — was rejected on process-lifecycle and IPC grounds; PyO3 keeps everything in one container with one interpreter.

See [`hello_world_with_python.rs`](src/tools/hello_world_with_python.rs) for the worked pattern and [CONTRIBUTING.md → Embedding Python](CONTRIBUTING.md#embedding-python-or-other-languages) for the add-a-new-Python-tool checklist.

## For end users — add this to your AI client

If you already installed the `themis` CLI (see the [root README quickstart](../../README.md#quickstart--opencode--ollama-in-five-minutes)), one command wires the server into any supported MCP host. The image lazy-pulls from GHCR on first launch — nothing else to install.

Pick the host that matches your setup — Claude Code, opencode, VS Code Copilot Chat, or all three via `--target all`:

```bash
# Claude Code
themis mcp configure --target claude   --transport stdio --include themis-lake

# opencode
themis mcp configure --target opencode --transport stdio --include themis-lake

# VS Code Copilot Chat
themis mcp configure --target copilot  --transport stdio --include themis-lake

# All three at once
themis mcp configure --target all      --transport stdio --include themis-lake
```

Each command writes a `docker run --env-file ~/.themis/config ghcr.io/epilif1017a/themis-lake:latest` entry into that host's MCP config, in the dialect the host expects. Restart the client (or reload its MCP servers) and the tools + resources listed below appear inside your session.

## Layout

```text
mcp-servers/themis-lake/
├── Cargo.toml
├── Dockerfile
├── CONTRIBUTING.md
├── mcp.toml
├── src/
│   ├── main.rs
│   ├── config.rs
│   ├── source/
│   ├── resources/
│   └── tools/
│       ├── mod.rs
│       ├── python.rs
│       ├── answer_from_wiki.rs
│       └── hello_world_with_python.rs
├── python/
│   ├── pyproject.toml
│   └── themis_tools/
├── databricks-app/
│   ├── app.yaml.tmpl
│   └── app-config.json.tmpl
└── tests/
    ├── mcp_integration.rs
    └── smoke/test.sh
```

| Path | Purpose |
| --- | --- |
| `Cargo.toml`, `Dockerfile` | Rust crate manifest and multi-stage image build. |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | How to add a new tool. |
| `mcp.toml` | Manifest consumed by `themis mcp configure`. |
| `src/main.rs` | `ThemisServer`: `ServerHandler` + `#[tool_router]` dispatch. |
| `src/config.rs` | Env-driven config + source initialisation. |
| `src/source/` | Content backend (GitHub or Local) + snapshot cache. |
| `src/resources/` | MCP resources loaded from `wiki/**.md`. |
| `src/tools/` | One Rust module per tool. |
| `src/tools/python.rs` | PyO3 site loader shared by Python-backed tools. |
| `src/tools/answer_from_wiki.rs`, `hello_world_with_python.rs` | Shipped tools. |
| `python/pyproject.toml` | PyPI deps (e.g. `cowsay`) — uv-managed sibling project. |
| `python/themis_tools/` | Package importable from Rust via `site.addsitedir`. |
| [`databricks-app/`](databricks-app/) | Templates rendered at package-time for the Databricks App deploy path — `app.yaml.tmpl` becomes the app's runtime manifest, `app-config.json.tmpl` becomes the `databricks apps create/update --json` body that wires the secret grant. |
| `tests/mcp_integration.rs` | JSON-RPC end-to-end tests. |
| `tests/smoke/test.sh` | Manual stdio smoke test. |

The server does not bundle `wiki/` into the image. At runtime it reads Markdown from a configured git branch via the **content source** layer in [`src/source/`](src/source/). The default backend is GitHub (`raw.githubusercontent.com` for reads, the git trees API for listings); a `Local` backend exists for tests and local dev against a working tree.

## Configuration

| Env var | Purpose |
| --- | --- |
| `THEMIS_SOURCE` | `github` (default) or `local`. |
| `THEMIS_GIT_OWNER` | GitHub owner. Required for `github`. |
| `THEMIS_GIT_REPO` | GitHub repo. Required for `github`. |
| `THEMIS_GIT_BRANCH` | Branch to read from. Required for `github`. |
| `THEMIS_GIT_TOKEN` | PAT with `Contents: read`. Required for `github` — server fails fast at startup if missing. |
| `THEMIS_LOCAL_ROOT` | Repo root path. Required for `local`. |
| `THEMIS_CACHE_TTL_SECS` | Interval between background snapshot refreshes. Default `1800`. |
| `THEMIS_PYTHON_SITE` | Python site directory for the embedded interpreter. |
| `THEMIS_TRANSPORT` | `stdio` (default) or `http`. Selects the MCP transport at startup. Hosted deployments (Databricks Apps, any container-hosted MCP endpoint) use `http`; local Docker / CLI wiring uses `stdio`. |
| `THEMIS_HTTP_HOST` | Interface to bind when `THEMIS_TRANSPORT=http`. Default `0.0.0.0`. |
| `THEMIS_HTTP_PORT` | Port to bind when `THEMIS_TRANSPORT=http`. Default `8000` — matches Databricks Apps' documented listener. |

The expected delivery path for the four `THEMIS_GIT_*` vars is the shared `~/.themis/config` file managed by `themis config set`:

```bash
themis config set \
  --repo myorg/themis-lake \
  --branch master \
  --themis-git-token ghp_...
```

The CLI and the MCP server then read the same file — the CLI via its own loader, the server via `docker run --env-file ~/.themis/config` (wired by `themis mcp configure`). There are no `THEMIS_GIT_*` defaults in the image; running the container without `--env-file` fails fast at startup.

## Tools

| Tool | Description |
| --- | --- |
| `answer_from_wiki` | Single entry point into the wiki. No args returns the root `index`; `paths: ["<section>/index", ...]` returns section indexes; `paths: ["<section>/<topic>", ...]` returns topic content. Paths are canonical (lowercase, no `.md`); legacy `.md`-suffixed and mixed-case inputs are still accepted. |
| `hello_world_with_python` | *Reference / demo tool.* Greets a name via an embedded Python module (PyO3) that depends on the [`cowsay`](https://pypi.org/project/cowsay/) PyPI package. Kept in-tree as a worked example of calling Python — including third-party deps — from Rust in-process; safe to remove in a fork. |

Example `answer_from_wiki` call:

```jsonc
// request
{
  "name": "answer_from_wiki",
  "arguments": { "paths": ["standards/naming", "standards/layering"] }
}

// response (shape)
{
  "content": [
    { "type": "text", "text": "# Naming\n..." },
    { "type": "text", "text": "# Layering (bronze/silver/gold)\n..." }
  ]
}
```

Omitting `paths` returns the wiki's root `index` — a good default for "where do I start?" prompts.

All tools are pure Rust and live inside this crate. To add a new one, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Resources

Every `*.md` file under `wiki/` (on the configured branch) becomes an MCP resource at `themis://wiki/<relative path without extension>`. For example, `wiki/standards/naming.md` becomes `themis://wiki/standards/naming`.

Hosts that support MCP resources (Claude Code, Claude Desktop) can list and fetch them directly; the `answer_from_wiki` tool is the alternative entry point for clients that only surface tools.

## Build

### Local (Rust + uv)

The Python tool needs its sibling project's `.venv` to exist before the Rust tests can find `cowsay` and the `themis_tools` package.

One-time (and whenever `python/pyproject.toml` changes):

```bash
cd mcp-servers/themis-lake/python && uv sync && cd -
```

Build the binary:

```bash
cargo build --release --manifest-path mcp-servers/themis-lake/Cargo.toml
```

The binary lands at [`mcp-servers/themis-lake/target/release/themis-lake`](target/release/themis-lake).

The Rust loader auto-discovers `python/.venv/lib/pythonX.Y/site-packages` during tests, and respects `THEMIS_PYTHON_SITE` if set.

> [!IMPORTANT]
> PyO3 links `libpython` at build time, so a Python interpreter must be on `PATH` and its minor version must match the runtime Python (the Dockerfile pins this via `PYTHON_IMAGE`).

### Docker

The Dockerfile expects to be invoked **from the repo root** (so the build context includes `skills/` and `wiki/`):

```bash
docker build -t themis-lake -f mcp-servers/themis-lake/Dockerfile .
```

The image is built in three stages:

| Stage | Purpose |
| --- | --- |
| `rust-builder` | Compiles the Rust binary against the same Python image that ships at runtime (so `libpython` matches). |
| `py-builder` | Uses [uv](https://docs.astral.sh/uv/) to install `themis_tools` + PyPI deps into a self-contained `/opt/python-site` directory. |
| `runtime` | Copies the binary and Python site dir into a slim `python:3.14` base. |

The wiki is **not** baked into the image — its Markdown is pulled from GitHub at runtime (filtered to `wiki/**.md`; skills, agents, and instructions are handled by the CLI, not the server) against the repo + branch supplied via `THEMIS_GIT_OWNER` / `THEMIS_GIT_REPO` / `THEMIS_GIT_BRANCH` (typically via `docker run --env-file ~/.themis/config`).

## Run

The **binary** (local or Docker) and the **content source** (`local` or `github`) are orthogonal — pick each independently. All four combinations work:

| # | Binary | Source | When to use |
| --- | --- | --- | --- |
| 1 | Local | Local | Fastest dev loop against your working tree. |
| 2 | Local | GitHub | Verify what a deployed server will actually see (e.g. a feature branch). |
| 3 | Docker | GitHub | Production shape. |
| 4 | Docker | Local | Run the production binary against an unpushed branch. |

### 1. Local binary + local source

Reads `wiki/**.md` straight from your working tree (same content filter as the GitHub backend — skills/agents/instructions are ignored). No GitHub token, no docker.

```bash
THEMIS_SOURCE=local \
THEMIS_LOCAL_ROOT="$PWD" \
mcp-servers/themis-lake/target/release/themis-lake
```

### 2. Local binary + GitHub source

Useful for testing against a feature branch before building an image.

```bash
THEMIS_SOURCE=github \
THEMIS_GIT_OWNER=epilif1017a \
THEMIS_GIT_REPO=themis-lake \
THEMIS_GIT_BRANCH=master \
THEMIS_GIT_TOKEN=ghp_... \
mcp-servers/themis-lake/target/release/themis-lake
```

### 3. Docker + GitHub source (production shape)

The image bakes `THEMIS_SOURCE=github`; all four `THEMIS_GIT_*` values (owner, repo, branch, token) come in at runtime from `~/.themis/config`:

```bash
docker run --rm -i --env-file "$HOME/.themis/config" themis-lake
```

`themis mcp configure --target <host> --transport stdio --include themis-lake` writes that exact invocation into the host's MCP config, expanding `${HOME}` at write time so the JSON is portable across hosts but pinned to the user's home directory.

### 4. Docker + local source

Useful for running the production binary against an unpushed branch. Bind-mount the repo and override the source env vars at run time:

```bash
docker run --rm -i \
  -e THEMIS_SOURCE=local \
  -e THEMIS_LOCAL_ROOT=/repo \
  -v "$PWD:/repo:ro" \
  themis-lake
```

### Python tool requirement

Tools backed by an embedded Python module (e.g. `hello_world_with_python`) need `THEMIS_PYTHON_SITE` to point at a directory containing the `themis_tools` package and its PyPI deps:

| Runtime | How `THEMIS_PYTHON_SITE` is resolved |
| --- | --- |
| **Docker** | Pre-set to `/app/python-site` in the image. No action needed. |
| **Local binary via `cargo test`** | Auto-discovers `python/.venv/lib/pythonX.Y/site-packages` — run `uv sync` once in `python/`. |
| **Local binary directly** | Set it yourself, e.g. `THEMIS_PYTHON_SITE=mcp-servers/themis-lake/python/.venv/lib/python3.14/site-packages`. |

> [!NOTE]
> If `THEMIS_PYTHON_SITE` points at a missing directory, `site.addsitedir` silently no-ops and Python-backed tools fail on first call rather than at startup. Pure-Rust tools (`answer_from_wiki`, resources) work fine without it.

Most clients (Claude Code, Copilot Chat, opencode, …) spawn the command themselves over stdio — see the [CLI README](../../cli/README.md) for how to wire it in.

## Tests

```bash
cargo test --release --manifest-path mcp-servers/themis-lake/Cargo.toml
```

This runs both unit tests (per tool) and the integration suite in [`tests/mcp_integration.rs`](tests/mcp_integration.rs), which spawns the binary and drives a real MCP session. Every tool is required to have both — see [CONTRIBUTING.md](CONTRIBUTING.md).

For a manual end-to-end check:

```bash
# Against `cargo run --release`
mcp-servers/themis-lake/tests/smoke/test.sh

# Against the docker image
mcp-servers/themis-lake/tests/smoke/test.sh docker
```

## Deploy as a Databricks App

Databricks Apps is the hosted target for lakehouse users — the deployed server is discoverable from AI Playground / Genie / any Databricks-hosted MCP client, and SSO is handled by the workspace. The GHCR image is *not* used here: the Apps runtime is a managed Ubuntu 22.04 + Python 3.11 environment with no BYO-container path, so we build a **matching artifact** (Rust binary + Python site-packages linked against the same libpython/glibc as the Apps runtime) and deploy that instead.

### Prerequisites

- Docker with **linux/amd64 emulation enabled**. On Apple Silicon, plain QEMU emulation segfaults rustc during the build — enable Rosetta in Docker Desktop (Settings → General → "Use Rosetta for x86/amd64 emulation") or the equivalent VZ Rosetta option in Rancher Desktop.
- `databricks` CLI installed and authenticated (`databricks auth login --host https://<workspace>`).
- A GitHub PAT with `Contents: read` for the wiki source repo — this becomes `THEMIS_GIT_TOKEN` inside the deployed app, stored in a Databricks secret scope.

### One-command deploy

```bash
make mcp-databricks-deploy \
  APP_NAME=mcp-themis-lake \
  VERSION=0.1.0
```

The target prompts silently on the TTY for the GitHub PAT when it needs one — so day-to-day you can leave `THEMIS_GIT_TOKEN` out of the command and just paste it when asked. Pass it inline (`THEMIS_GIT_TOKEN=ghp_...`) when running non-interactively (CI, wrapper scripts). Press Enter at the prompt to reuse the existing secret without rotating it — useful on routine redeploys.

The target is idempotent — safe to re-run — and does the whole pipeline in one shot:

1. Build the `mcp-databricks-builder` Dockerfile stage (Ubuntu 22.04 + Python 3.11) and extract the binary + `python-site/` from it.
2. Package them with a rendered `app.yaml` into a tarball under `target/databricks-app/`.
3. Ensure the Databricks secret scope + secret exist (upserts the secret when a new token is supplied via env or prompt; reuses the existing secret when the prompt is skipped, so routine redeploys don't need the token at all).
4. Create the app (or update it in place) with a `resources` block that grants `valueFrom: themis-git-token` in `app.yaml` read access to the secret.
5. `databricks sync` the artifact into the caller's workspace home under `/Users/<you>/<app-name>/` and grant the app's Service Principal `CAN_READ` on that folder — Databricks then copies the source into its own build area under the SP's home.
6. Trigger a `SNAPSHOT` deploy and wait for `SUCCEEDED`.

Once deployed, the server URL is available via `databricks apps get <app-name>` (look at the `url` field). MCP clients call `<url>/mcp` — the same path shape `serve_http` mounts locally.

### Verify

```bash
APP_URL=$(databricks apps get mcp-themis-lake -o json | jq -r .url)
TOKEN=$(databricks auth token -o json | jq -r .access_token)

curl -fsS -X POST "$APP_URL/mcp" \
  -H "Authorization: Bearer $TOKEN" \
  -H 'content-type: application/json' \
  -H 'accept: application/json, text/event-stream' \
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"smoke","version":"0"}}}'
```

Streamable-HTTP requires the two follow-up calls (`notifications/initialized`, then `tools/list`) using the session id from the `Mcp-Session-Id` response header — `make mcp-databricks-smoke` runs that same handshake against a container built from the deploy artifact locally.

### Rotating the GitHub PAT

Re-run the deploy — the target will prompt for the new token, or you can pass it inline:

```bash
make mcp-databricks-deploy APP_NAME=mcp-themis-lake VERSION=0.1.1
# ...enter the new PAT at the prompt

# or, non-interactively:
make mcp-databricks-deploy APP_NAME=mcp-themis-lake VERSION=0.1.1 THEMIS_GIT_TOKEN=ghp_new...
```

The Databricks secret is updated in place; the app doesn't need to be recreated. On the next deploy the app picks up the new value.

### CI

The [`deploy-mcp-as-databricks-app`](../../.github/workflows/deploy-mcp-as-databricks-app.yml) workflow is a `workflow_dispatch`-only runner that does the same thing from GitHub Actions. Required repo secrets:

| Secret | Purpose |
| --- | --- |
| `DATABRICKS_TOKEN` | Service-principal PAT the workflow authenticates with. |
| `THEMIS_GIT_TOKEN` | The GitHub PAT the deployed server reads its wiki with. Rotating this in the workflow (and re-running it) rotates the secret in Databricks. |

Inputs at dispatch time: `workspace_host` (required, no default — no workspace is hardcoded), `app_name`, `version`, and optional `git_owner` / `git_repo` / `git_branch` (fall back to the workflow's own repo + ref when left blank).

### Local smoke test of the packaged artifact

```bash
make mcp-databricks-smoke
```

Builds the same linux/amd64 artifact CI produces, runs it in a fresh Ubuntu 22.04 container against this repo as a local wiki, and drives an `initialize` → `notifications/initialized` → `tools/list` handshake. It fails loudly if the packaged binary or `python-site/` doesn't work end-to-end — catching packaging bugs before a workspace deploy.

### Why an amd64-only artifact

PyO3 links `libpython` at build time, so the artifact is ABI-locked to whatever Python + glibc it was built against. The Apps runtime is Ubuntu 22.04 + Python 3.11; the `mcp-databricks-builder` Dockerfile stage matches that exactly (rather than the `python:3.14-slim-bookworm` base the GHCR image uses) so the binary loads without a "wrong libpython" crash on Apps. That's why the Makefile guards `mcp-databricks-package` against non-amd64 platforms — a native arm64 build wouldn't run on Databricks.
