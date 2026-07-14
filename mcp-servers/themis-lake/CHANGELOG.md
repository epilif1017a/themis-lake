# Changelog

All notable changes to the themis-lake MCP server will be documented
in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-07-14

### Added

- **Content source layer.** `THEMIS_SOURCE=github` (default) fetches
  `wiki/` and `skills/` from a configured GitHub branch on startup via
  the raw + trees APIs; `THEMIS_SOURCE=local` reads directly from a
  bind-mounted repo root (used by tests and Docker + local-source dev).
  Wiki content is no longer baked into the image.
- **Snapshot cache with TTL refresh.** Fetched wiki + skills are held
  in-memory and re-fetched every `THEMIS_CACHE_TTL_SECS` (default
  1800). Concurrent requests share the same snapshot; refreshes run
  in the background.
- **Env-driven config with fail-fast validation.** The server reads
  `THEMIS_GIT_OWNER` / `THEMIS_GIT_REPO` / `THEMIS_GIT_BRANCH` /
  `THEMIS_GIT_TOKEN` (or `THEMIS_LOCAL_ROOT` for the local backend)
  and errors out at startup if a required var is missing. Intended
  delivery path: `docker run --env-file ~/.themis/config` — the CLI
  and the server share a single file managed by `themis config set …`.
- **GHCR publishing.** The production image is published to
  `ghcr.io/<owner>/<repo>` on every `mcp-server-v*` tag by the
  [`release-mcp-themis-lake`](../../.github/workflows/release-mcp-themis-lake.yml)
  workflow (renamed from `release-mcp.yml`). End users no longer need
  to `docker build` — `docker run` lazy-pulls the image.
- **`themis-lake` binary + GHCR image are content-agnostic.** A single
  image serves every fork — the fork's repo coordinates live entirely
  in `~/.themis/config` and are passed in per-container.

## [0.1.0] - 2024-06-18

### Added

- Initial release: rmcp-based MCP server exposing
  `answer_from_wiki` / `hello_world_with_python` tools and wiki resources
  fetched from GitHub at runtime.
