# themis (CLI)

A Rust CLI that ships skills, instructions, agents, and MCP-server wiring from a GitHub branch into AI assistants — Claude Code, Copilot Chat, opencode, or Databricks Genie Code.

Two verbs, with disjoint surfaces:

- **`themis install`** — copies file assets into per-target folders and appends rules to `CLAUDE.md` / `AGENTS.md`. No JSON editing.
- **`themis mcp configure`** — merges each `mcp-servers/*/mcp.toml` into the target's MCP JSON config (`.mcp.json`, `.vscode/mcp.json`, `opencode.json`).

Both verbs share the same source contract: pass `--repo owner/repo` and `--branch <name>` and the CLI shallow-clones `https://github.com/<owner>/<repo>` at that branch into a tempdir.

Both flags are required — there is no default branch, so a fork on `main` cannot accidentally read from an upstream `master`. No local-path source is supported — push your branch to GitHub and point the CLI at it.

---

## Table of contents

- [Prerequisites](#prerequisites)
- [Install](#install)
- [Configuring the source](#configuring-the-source)
- [`themis install`](#themis-install)
- [`themis mcp configure`](#themis-mcp-configure)
- [Source](#source)
- [Genie Code remote](#genie-code-remote)
- [Examples](#examples)
- [Project layout](#project-layout)

---

## Prerequisites

| Tool | When it's needed |
| --- | --- |
| `curl`, `tar`, `uname` | Required by the installer itself. |
| `git` | Required at runtime — every `install` / `mcp configure` call shallow-clones the source repo (see [Source](#source)). |
| `databricks` CLI | Only if you use `--target geniecode` (Databricks Genie Code uploads). |
| Docker | Only if you launch the themis-lake or ai-dev-kit MCP server images locally. |

## Install

Pre-built binary from the latest GitHub Release. The installer is a small Bash script — [read `install.sh`](install.sh) before piping to `bash` if you're cautious. It only writes to `~/.themis/bin`, seeds `~/.themis/config`, and prints a one-line `PATH` export if needed; it does **not** touch shell rc files.

The canonical repo (`epilif1017a/themis-lake`) is public, so no token is needed:

```sh
curl -fsSL https://raw.githubusercontent.com/epilif1017a/themis-lake/master/cli/install.sh | bash
```

The script detects your OS/arch (macOS x86_64/arm64, Linux x86_64/arm64; Windows users should grab the `.zip` from the Releases page), drops `themis` into `~/.themis/bin`, and prints a one-line `PATH` export if that directory isn't on `PATH` yet.

Installing from a **private fork** — export a GitHub PAT with `Contents: read` first, and set `THEMIS_REPO` so the installer looks in your fork rather than the canonical repo:

```sh
export GITHUB_TOKEN=ghp_...
curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" \
  https://raw.githubusercontent.com/<owner>/<repo>/master/cli/install.sh \
  | THEMIS_REPO=<owner>/<repo> bash
```

### Environment overrides

| Variable | Purpose |
| --- | --- |
| `GITHUB_TOKEN` | GitHub PAT — only required when installing from a private fork. |
| `THEMIS_REPO` | `owner/repo` to install from (default `epilif1017a/themis-lake`). Forks point this at themselves. |
| `THEMIS_VERSION` | Release tag to install (default `latest`). |
| `THEMIS_INSTALL_DIR` | Where to put the binary (default `~/.themis/bin`). |

### Pin a version

The installer defaults to `latest` — check [Releases](https://github.com/epilif1017a/themis-lake/releases) for the current `cli-v*` tag:

```sh
curl -fsSL https://raw.githubusercontent.com/epilif1017a/themis-lake/master/cli/install.sh \
  | THEMIS_VERSION=v0.1.0 bash
```

### Build from source

With a Rust toolchain:

```sh
cargo install --path cli
```

The binary is named `themis`.

### Uninstall

Remove the binary + config, then any MCP entries the CLI wrote:

```sh
rm -rf ~/.themis
```

Remaining MCP entries can be cleaned by hand from `~/.claude.json` / `opencode.json` / `.vscode/mcp.json`, or by re-running `themis mcp configure --force` after removing the include lists.

## Configuring the source

Every install / configure call needs a `(repo, branch)` pair. To avoid passing them on every invocation, the CLI resolves the pair in this order — **highest precedence first**:

1. CLI flags: `--repo OWNER/REPO --branch NAME`.
2. Environment: `THEMIS_REPO`, `THEMIS_BRANCH`.
3. `~/.themis/config` (written by `themis config set`).

If none of the above produces both values, `themis install` / `themis mcp configure` exits with a hint pointing at `themis config set`. There is no built-in default — a fork that didn't configure itself cannot silently read from upstream.

`~/.themis/config` is an env-file (lines of `KEY=VALUE`, blanks and `#`-prefixed comments allowed). It stores:

| Key | Purpose |
| --- | --- |
| `THEMIS_GIT_OWNER` / `THEMIS_GIT_REPO` / `THEMIS_GIT_BRANCH` | The source repo the CLI clones from. |
| `THEMIS_GIT_TOKEN` | GitHub PAT. Consumed by the **themis-lake MCP server at runtime** (via `docker run --env-file`) to fetch the wiki. The CLI itself doesn't use it for cloning — clones fall through to your local `git` config / SSH. |
| `DATABRICKS_CONFIG_PROFILE` | Optional. Read by the [`ai-dev-kit` MCP wrapper](../mcp-servers/ai-dev-kit/README.md) to mint fresh OAuth tokens per session. |
| `THEMIS_GENIECODE_WORKSPACE_BASE` | Optional. Workspace path prefix for `themis install --target geniecode` uploads (default `/Workspace`). |

One-time setup (if you didn't use the `curl` installer, or you want to point at a different fork/branch). `--databricks-profile` and `--geniecode-workspace-base` are only relevant if you use the ai-dev-kit MCP server or the geniecode install target respectively:

```sh
themis config set \
  --repo myorg/themis-lake \
  --branch master \
  --themis-git-token ghp_... \
  --databricks-profile my-profile \
  --geniecode-workspace-base /Workspace/Users/me
```

Show current defaults plus any env overrides (the token is redacted):

```sh
themis config show
```

Print the config file path (for hand-editing):

```sh
themis config path
```

## `themis install`

```text
themis install <skills|instructions|agents|all> \
  [--repo <owner/repo>] [--branch <name>] \
  [--scope local|remote] \
  [--target claude|copilot|opencode|geniecode|all] \
  [--include <name>]... \
  [--dir <target-directory>] \
  [--user] [--force]
```

### Install flags

| Flag | Purpose |
| --- | --- |
| `--repo <OWNER/REPO>` | GitHub repository to pull from. Optional when set in env (`THEMIS_REPO`) or in `~/.themis/config`. |
| `--branch <NAME>` | Branch to clone. Optional when set in env (`THEMIS_BRANCH`) or in `~/.themis/config`. No built-in default. |
| `--target <NAME>` | Which target(s) to install into; defaults to `all` (every local target). `geniecode` is remote-only — see [Genie Code remote](#genie-code-remote). |
| `--scope local\|remote` | Whether to write to local folders (default) or push to a remote workspace. Only `geniecode` implements `remote`; passing `--scope remote` with any other target errors out. |
| `--include <NAME>` | Install only specific assets by exact name; can be passed multiple times. |
| `--dir <PATH>` | Target directory for local installs (defaults to current directory). Ignored when `--user` is set. |
| `--user` | Install into the assistant's user-profile folder instead of the repo (`~/.claude/`, the VS Code user dir, `~/.config/opencode/`). Not supported by remote targets. |
| `--force` | Overwrite existing rules files (`CLAUDE.md`, `AGENTS.md`) when appending. |

### Targets

| Target | Local (no `--user`) | Local (`--user`) | Remote |
| --- | --- | --- | --- |
| `claude` | `<repo>/.claude/{skills,agents}/...` + `CLAUDE.md` | `~/.claude/...` | *not yet implemented* |
| `copilot` | `<repo>/.github/{skills,instructions,agents}/...` | `<vscode-user>/...` | *not yet implemented* |
| `opencode` | `<repo>/.opencode/{skills,agents}/...` + `AGENTS.md` | `~/.config/opencode/...` | *not yet implemented* |
| `geniecode` | *n/a* | *not supported* | `databricks workspace import` (see [Genie Code remote](#genie-code-remote)) |

The default `--target all` fans out across every local target. Passing `--user` skips Genie Code (it has no user-profile concept).

### Where instructions land

| Target | Instructions file |
| --- | --- |
| Claude | Appended to `.claude/CLAUDE.md`. |
| Copilot | Written under `.github/instructions/`. |
| Opencode | Appended to `AGENTS.md` at the repo root. |
| Genie Code | Appended to `<workspace_base>/.assistant_workspace_instructions.md` (see [Genie Code remote](#genie-code-remote)). |

## `themis mcp configure`

```text
themis mcp configure \
  [--repo <owner/repo>] [--branch <name>] \
  --transport <stdio|http> \
  [--target claude|copilot|opencode|all] \
  [--include <name>]... \
  [--dir <target-directory>] \
  [--user] [--force]
```

### Transports

| Transport | Reads from `mcp.toml` | Use case |
| --- | --- | --- |
| `stdio` | `[transport.stdio]` | Production — launch the server over stdio (e.g. Docker). |
| `http` | `[transport.http]` | Server already runs behind an HTTP endpoint. |

### Configure flags

| Flag | Purpose |
| --- | --- |
| `--repo` / `--branch` | Same meaning as `install`. |
| `--target <NAME>` | Which MCP host(s) to configure; defaults to `all` (claude + copilot + opencode). `geniecode` is rejected — it's not an MCP host. |
| `--transport <stdio\|http>` | Required. Which transport block to read from `mcp.toml`; see the table above. |
| `--include <NAME>` | Configure only specific servers by their folder name under `mcp-servers/`. |
| `--dir <PATH>` | Where to write the MCP JSON config (defaults to current directory). Ignored when `--user` is set. |
| `--user` | Write into the assistant's user-profile MCP config (`~/.claude.json`, `<vscode-user>/mcp.json`, `~/.config/opencode/opencode.json`). |
| `--force` | Overwrite a conflicting MCP entry already present in the config; without it an attempted change is a hard error. |

### Dialects

Each target emits the entry in the dialect its host expects:

- **Claude** uses `mcpServers` with implicit-stdio entries.
- **Copilot** (`.vscode/mcp.json`) uses `servers` with explicit `type`.
- **opencode** (`opencode.json`) uses `mcp` with `type: "local"` (stdio command + args as a single array, `environment` instead of `env`) or `type: "remote"` (http with `url`).

The CLI also rewrites `${VAR}` placeholders inside `env` / `headers` values into each host's preferred form (`${VAR}` for Claude, `${env:VAR}` for VS Code, `{env:VAR}` for opencode) so the host resolves them at run time instead of seeing a literal string.

## Source

The cloned tree must contain top-level `skills/`, `instructions/`, `agents/`, and/or `mcp-servers/` folders. Anything outside those is ignored.

Behind the scenes the CLI runs:

```sh
git clone --depth 1 --single-branch --branch <name> \
  https://github.com/<owner>/<repo>.git
```

So `git` must be on `PATH`, and private repos work via whatever auth the user's git config / SSH already provides.

## Genie Code remote

The `geniecode` target ships assets to the paths that Databricks [Genie Code](https://docs.databricks.com/aws/en/genie-code/) auto-discovers:

### What gets uploaded

- **Skills** → `<workspace_base>/.assistant/skills/<relative-path>` — each skill in its own folder with a `SKILL.md` ([docs](https://docs.databricks.com/aws/en/genie-code/skills)). Skills are uploaded with `--overwrite`, so re-installing a skill folder replaces the remote copy in-place.
- **Instructions** → `<workspace_base>/.assistant_workspace_instructions.md`. Genie Code only reads **one** instructions file, so this target refuses to guess: when the source `instructions/` folder has more than one file, you must narrow the batch to a single file with `--include <NAME>` (fail-fast, before any upload happens). On the first run the workspace file is created from the chosen source; on every subsequent run the target errors out unless `--force` is passed, in which case the remote file is overwritten wholesale ([docs](https://docs.databricks.com/aws/en/genie-code/instructions)).
- **Agents** are not accepted — Genie Code has no workspace-agents concept. `--target all --scope remote` logs a `skipped` line for agents rather than failing.

### Requirements

Uploads shell out to the official [`databricks` CLI](https://docs.databricks.com/dev-tools/cli/), so you must have it installed and authenticated. Each upload runs `databricks workspace mkdirs` on the parent folder first (idempotent) and then `databricks workspace import --format AUTO --overwrite`.

> [!NOTE]
> Genie Code isn't an MCP host, so `themis mcp configure --target geniecode` is a hard error.

### Configuring the workspace base and profile

The default `<workspace_base>` is `/Workspace` (matching Databricks' documented Genie Code paths). Both the base path and the Databricks CLI profile are pulled from `~/.themis/config` — set them with `themis config set`:

```sh
themis config set \
  --geniecode-workspace-base /Workspace/Users/me \
  --databricks-profile my-profile
```

| Config key | Purpose |
| --- | --- |
| `THEMIS_GENIECODE_WORKSPACE_BASE` | Workspace path prefix for uploads. |
| `DATABRICKS_CONFIG_PROFILE` | Passed through as `databricks --profile`. |

## Examples

With `themis config set --repo myorg/themis-lake --branch master` (or the `curl` installer's seeded config), every command below picks the source up from `~/.themis/config` automatically.

Install every kind of asset locally, into every supported assistant:

```sh
themis install all --target all
```

Pull from a feature branch — the flag overrides the configured branch:

```sh
themis install skills --branch new-skills --target claude
```

Install only specific skills by name, for Claude only:

```sh
themis install skills --target claude \
  --include create-table --include create-metric
```

Push skills + instructions from another repo into a Databricks Genie Code workspace. `--repo` here overrides the configured default for this one call. `--target all --scope remote` also works and just skips agents for the geniecode target:

```sh
themis install all --repo acme/lakehouse-skills --branch main \
  --scope remote --target geniecode
```

Append rules into `~/.config/opencode/AGENTS.md` (user scope):

```sh
themis install instructions --target opencode --user --force
```

Wire the themis-lake MCP server (GitHub-backed) into `opencode.json`:

```sh
themis mcp configure --target opencode \
  --transport stdio --include themis-lake
```

Wire the ai-dev-kit MCP server (Databricks tools). See [`mcp-servers/ai-dev-kit/README.md`](../mcp-servers/ai-dev-kit/README.md) for the profile setup this depends on:

```sh
themis mcp configure --target opencode \
  --transport stdio --include ai-dev-kit
```

## Project layout

```text
cli/
├── Cargo.toml
└── src/
    ├── main.rs
    ├── asset.rs
    ├── path_safety.rs
    ├── error.rs
    ├── install.rs
    ├── mcp.rs
    ├── mcp_configure.rs
    ├── databricks_cli.rs
    ├── aitools.rs
    ├── source/
    │   ├── mod.rs
    │   ├── git.rs
    │   └── local.rs
    └── target/
        ├── mod.rs
        ├── claude.rs
        ├── copilot.rs
        ├── opencode.rs
        └── geniecode.rs
```

| Path | Purpose |
| --- | --- |
| `Cargo.toml` | Rust crate manifest. |
| `src/main.rs` | `clap` entrypoint + top-level docs. |
| `src/asset.rs` | `AssetKind` + `Asset`. |
| `src/path_safety.rs` | Rejects `../` and absolute paths from sources. |
| `src/error.rs` | Custom `ThemisError` variants (via `thiserror`). |
| `src/install.rs` | `install` pipeline. |
| `src/mcp.rs` | `mcp.toml` parser + JSON merge. |
| `src/mcp_configure.rs` | `mcp configure` pipeline. |
| `src/databricks_cli.rs` | Ensure the `databricks` CLI is available. |
| `src/aitools.rs` | Hidden `sync-aitools` maintainer command. |
| `src/source/mod.rs` | `Source` + `SourceCtx` constructors. |
| `src/source/git.rs` | Shallow clone of `github.com/<repo>@<branch>`. |
| `src/source/local.rs` | Walks a local folder (test-only). |
| `src/target/mod.rs` | `InstallTarget` + `McpTarget` traits + resolvers. |
| `src/target/claude.rs` | `.claude/`, `CLAUDE.md`, `.mcp.json`. |
| `src/target/copilot.rs` | `.github/`, `.vscode/mcp.json`. |
| `src/target/opencode.rs` | `.opencode/`, `AGENTS.md`, `opencode.json`. |
| `src/target/geniecode.rs` | Databricks Genie Code workspace uploads. |
