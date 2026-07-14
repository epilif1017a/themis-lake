# Contributing to themis-lake

themis-lake is an OSS scaffold: the CLI, MCP servers, and asset
conventions are the product; the `wiki/` + `skills/` shipped in this
repo are a worked example (one team's lakehouse standards). Contributions
are welcome — whether you're fixing a bug, adding a skill, extending the
CLI, or forking the whole thing for your own organization.

## Prerequisites

- Rust toolchain (stable) — the CLI and themis-lake MCP server are Rust.
- Docker (or a Docker-compatible daemon like Rancher Desktop / colima)
  — required to build and run the MCP server images.
- GitHub CLI (`gh`) — used by the release recipes.
- For the `mcp-servers/themis-lake` Python site, [uv](https://docs.astral.sh/uv/)
  — required for the vendored Python interop layer.

## Building and testing locally

```sh
# CLI unit + integration tests (Rust)
make cli-test

# CLI binary for your host target
cargo build --manifest-path cli/Cargo.toml

# themis-lake MCP server tests (requires a local venv; see the server README)
make mcp-test

# themis-lake MCP server production image
make mcp-build

# themis-lake MCP server dev image (with toolchain + venv for `docker run cargo test`)
make mcp-dev-build
```

The [top-level Makefile](./Makefile) is the single source of truth for
build and test commands — every CI workflow calls the same recipes so
your local runs mirror what CI does.

## Adding content

- **[wiki/](./wiki/)** — Markdown pages describing standards, patterns,
  or how-to guides. Keep each section's `index.md` up to date; the LLM
  uses it as the entry point via `answer_from_wiki`.
- **[skills/](./skills/)** — task templates. Each skill lives in its own
  folder with a `SKILL.md` (name + description + trigger) and any
  supporting files. See existing skills under `skills/` for the shape.
- **[agents/](./agents/)** — agent instruction files (`*.agent.md`).
  Each one names a persona and delegates to specific wiki sections.
- **[instructions/](./instructions/)** — `AGENTS.md` / `CLAUDE.md` rules
  that get appended to whatever assistant target the user installs
  into. Editing `instructions/AGENTS.md` here is what feeds the
  regenerated root `AGENTS.md` (which is gitignored).

Adding a new **tool** to the themis-lake MCP server itself is covered
by [mcp-servers/themis-lake/CONTRIBUTING.md](./mcp-servers/themis-lake/CONTRIBUTING.md).

## Forking themis-lake

Forks are expected to swap the example content (wiki, skills, agents,
instructions) for their own. The list below flags every place the
example couples in — change them all and the scaffold reads from your
wiki, not this one.

The wiki is **not** baked into the server image: the running server
fetches `wiki/` and `skills/` from GitHub at startup (and refreshes on
`THEMIS_CACHE_TTL_SECS`, default 30 minutes). That's intentional —
wikis grow and updates must not require redeploying the MCP server. The
trade-off is that every host needs a `THEMIS_GIT_TOKEN` in
`~/.themis/config` (managed by
`themis config set --themis-git-token …`) and the host must be able to
reach GitHub.

1. **[wiki/](./wiki/) — your standards.** Replace the markdown trees
   under `standards/`, `roles/`. Keep each section's `index.md` up to
   date: the LLM uses it as the entry point via `answer_from_wiki`.
2. **[agents/](./agents/) — agent rules referencing wiki paths.** The
   example `lakehouse.agent.md` names paths like
   `standards/data_modeling` and `standards/pipelines`. If you rename
   wiki sections, rename them here too — the LLM is told these paths
   are canonical.
3. **[instructions/AGENTS.md](./instructions/AGENTS.md) — the
   installable rules.** This is the source `themis install
   instructions` appends to a target's `CLAUDE.md` / `AGENTS.md`. Edit
   this file, not the generated root-level `AGENTS.md`.
4. **[skills/](./skills/) — task templates that assume framework
   choices.** `create-pipeline` references the Lakehouse Engine; the
   `databricks-*` skills are Databricks-specific and vendored from
   [ai-dev-kit](https://github.com/databricks-solutions/ai-dev-kit) via
   the hidden `themis sync-aitools` maintainer command. Drop, rewrite,
   or keep them based on your platform.
5. **`~/.themis/config` — fork coordinates.** The server reads
   `THEMIS_GIT_OWNER` / `THEMIS_GIT_REPO` / `THEMIS_GIT_BRANCH` /
   `THEMIS_GIT_TOKEN` from this file at every `docker run`, so a fork
   needs `themis config set --repo <fork>/<repo> --branch <name>
   --themis-git-token …` once per machine. The image itself is
   content-agnostic.
6. **README `--repo` arguments.** Every `--repo epilif1017a/themis-lake`
   in the READMEs should be your fork's `owner/repo`. The CLI also
   requires `--branch <name>` on every call (no default), so forks on
   `main` never silently miss against an upstream `master`.
7. **MCP `mcp.toml` image references.** Both
   [mcp-servers/themis-lake/mcp.toml](./mcp-servers/themis-lake/mcp.toml)
   and [mcp-servers/ai-dev-kit/mcp.toml](./mcp-servers/ai-dev-kit/mcp.toml)
   hard-code the canonical GHCR image paths
   (`ghcr.io/epilif1017a/themis-lake:latest` and
   `ghcr.io/epilif1017a/themis-lake/ai-dev-kit:latest`). Update both to
   your fork's registry paths after your first release. The CLI does
   not templatise these yet.

## Cutting a release

Three products ship from this repo and are released independently:

- **themis CLI** — Rust binary in `cli/`, distributed as tarballs / zips
  attached to GitHub Releases.
- **themis-lake MCP server** — Docker image in
  `mcp-servers/themis-lake/`, published to GHCR.
- **ai-dev-kit MCP wrapper** — thin Docker wrapper in
  `mcp-servers/ai-dev-kit/`, published to GHCR under
  `ghcr.io/<owner>/<repo>/ai-dev-kit`. The wrapper version tracks the
  upstream `AI_DEV_KIT_REF` in its Dockerfile exactly.

Each release is driven by a PR — no direct commits to `master`, no
tag-push from a human laptop. The top-level [`Makefile`](./Makefile)
wraps the prep into one command:

```bash
# Open a CLI release PR (branch `release/cli-v0.2.0`, bumps
# cli/Cargo.toml, rolls cli/CHANGELOG.md forward).
make release-cli VERSION=0.2.0

# Open a themis-lake MCP release PR (branch `release/mcp-server-v0.2.0`,
# bumps mcp-servers/themis-lake/Cargo.toml).
make release-mcp VERSION=0.2.0

# Open an ai-dev-kit MCP wrapper release PR (branch
# `release/ai-dev-kit-v0.1.13`). VERSION must match the upstream
# ai-dev-kit release; the recipe bumps `AI_DEV_KIT_REF` in the
# Dockerfile to `v0.1.13` if it isn't already.
make release-ai-dev-kit VERSION=0.1.13
```

The Makefile verifies the tree is clean and on `master`, runs the
matching test suite, creates the branch, makes the edits, pushes, and
opens a PR via `gh`. Requires the GitHub CLI (`gh auth login` first).

On merge, the matching workflow fires on the PR's head-branch prefix,
runs its build steps, and only then pushes the version tag from
`github-actions[bot]`:

- **CLI** ([`release-cli.yml`](./.github/workflows/release-cli.yml)) —
  builds binaries for darwin / linux / windows × x86_64 / arm64 and
  attaches them to a GitHub Release; `cli/install.sh` resolves the
  latest `cli-v*` from the Releases API.
- **themis-lake MCP** ([`release-mcp-themis-lake.yml`](./.github/workflows/release-mcp-themis-lake.yml))
  — builds + pushes the image to `ghcr.io/<owner>/<repo>:v0.2.0` and
  re-tags `:latest`.
- **ai-dev-kit MCP** ([`release-mcp-ai-dev-kit.yml`](./.github/workflows/release-mcp-ai-dev-kit.yml))
  — builds + pushes the wrapper image to
  `ghcr.io/<owner>/<repo>/ai-dev-kit:v0.1.13` and re-tags `:latest`.
  The workflow verifies the release-branch version matches
  `AI_DEV_KIT_REF` in the Dockerfile before publishing, so the image
  tag always corresponds to the upstream ref inside it.

Tag prefixes (`cli-v…` / `mcp-server-v…` / `ai-dev-kit-v…`) keep the
three workflows independent — one release never re-triggers the others.

## Known limitations

- **github.com only.** Both the CLI (clone) and the themis-lake server
  (raw content + trees API) hard-code `github.com`. **GitHub Enterprise
  Cloud** works today because it lives on `github.com/<your-org>` —
  same host, same APIs; you just need a PAT that your enterprise
  policy authorizes for the org (SSO / IP allowlist may apply). What's
  *not* supported: **GitHub Enterprise Server** (self-hosted at
  `github.<company>.com`, uses `/api/v3` base path), GitLab, Bitbucket,
  and other self-hosted git hosts. GHE Server support is the obvious
  next step (the API shape is identical, just at a different base URL)
  and contributions are welcome.
- **Image distribution is fork-managed.** The included GHCR release
  workflows ship images for *this* repo; forks inherit the workflows
  but must enable Actions on their fork and may want to gate publishing
  on their own tags.
- **ai-dev-kit is linux/amd64 only.** The upstream `plutoprint`
  dependency (transitive of `databricks-tools-core`) ships prebuilt
  wheels only for `manylinux_2_28_x86_64`. On Apple Silicon the image
  runs under Rosetta / QEMU emulation, which adds ~30s to cold-start.
  That's why the ai-dev-kit `mcp.toml` sets `timeout = 60000` for
  opencode (which otherwise times out at its 5-second default).

## Reporting issues and asking questions

- **Bugs / feature requests** — open an issue on
  <https://github.com/epilif1017a/themis-lake/issues>.
- **Security-sensitive reports** — please contact the maintainer
  privately rather than filing a public issue.
