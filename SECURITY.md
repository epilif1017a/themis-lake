# Security Policy

## Supported versions

Only the latest release of each component (`cli-v*`, `mcp-server-v*`,
`ai-dev-kit-v*`) receives security fixes. Older tags are frozen; if
you're on one, upgrade first and reproduce before reporting.

| Component            | Supported     |
| -------------------- | ------------- |
| `themis` CLI         | latest `cli-v*` release          |
| themis-lake MCP      | latest `mcp-server-v*` release   |
| ai-dev-kit MCP       | latest `ai-dev-kit-v*` release   |

## Reporting a vulnerability

Please **do not** open a public GitHub issue for security-sensitive
reports. Instead:

1. Use GitHub's private vulnerability reporting:
   <https://github.com/epilif1017a/themis-lake/security/advisories/new>
2. Or email the maintainer directly — see the address on the
   maintainer's GitHub profile ([@epilif1017a](https://github.com/epilif1017a)).

Include:

- Affected component and version (`themis --version`, image tag, or
  commit SHA).
- Reproduction steps or a proof-of-concept.
- Impact (what an attacker can do, and under what preconditions).
- Any suggested mitigation.

## What to expect

- **Acknowledgement** within 5 business days.
- **Triage + severity assessment** within 10 business days.
- **Coordinated disclosure** — we'll agree on a public-disclosure date
  once a fix is available. Please give the maintainer a reasonable
  window before publishing details.

## Scope

In-scope:

- The `themis` CLI (this repo's [`cli/`](./cli/)).
- The themis-lake MCP server image
  (`ghcr.io/epilif1017a/themis-lake`).
- The ai-dev-kit MCP wrapper image
  (`ghcr.io/epilif1017a/themis-lake/ai-dev-kit`) — bugs in the
  wrapper itself. Vulnerabilities in the upstream
  [`databricks-solutions/ai-dev-kit`](https://github.com/databricks-solutions/ai-dev-kit)
  should be reported upstream.
- The install script ([`cli/install.sh`](./cli/install.sh)) and release
  workflows under [`.github/workflows/`](./.github/workflows/).

Out of scope:

- Vulnerabilities in third-party AI clients (Claude Code, opencode,
  Cursor, Copilot, etc.).
- Vulnerabilities in Docker, Rust, PyO3, or other upstream
  dependencies — report to their maintainers.
- Anything requiring physical access to the developer's machine or a
  compromised `~/.themis/config` file (that file's protection is the
  user's responsibility).
