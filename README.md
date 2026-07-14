# themis-lake

[![CLI release](https://img.shields.io/github/v/release/epilif1017a/themis-lake?filter=cli-v*&label=cli)](https://github.com/epilif1017a/themis-lake/releases?q=cli-v)
[![themis-lake MCP image](https://img.shields.io/github/v/release/epilif1017a/themis-lake?filter=mcp-server-v*&label=mcp-server)](https://github.com/epilif1017a/themis-lake/releases?q=mcp-server-v)
[![ai-dev-kit MCP image](https://img.shields.io/github/v/release/epilif1017a/themis-lake?filter=ai-dev-kit-v*&label=ai-dev-kit)](https://github.com/epilif1017a/themis-lake/releases?q=ai-dev-kit-v)
[![CI](https://img.shields.io/github/actions/workflow/status/epilif1017a/themis-lake/release-cli.yml?label=CI)](https://github.com/epilif1017a/themis-lake/actions)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](./LICENSE)
[![MCP](https://img.shields.io/badge/protocol-MCP-6b46c1)](https://modelcontextprotocol.io/)

A reference to the Greek titaness reincarnated as an AI-assisted SDLC Governor that ensures lakehouse law, order, and right conduct in Data & AI. Themis doesn't enforce rules blindly — it's the Gen-AI companion that helps you rightfully create data products on your Lakehouse.

**One Context Manager for your lakehouse AI agents.** Package your org's lakehouse rules (naming, layering, contracts, quality, governance) and playbooks once — and let every AI assistant (Claude Code, Cursor, opencode, Copilot, Genie Code, custom LangGraph agents) plug into the same source of truth.

**Who this is for:** data & AI engineers, platform teams, and analytics engineers who are tired of re-explaining "how we do data products here" to every chatbot and every new hire.

> [!IMPORTANT]
> **This repo is a scaffold — fork it.** themis-lake is designed as a template that each organization forks and runs as their own private source of truth. The CLI, the MCP servers, and the four asset conventions (skills, agents, instructions, wiki) are the *product*; the [`wiki/`](./wiki/) and [`skills/`](./skills/) shipped here are an **example** — AI-generated lakehouse standards, useful as a starting point but not intended to be used verbatim.
>
> Fork this repository, replace the example content with your organization's own naming rules, layering conventions, contracts, quality gates, and playbooks, and either point your `themis` CLI & MCP servers at your fork or at the original releases. See [CONTRIBUTING.md → Forking themis-lake](./CONTRIBUTING.md#forking-themis-lake) for the eight customization points.

---

## Table of contents

- [Vision](#vision--a-data-product-builder-companion)
- [What themis-lake ships](#what-themis-lake-ships)
- [MCP everywhere](#mcp-everywhere--many-servers-many-agents)
- [Quickstart](#quickstart--opencode--ollama-in-five-minutes)
- [Architecture](#architecture)
- [Repository layout](#repository-layout)
- [Evals](#evals)
- [Contributing](#contributing)
- [License](#license)

---

## Vision — a data product builder companion

Building on a Lakehouse is more than writing SQL and pipelines. It's making the right call about ingestion patterns, data contracts, schema evolution, partitioning, governance, lineage, quality expectations, and the dozens of conventions that turn raw data into a trustworthy product. Most of that knowledge lives in wikis, runbooks, golden-path templates, and senior engineers' heads — exactly the context that AI assistants miss when they generate confident-but-wrong code.

themis-lake closes that gap. It packages your organization's "way of doing things" into a well-structured set of MCP resources, tools, skills, instructions, and agents that any AI assistant can plug into. Instead of re-inventing context management for every chatbot, the rules & scaffolds live in one place and travel with the agent.

The goal is a builder companion that:

- **Knows your standards** — naming, layering (bronze/silver/gold), contracts, governance, quality gates — surfaced as MCP resources.
- **Acts on them** — scaffolds new pipelines, validates manifests, lints SQL, queries the catalog, generates DDL — exposed as MCP tools and as **skills** the assistant can trigger from a chat prompt.
- **Travels with the engineer** — same server, same answers, whether the engineer is in Claude Code, GitHub Copilot, Genie Code, opencode, or a custom LangGraph agent.

## What themis-lake ships

Four flavors of AI-agent context assets, all installed and refreshed from this repo. The [`themis` CLI](./cli/README.md) handles the first three via `themis install` (files land in your AI client's config directories); MCP servers are wired in via `themis mcp configure` and run as local stdio or remote HTTP containers.

| Asset | What it is | Source of truth |
| --- | --- | --- |
| **Skills** | Task templates the assistant can invoke on demand. Each skill is a folder with a `SKILL.md` (name, description, trigger) plus supporting files. | [`skills/`](./skills/) — e.g. [`create-pipeline`](./skills/create-pipeline/), [`create-metric`](./skills/create-metric/), [`create-table`](./skills/create-table/), [`review-ml-model`](./skills/review-ml-model/), plus the `databricks-*` family vendored from [ai-dev-kit](https://github.com/databricks-solutions/ai-dev-kit). |
| **Agents** | Persona / role definitions (`*.agent.md`) that pin an assistant into a specific lane and delegate to named wiki sections. | [`agents/`](./agents/) — e.g. [`lakehouse.agent.md`](./agents/lakehouse.agent.md). |
| **Instructions** | Always-on rules the assistant loads every session, appended to `CLAUDE.md` / `AGENTS.md` at install time. | [`instructions/AGENTS.md`](./instructions/AGENTS.md). |
| **MCP servers** | The runtime pieces. Ship as Docker images (GHCR), speak MCP over stdio; `--transport http` also emits a remote-HTTP entry for centrally-hosted deployments. | [`mcp-servers/`](./mcp-servers/) — see the two below. |

Two MCP servers ship from this repo. Install either or both with `themis mcp configure --include <name>`:

- [**`themis-lake`**](./mcp-servers/themis-lake/README.md) — the wiki brain. Surfaces [`wiki/`](./wiki/) as MCP resources and exposes tools like `answer_from_wiki` so the assistant pulls authoritative context on demand instead of guessing.
- [**`ai-dev-kit`**](./mcp-servers/ai-dev-kit/README.md) — Databricks hands. A thin wrapper around the [Databricks AI Dev Kit](https://github.com/databricks-solutions/ai-dev-kit) adding Unity Catalog lookups, SQL warehouse queries, and workspace / job / vector-search operations. Optional — install it when your agent needs to reach into a real Databricks workspace.

Skills, agents, and instructions live as plain Markdown in the repo, so forking themis-lake is mostly a `wiki/` + `skills/` swap. See [CONTRIBUTING.md → Forking themis-lake](./CONTRIBUTING.md#forking-themis-lake).

## MCP everywhere — many servers, many agents

[Model Context Protocol](https://modelcontextprotocol.io/) is the integration layer. Every MCP server in this repo speaks MCP over stdio, so it slots into any MCP-capable client without code changes. More servers can be added under [`mcp-servers/`](./mcp-servers/) without changing the CLI.

**Where it plugs in:**

- **AI-assisted IDEs** — Claude Code, Cursor, Windsurf, VS Code with MCP extensions, JetBrains assistants.
- **Chat clients** — Claude Desktop, ChatGPT (via MCP bridges), and other desktop assistants.
- **Custom agents** — LangChain / LangGraph, the OpenAI Agents SDK, Bedrock Agents, internal frameworks.
- **Notebooks & workflows** — Databricks notebooks or orchestrators that embed an LLM step.

**Why this shape:**

- **One source of truth.** Update a skill, agent rule, instruction, wiki page, or MCP tool in this repo and every assistant picks it up on next launch (or on next `themis install` for the file-based assets) — no copy-pasted system prompts drifting across teams.
- **Consistent guardrails.** Data engineers, analytics engineers, and platform teams interact with the same validators and scaffolds, regardless of which AI tool they prefer.
- **Composable.** themis-lake is one MCP server among many. An agent can run it alongside a Git server, a Jira server, a catalog server, and pick the right tool for the step.
- **Self-contained delivery.** The MCP server ships as a Docker image and fetches the wiki from GitHub at startup — nothing baked into the image, so a content update is just a git commit.

## Architecture

```mermaid
flowchart TB
    user(["Engineer / Analyst"])

    subgraph gh["GitHub — your fork of themis-lake"]
        wiki["wiki/ · **.md"]
        skills["skills/ · SKILL.md folders"]
        agents_src["agents/ · *.agent.md"]
        instr["instructions/ · AGENTS.md rules"]
        mcpcfg["mcp-servers/*/mcp.toml"]
    end

    subgraph setup["Setup — themis CLI (once per machine)"]
        install_local["themis install<br/>--target claude/copilot/opencode<br/>(optionally --user)"]
        install_remote["themis install<br/>--scope remote --target geniecode<br/>(Databricks workspace uploads)"]
        mcp_configure["themis mcp configure<br/>--include themis-lake / ai-dev-kit"]
    end

    subgraph runtime["Runtime — MCP Servers (Docker, per AI session)"]
        tl["themis-lake<br/>tools + wiki resources<br/>(TTL-cached snapshot)"]
        adk["ai-dev-kit (optional)<br/>Databricks tools"]
    end

    subgraph local_clients["Local AI Clients"]
        ide["Claude Code · Cursor · opencode · VS Code Copilot"]
        agents_rt["LangGraph · OpenAI Agents SDK · custom"]
    end

    subgraph db_clients["Databricks AI Clients"]
        genie["Genie Code Agent"]
        nb["Notebooks with LLM step"]
    end

    dbx[("Databricks workspace<br/>Unity Catalog · SQL warehouse · Jobs")]

    skills -->|"shallow clone"| install_local
    agents_src -->|"shallow clone"| install_local
    instr -->|"shallow clone"| install_local
    skills -->|"shallow clone"| install_remote
    instr -->|"shallow clone"| install_remote
    mcpcfg -->|"read"| mcp_configure

    install_local -->|"files + rules"| local_clients
    install_remote -->|"workspace import"| db_clients
    mcp_configure -->|"MCP entry in host config"| local_clients

    wiki -->|"fetch **.md at startup + TTL refresh"| tl

    tl -->|"MCP stdio"| local_clients
    adk -->|"MCP stdio"| local_clients

    adk -->|"OAuth · catalog & workspace ops"| dbx

    user --> local_clients
    user --> db_clients
```

> [!WARNING]
> **Runtime GitHub dependency.** The themis-lake MCP server fetches the wiki from GitHub every time it starts (TTL-cached in memory, default 30 min). Nothing is baked into the image, so a content update is just a commit — but every host that runs the server needs network reach to `github.com` and a `Contents: read` PAT in `~/.themis/config`.
>
> **GitHub Enterprise Cloud** (orgs on `github.com/<your-org>`) works today. **GitHub Enterprise Server** (self-hosted at `github.mycompany.com`) and airgap deployments are not supported yet — see [Known limitations](./CONTRIBUTING.md#known-limitations).

Two distinct phases:

- **Setup (once per machine / once per workspace)** — `themis install` shallow-clones the repo and writes skills, agent instructions, and MCP configs into local AI-tool config directories (`--target claude`, `opencode`, `copilot`). With `--target geniecode --scope remote` the same command uploads skill files into a Databricks workspace so they show up inside **Genie Code Agent** mode. `themis mcp configure` wires the Docker launch command so the MCP server starts automatically on local clients.

- **Runtime (per AI session)** — the `themis-lake` container fetches `wiki/**.md` from GitHub each time it starts (TTL-cached in memory, default 30 min) and exposes it as MCP resources plus the `answer_from_wiki` tool over stdio JSON-RPC. Skills, agents, and instructions are *not* re-read at runtime — those are installed once as files by `themis install` and live in the AI client's own config dirs. Because wiki content is never baked into the image, updating a standard only requires a commit — no image rebuild needed. The optional `ai-dev-kit` container adds Databricks-specific tools to the same MCP session.

## Quickstart — opencode + Ollama in five minutes

[Opencode](https://opencode.ai/) is a terminal AI agent that speaks MCP. Combined with a local [Ollama](https://ollama.ai/) model it gives you a zero-cost feedback loop for the themis-lake server, skills, and agents.

**Prerequisites:**

- `curl`, `tar`
- `docker` (or a Docker-compatible daemon like Rancher Desktop / colima)
- [Ollama](https://ollama.ai/) installed
- *Only if you'll include the `ai-dev-kit` MCP server:* the [Databricks CLI](https://docs.databricks.com/dev-tools/cli/), authenticated with `databricks auth login --profile <name>`.

### 1. Pull an Ollama model

Any tool-capable model works — `qwen3.5` is solid.

```bash
ollama pull qwen3.5:4b
```

### 2. Install the `themis` CLI

One-time. The installer drops a pre-built binary into `~/.themis/bin` and prints a `PATH` export if that directory isn't on `PATH` yet. The canonical repo (`epilif1017a/themis-lake`) is public, so no GitHub token is needed:

```bash
curl -fsSL https://raw.githubusercontent.com/epilif1017a/themis-lake/master/cli/install.sh | bash
```

> [!WARNING]
> If `~/.themis/bin` isn't already on your `PATH`, the `themis` command won't be found until you add it. Append this line to your shell rc (`~/.bashrc`, `~/.zshrc`, `~/.config/fish/config.fish`, …) and reopen your terminal:
>
> ```bash
> export PATH="$HOME/.themis/bin:$PATH"
> ```

Installing from a **private fork**? Export a fine-grained PAT with `Contents: read` on that fork first:

```bash
export GITHUB_TOKEN=ghp_...
curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" \
  https://raw.githubusercontent.com/<owner>/<repo>/master/cli/install.sh | bash
```

Prefer building from source? With a Rust toolchain installed:

```bash
cargo install --path cli
```

See [`cli/README.md`](./cli/README.md#install) for all `THEMIS_*` environment overrides.

### 3. Configure the source

The themis-lake MCP server fetches the wiki from GitHub at every launch. Point it at this repo (or your fork) and provide a GitHub PAT:

```bash
themis config set \
  --repo epilif1017a/themis-lake \
  --branch master \
  --themis-git-token $(gh auth token)
```

The token is **required** by the MCP server at runtime. The CLI itself doesn't use it for cloning — that falls through to your local `git` config. A fine-grained PAT with `Contents: read` on the source repo is enough; on public repos, even a bare PAT works and lifts the API rate limit from 60/hour to 5000/hour.

Values land in `~/.themis/config` (env-file format), which the MCP server reads at every `docker run --env-file`.

### 4. Install skills, agents, instructions

`themis install` copies file assets under `.opencode/` and appends the project's rules to `AGENTS.md`. `themis mcp configure` adds an entry to `opencode.json` for each MCP server you `--include`.

Install the file-based assets:

```bash
themis install all --target opencode
```

Wire in the **themis-lake** server (the wiki brain — always useful):

```bash
themis mcp configure --target opencode \
  --transport stdio --include themis-lake
```

Wire in **ai-dev-kit** (Databricks hands — skip if you don't have a Databricks workspace). Requires `databricks auth login --profile <name>` on your machine first — one-time per machine, credentials persist to `~/.databrickscfg`:

```bash
themis config set --databricks-profile my-profile
themis mcp configure --target opencode \
  --transport stdio --include ai-dev-kit
```

Or wire both in a single call:

```bash
themis mcp configure --target opencode --transport stdio \
  --include themis-lake --include ai-dev-kit
```

### 5. Launch opencode against Ollama

Make sure the Ollama daemon is running (`ollama serve`, or the macOS app), then start opencode from the repo root:

```bash
ollama launch opencode
```

`ollama launch opencode` is the zero-configuration entry point — it wires Ollama to opencode for you. Plain `opencode` is not enough without additional configuration.

That's it — themis-lake tools and skills are now available inside your opencode session. On the first launch the Docker image is pulled from GHCR (~30 s); subsequent launches are near-instant.

> [!NOTE]
> **On ai-dev-kit.** If you enabled `--include ai-dev-kit` above, the wrapper mints a fresh OAuth token from your `~/.databrickscfg` profile on every session, so nothing sensitive lives in `opencode.json`. See [`mcp-servers/ai-dev-kit/README.md`](./mcp-servers/ai-dev-kit/README.md) for the full picture (upstream tools, image pinning, arm64 caveats).

## Repository layout

Grouped by role. Each directory below links to its own README with the full contract.

### Content — installed into AI clients by `themis install`

| Path | What lives here |
| --- | --- |
| [`skills/`](./skills/) | Task templates (`SKILL.md` + supporting files) the assistant can trigger. |
| [`agents/`](./agents/) | Persona / role definitions (`*.agent.md`) that pin the assistant into a lane. |
| [`instructions/`](./instructions/) | Always-on rules appended to `CLAUDE.md` / `AGENTS.md` at install time. |
| [`wiki/`](./wiki/) | Lakehouse knowledge as Markdown — served as MCP resources at runtime. |

### Runtime — Docker images wired in by `themis mcp configure`

| Path | What lives here |
| --- | --- |
| [`mcp-servers/themis-lake/`](./mcp-servers/themis-lake/README.md) | Rust MCP server (rmcp + stdio JSON-RPC). Surfaces `wiki/` and tools like `answer_from_wiki`. |
| [`mcp-servers/ai-dev-kit/`](./mcp-servers/ai-dev-kit/README.md) | Thin Docker wrapper around the Databricks AI Dev Kit (Unity Catalog, SQL, workspace ops). |

> [!NOTE]
> **Why Rust with embedded Python?** Rust gives us a fast, memory-safe, single-binary MCP server with minimal stdio startup overhead. Python is embedded in-process via [PyO3](https://pyo3.rs/) so tools can reach the lakehouse / data / AI library ecosystem (pyspark, pandas, `databricks-sdk`, ML libraries) where Rust bindings are missing or lag upstream. See the [server README](./mcp-servers/themis-lake/README.md#why-rust-with-embedded-python) for details.

### Tooling & CI

| Path | What lives here |
| --- | --- |
| [`cli/`](./cli/README.md) | Rust `themis` CLI — every flag, config-file format, per-target install paths, MCP transport dialects. |
| [`.github/workflows/`](./.github/workflows/) | Three independent release pipelines: `release-cli`, `release-mcp-themis-lake`, `release-mcp-ai-dev-kit`. |
| [`Makefile`](./Makefile) | Single source of truth for build and release commands — same recipes CI runs. |
| [`evals/`](./evals/README.md) | promptfoo harness — assistant-behavior evals. See [`evals/README.md`](./evals/README.md). |
| [`CONTRIBUTING.md`](./CONTRIBUTING.md) | Fork guide, dev setup, and the release-PR workflow. |

## Evals

The themis-lake MCP server can serve a perfect wiki, and the agent can carry a perfect set of `instructions/`, agent definitions, and skills — and a model can still ignore all of it. [`evals/`](./evals/) is a [promptfoo](https://www.promptfoo.dev/) harness that drives real [opencode](https://opencode.ai/) + [Ollama](https://ollama.ai/) + themis-lake MCP sessions end-to-end and asserts on what the assistant actually *does* with that context — grounded tool use, correct skill routing, refusing undocumented conventions, resisting prompt-injection, and more. Run `make evals-up && make evals-run` for a local pass/fail table. See [`evals/README.md`](./evals/README.md) for the full picture: what's covered, how grading works, and how to extend it.

## Contributing

Bug reports, feature requests, and PRs are welcome — see [`CONTRIBUTING.md`](./CONTRIBUTING.md) for the fork guide, dev setup, and release process. Security-sensitive reports: see [`SECURITY.md`](./SECURITY.md).

## License

Apache-2.0. See [`LICENSE`](./LICENSE).
