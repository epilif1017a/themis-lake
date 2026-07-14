# Changelog

All notable changes to themis will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-07-14

### Added

- `themis config` subcommand (`set` / `show` / `path`) and a
  `~/.themis/config` file. `themis install` and `themis mcp configure`
  now resolve `(repo, branch)` as
  **flag > `THEMIS_REPO`/`THEMIS_BRANCH` env > config file**, so the
  source no longer has to be passed on every call. With nothing set,
  both verbs hard-error with a hint pointing at `themis config set`
  — there is still no built-in upstream default, so a fork that didn't
  configure itself can't silently miss.
- `install.sh` prints a next-step hint pointing at
  `themis config set`; the CLI itself is where `~/.themis/config` gets
  written, not the installer.
- `themis config set --themis-git-token <TOKEN>` writes
  `THEMIS_GIT_TOKEN` into the config file. The MCP server's stdio
  `mcp.toml` launches with `docker run --env-file ~/.themis/config`
  instead of `-e GITHUB_TOKEN`, so the previously-required
  `GITHUB_TOKEN` shell env var is gone.
- `themis config set --databricks-profile <NAME>` writes
  `DATABRICKS_CONFIG_PROFILE` into the config file. Consumed by the
  new `ai-dev-kit` MCP wrapper to mint fresh OAuth tokens per session
  from a `~/.databrickscfg` profile — no `DATABRICKS_HOST` /
  `DATABRICKS_TOKEN` env plumbing.
- `themis config set --geniecode-workspace-base <PATH>` writes
  `THEMIS_GENIECODE_WORKSPACE_BASE` into the config file. Consumed by
  the geniecode install target as the workspace path prefix (default
  `/Workspace`).
- `themis config show` redacts the token (`<set>` / `<unset>`)
  instead of printing it; also surfaces the Databricks profile.
- `cli/install.sh` and a CLI build matrix in
  [`.github/workflows/release-cli.yml`](../.github/workflows/release-cli.yml).
  Tag pushes build the `themis` binary for darwin x86_64/arm64, linux
  x86_64/arm64, and windows x86_64, and attach the archives to the
  GitHub Release. End users install via
  `curl -fsSL https://raw.githubusercontent.com/<repo>/master/cli/install.sh | bash`
  — the script auto-detects OS/arch and drops the binary into
  `~/.themis/bin` (override with `THEMIS_INSTALL_DIR`).
  `THEMIS_REPO` / `THEMIS_VERSION` pin the source repo and release
  tag. No `GITHUB_TOKEN` is required for public repos.
- `themis mcp configure` subcommand: edits the target's MCP JSON
  config (`.mcp.json`, `.vscode/mcp.json`, `opencode.json`) by merging
  each `mcp-servers/<name>/mcp.toml` it finds in the source.
- Stdio `mcp.toml` transport gained an optional `timeout` field (ms),
  emitted only in the opencode dialect. Works around opencode's 5s
  default MCP timeout, which is too short for the amd64-emulated
  `ai-dev-kit` container under Rosetta / QEMU on Apple Silicon.
- opencode target — installs into `<repo>/.opencode/{skills,agents}/`,
  appends instructions to `AGENTS.md` at the repo root, and writes MCP
  entries into `opencode.json`. User scope writes under
  `~/.config/opencode/` (or `$XDG_CONFIG_HOME/opencode/` on Linux).
- **geniecode** target (renamed from `databricks`) — the remote
  Databricks workspace scope for Genie Code Agent. Ships skills under
  `<workspace_base>/.assistant/skills/` and instructions to
  `<workspace_base>/.assistant_workspace_instructions.md`. Uploads via
  the official `databricks` CLI. `themis mcp configure --target
  geniecode` is a hard error (Genie Code isn't an MCP host).
- MCP transport dialect translation: `${VAR}` placeholders inside
  `env` / `headers` values are rewritten per host (`${VAR}` for
  Claude, `${env:VAR}` for VS Code, `{env:VAR}` for opencode).
  `${HOME}` in `command` / `args` is expanded at configure time so
  emitted JSON is portable but pinned to the user's home.
- `--repo <owner/repo>` + `--branch <name>` flags on both verbs
  (both required — no default). Behind the scenes the CLI runs
  `git clone --depth 1 --single-branch --branch <name>
  https://github.com/<repo>.git` into a tempdir.
- Hidden `--source-dir <path>` flag (not in `--help`) used by the
  integration test suite to point the pipelines at a prepared tempdir
  without involving git or the network.
- Custom error types with `thiserror` for better error handling.
- `--force` flag to overwrite existing files (e.g., `CLAUDE.md`,
  `AGENTS.md`) without confirmation.
- `--include` flag to install only specific assets by exact name.
- `--dir` flag to specify target directory for local installations.
- Comprehensive integration test suite.
- Duplicate detection when appending to `CLAUDE.md` / `AGENTS.md`.
- Progress output for git clone operations.
- HashSet optimization for include filtering.

### Changed

- **Config file moved from `~/.themis/config.toml` to
  `~/.themis/config` and switched to env-file format** (lines of
  `KEY=VALUE`, comments allowed). The same file is consumed by the
  themis-lake MCP server via `docker run --env-file`. Keys mirror the
  env vars the server reads: `THEMIS_GIT_OWNER`, `THEMIS_GIT_REPO`,
  `THEMIS_GIT_BRANCH`, `THEMIS_GIT_TOKEN`. The old `repo =
  "owner/name"` / `branch = "…"` TOML keys are no longer recognized —
  re-run `themis config set` to rewrite the file in the new shape.
- **Source contract is GitHub-only.** The prior
  `--source <git-url|local-path>` flag was removed; install +
  configure now take `--repo <owner/repo>` + `--branch <name>`. Push
  your branch first if you want to test it.
- **Databricks target renamed to `geniecode`** to reflect what it
  actually targets (Databricks Genie Code Agent), and to leave room
  for future Databricks integrations that aren't Genie-Code specific.
  Existing scripts using `--target databricks` need to be updated.
- `install mcp-servers` removed — MCP wiring moved to the dedicated
  `mcp configure` verb (no `--transport` lives on `install`).
- Instructions now append to `.claude/CLAUDE.md` instead of
  `.claude/instructions/` for the Claude target. Same shape for the
  opencode target with `AGENTS.md`.
- Git clone now shows progress (stdout/stderr inherit).
- Improved error accumulation — all errors reported at end instead of
  silent failures.
- Source path errors now use custom error types.

### Fixed

- File flush errors no longer silently swallowed in the Databricks
  workspace target.
- `CLAUDE.md` now requires `--force` flag to append new content when
  file exists.
- Duplicate content detection prevents repeated instructions in
  `CLAUDE.md` / `AGENTS.md`.
- Better path validation using custom error types.
- `.claude` directory automatically created if it doesn't exist.

## [0.1.0] - 2024-06-18

### Added

- Initial release
- Support for installing skills, instructions, and agents
- Local targets: Claude (`.claude/`), Copilot (`.github/`)
- Remote targets: Databricks workspace
- Git URL and local directory sources
- Path safety checks against directory traversal
- Trait-based target and source architecture
