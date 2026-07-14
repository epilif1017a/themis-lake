---
name: Bug report
about: A reproducible problem with the CLI, an MCP server, or the install script.
title: "bug: "
labels: bug
---

## Summary

A one-line description of what's wrong.

## Component

- [ ] `themis` CLI
- [ ] themis-lake MCP server
- [ ] ai-dev-kit MCP wrapper
- [ ] install script / release artifacts
- [ ] docs

## Steps to reproduce

1.
2.
3.

## Expected behavior

## Actual behavior

Paste error messages, stack traces, or MCP host logs here. Redact
tokens, workspace URLs, and anything else sensitive.

## Environment

- `themis --version`:
- OS + architecture (e.g. macOS 14.5 arm64, Ubuntu 22.04 x86_64):
- AI client + version (Claude Code / opencode / VS Code Copilot /
  Genie Code / other):
- Docker version (`docker version` — only if you're running the MCP
  server image):
- Can the host reach `github.com`? (Y/N — the MCP server fetches wiki
  + skills from GitHub at every launch.)

## `~/.themis/config` (redacted)

```env
THEMIS_GIT_OWNER=
THEMIS_GIT_REPO=
THEMIS_GIT_BRANCH=
THEMIS_GIT_TOKEN=***
DATABRICKS_CONFIG_PROFILE=
```

## Additional context

Screenshots, related issues, workarounds you've tried, etc.
