# themis-lake release plumbing
#
# Two products live in this repo and ship independently:
#
#   themis CLI       — Rust binary in cli/, distributed as tarballs/zips
#                      attached to GitHub Releases. End users install via
#                      `curl … cli/install.sh | bash`.
#   themis-lake MCP  — Docker image in mcp-servers/themis-lake/,
#                      published to GHCR (no GitHub Release).
#
# Releases go through a PR — no direct commits to master:
#
#   1. `make release-cli VERSION=0.2.0` opens a PR on branch
#      `release/cli-v0.2.0` that bumps `cli/Cargo.toml` and rolls the
#      `[Unreleased]` changelog section forward.
#   2. A reviewer approves + merges the PR into master.
#   3. The `release-cli` workflow fires on the merged PR, pushes the
#      `cli-v0.2.0` tag, builds binaries, and attaches them to a
#      GitHub Release.
#
# The MCP path is symmetric: `make release-mcp VERSION=0.2.0` opens a
# PR on `release/mcp-server-v0.2.0` that bumps
# `mcp-servers/themis-lake/Cargo.toml`; on merge, the
# `release-mcp-themis-lake` workflow pushes `mcp-server-v0.2.0` and
# publishes the GHCR image. `make release-ai-dev-kit VERSION=...`
# follows the same shape for the ai-dev-kit wrapper.
#
# CI-facing targets (called by the workflows — keep them shell-portable
# and side-effect-free):
#
#   make cli-test
#   make cli-build TARGET=<rust-target>
#   make cli-package TARGET=<rust-target>           (produces themis-<target>.tar.gz)
#   make mcp-test
#
# Windows packaging stays in the workflow YAML (PowerShell) — pushing
# it through bash-flavored make on windows-latest is more brittle than
# the three-line Compress-Archive call.

SHELL := bash

VERSION ?=
CLI_TAG := cli-v$(VERSION)
MCP_TAG := mcp-server-v$(VERSION)
ADK_TAG := ai-dev-kit-v$(VERSION)
CLI_RELEASE_BRANCH := release/$(CLI_TAG)
MCP_RELEASE_BRANCH := release/$(MCP_TAG)
ADK_RELEASE_BRANCH := release/$(ADK_TAG)

CLI_MANIFEST := cli/Cargo.toml
CLI_LOCKFILE := cli/Cargo.lock
CLI_CHANGELOG := cli/CHANGELOG.md
MCP_MANIFEST := mcp-servers/themis-lake/Cargo.toml
MCP_LOCKFILE := mcp-servers/themis-lake/Cargo.lock
MCP_CHANGELOG := mcp-servers/themis-lake/CHANGELOG.md
MCP_PYTHON_DIR := mcp-servers/themis-lake/python
ADK_DOCKERFILE := mcp-servers/ai-dev-kit/Dockerfile

DEFAULT_BRANCH ?= master

.PHONY: help release-cli release-mcp release-ai-dev-kit \
        cli-test cli-build cli-package \
        mcp-test mcp-python-sync mcp-build mcp-dev-build \
        mcp-databricks-build mcp-databricks-package mcp-databricks-smoke \
        mcp-databricks-smoke-remote mcp-databricks-deploy _smoke-handshake \
        require-version require-clean require-on-default require-gh

help:
	@echo "Maintainer targets:"
	@echo "  make release-cli         VERSION=<x.y.z>   # opens a release PR for the CLI"
	@echo "  make release-mcp         VERSION=<x.y.z>   # opens a release PR for the themis-lake MCP server"
	@echo "  make release-ai-dev-kit  VERSION=<x.y.z>   # opens a release PR for the ai-dev-kit MCP wrapper"
	@echo "                                             # VERSION must match the upstream ai-dev-kit release tag"
	@echo "                                             # (bump AI_DEV_KIT_REF in the Dockerfile first)"
	@echo ""
	@echo "CI targets (called from .github/workflows):"
	@echo "  make cli-test"
	@echo "  make cli-build   TARGET=<rust-target>"
	@echo "  make cli-package TARGET=<rust-target>"
	@echo "  make mcp-test"
	@echo "  make mcp-build       (build production runtime image locally)"
	@echo "  make mcp-dev-build   (build dev image with Rust toolchain + venv for local test runs)"
	@echo ""
	@echo "Deploy the MCP server as a Databricks App (build/test the artifact locally):"
	@echo "  make mcp-databricks-build     (build the Ubuntu 22.04 / Python 3.11 artifact via Docker)"
	@echo "  make mcp-databricks-package   VERSION=<x.y.z> [THEMIS_GIT_OWNER=... THEMIS_GIT_REPO=... THEMIS_GIT_BRANCH=...]"
	@echo "                                  # renders app.yaml from the template and produces the deploy tarball"
	@echo "  make mcp-databricks-smoke     (spin the packaged binary on http://127.0.0.1:8000/mcp with a local wiki)"
	@echo "  make mcp-databricks-smoke-remote APP_NAME=<name>"
	@echo "                                  # same handshake against the deployed Databricks App URL,"
	@echo "                                  # using the caller's databricks CLI auth token"
	@echo "  make mcp-databricks-deploy    APP_NAME=<name> VERSION=<x.y.z> [THEMIS_GIT_*=...]"
	@echo "                                  # ensures the app + secret scope + resource grant exist, then"
	@echo "                                  # syncs + deploys via the databricks CLI (must be pre-authenticated)."
	@echo "                                  # If \$$THEMIS_GIT_TOKEN is unset, prompts silently on the TTY on"
	@echo "                                  # first deploy / rotation; otherwise reuses the stored secret."
	@echo ""
	@echo "Run the assistant-behavior evals (promptfoo + opencode + Ollama + themis-lake MCP):"
	@echo "  make evals-up      (preflight: check + install deps, then start the eval MCP container)"
	@echo "  make evals-smoke   (run ONE fixed prompt through the full loop — quickest e2e check)"
	@echo "  make evals-run     (run the promptfoo suite; prints a pass/fail table, then tears down)"
	@echo "  make evals-down    (remove the eval MCP container — only after evals-up / evals-smoke)"
	@echo "                     # model is fixed in evals/opencode.json (qwen3.5:4b)"

# ---------------------------------------------------------------------------
# Release cuts. These open a PR — no direct commit to master, no tag
# pushed by the human. The corresponding workflow does the tag push and
# the build/publish after the PR is merged.
# ---------------------------------------------------------------------------

release-cli: require-version require-clean require-on-default require-gh cli-test
	@echo "→ opening release PR on $(CLI_RELEASE_BRANCH)"
	@set -euo pipefail; \
	git fetch origin $(DEFAULT_BRANCH); \
	git checkout -b "$(CLI_RELEASE_BRANCH)" "origin/$(DEFAULT_BRANCH)"; \
	$(MAKE) --no-print-directory _bump-version MANIFEST=$(CLI_MANIFEST) VERSION=$(VERSION); \
	$(MAKE) --no-print-directory _stamp-changelog FILE=$(CLI_CHANGELOG) VERSION=$(VERSION); \
	cargo update --manifest-path $(CLI_MANIFEST) --workspace --offline; \
	git add $(CLI_MANIFEST) $(CLI_LOCKFILE) $(CLI_CHANGELOG); \
	git commit -m "release: themis cli $(VERSION)"; \
	git push -u origin "$(CLI_RELEASE_BRANCH)"; \
	gh pr create \
	  --base $(DEFAULT_BRANCH) \
	  --head "$(CLI_RELEASE_BRANCH)" \
	  --title "release: themis cli $(VERSION)" \
	  --body "Cuts \`$(CLI_TAG)\`. On merge, the \`release-cli\` workflow tags this commit and publishes binaries to the GitHub Release."; \
	git checkout $(DEFAULT_BRANCH); \
	echo "✓ release PR opened — merge it to publish $(CLI_TAG)"

release-mcp: require-version require-clean require-on-default require-gh mcp-test
	@echo "→ opening release PR on $(MCP_RELEASE_BRANCH)"
	@set -euo pipefail; \
	git fetch origin $(DEFAULT_BRANCH); \
	git checkout -b "$(MCP_RELEASE_BRANCH)" "origin/$(DEFAULT_BRANCH)"; \
	$(MAKE) --no-print-directory _bump-version MANIFEST=$(MCP_MANIFEST) VERSION=$(VERSION); \
	$(MAKE) --no-print-directory _stamp-changelog FILE=$(MCP_CHANGELOG) VERSION=$(VERSION); \
	cargo update --manifest-path $(MCP_MANIFEST) --workspace --offline; \
	git add $(MCP_MANIFEST) $(MCP_LOCKFILE) $(MCP_CHANGELOG); \
	git commit -m "release: themis-lake mcp server $(VERSION)"; \
	git push -u origin "$(MCP_RELEASE_BRANCH)"; \
	gh pr create \
	  --base $(DEFAULT_BRANCH) \
	  --head "$(MCP_RELEASE_BRANCH)" \
	  --title "release: themis-lake mcp server $(VERSION)" \
	  --body "Cuts \`$(MCP_TAG)\`. On merge, the \`release-mcp-themis-lake\` workflow tags this commit and pushes the GHCR image."; \
	git checkout $(DEFAULT_BRANCH); \
	echo "✓ release PR opened — merge it to publish $(MCP_TAG)"

# The ai-dev-kit image is a thin wrapper around the upstream project.
# Its release version tracks the upstream ref exactly — VERSION must
# equal the `AI_DEV_KIT_REF` value in the Dockerfile (minus `v`). The
# recipe rewrites the Dockerfile's `ARG AI_DEV_KIT_REF=...` line if the
# caller hasn't already, then opens the release PR. On merge the
# release-mcp-ai-dev-kit workflow verifies the pin matches and publishes
# `ghcr.io/<owner>/<repo>/ai-dev-kit:vX.Y.Z` + `:latest`.
release-ai-dev-kit: require-version require-clean require-on-default require-gh
	@echo "→ opening release PR on $(ADK_RELEASE_BRANCH)"
	@set -euo pipefail; \
	git fetch origin $(DEFAULT_BRANCH); \
	git checkout -b "$(ADK_RELEASE_BRANCH)" "origin/$(DEFAULT_BRANCH)"; \
	current=$$(awk -F= '/^ARG AI_DEV_KIT_REF=/ {print $$2; exit}' $(ADK_DOCKERFILE)); \
	expected="v$(VERSION)"; \
	if [ "$$current" != "$$expected" ]; then \
	  echo "  ↻ bumping AI_DEV_KIT_REF: $$current → $$expected"; \
	  perl -i -pe 's/^ARG AI_DEV_KIT_REF=.*/ARG AI_DEV_KIT_REF=$(VERSION_V)/' $(ADK_DOCKERFILE); \
	else \
	  echo "  · AI_DEV_KIT_REF already at $$expected"; \
	fi; \
	git add $(ADK_DOCKERFILE); \
	git commit --allow-empty -m "release: ai-dev-kit mcp wrapper $(VERSION)"; \
	git push -u origin "$(ADK_RELEASE_BRANCH)"; \
	gh pr create \
	  --base $(DEFAULT_BRANCH) \
	  --head "$(ADK_RELEASE_BRANCH)" \
	  --title "release: ai-dev-kit mcp wrapper $(VERSION)" \
	  --body "Cuts \`$(ADK_TAG)\`. Tracks upstream \`v$(VERSION)\` (see [ai-dev-kit releases](https://github.com/databricks-solutions/ai-dev-kit/releases/tag/v$(VERSION))). On merge, the \`release-mcp-ai-dev-kit\` workflow tags this commit and pushes \`ghcr.io/$$(gh repo view --json nameWithOwner -q .nameWithOwner | tr '[:upper:]' '[:lower:]')/ai-dev-kit:v$(VERSION)\`."; \
	git checkout $(DEFAULT_BRANCH); \
	echo "✓ release PR opened — merge it to publish $(ADK_TAG)"

# `perl -i -pe 's/…$(VERSION_V)/'` — expanded here rather than inlined so
# the shell doesn't try to interpret the `$` in the perl expression.
VERSION_V := v$(VERSION)

# Internal helpers shared by the release-* recipes. Not invoked
# directly by humans — both take MANIFEST/FILE + VERSION on the
# command line so the cli and mcp paths share one implementation.
.PHONY: _bump-version _stamp-changelog

# Rewrite the first `version = "..."` line in $(MANIFEST).
_bump-version:
	@perl -i -pe 'BEGIN { $$n = 0 } s/^version *= *"[^"]+"/version = "$(VERSION)"/ and $$n++ <= 0' $(MANIFEST)

# Roll $(FILE)'s `## [Unreleased]` header into a dated `## [X.Y.Z]`
# and re-insert an empty `[Unreleased]` block above it, so the next
# release has somewhere to accumulate. Date stays UTC to avoid
# time-zone-dependent diffs.
_stamp-changelog:
	@set -euo pipefail; \
	if ! grep -q '^## \[Unreleased\]' $(FILE); then \
	  echo "✗ $(FILE) has no '## [Unreleased]' header — refusing to stamp"; \
	  exit 2; \
	fi; \
	today=$$(date -u +%Y-%m-%d); \
	perl -i -pe 's/^## \[Unreleased\].*$$/## [Unreleased]\n\n## [$(VERSION)] - '"$$today"'/' $(FILE)

# ---------------------------------------------------------------------------
# CLI build/test steps used by the release-cli workflow. Plain `cargo`
# invocations factored out so the same commands run locally and in CI.
# ---------------------------------------------------------------------------

cli-test:
	cargo test --manifest-path $(CLI_MANIFEST)

cli-build:
	@if [ -z "$(TARGET)" ]; then echo "usage: make cli-build TARGET=<rust-target>"; exit 2; fi
	cargo build --release --manifest-path $(CLI_MANIFEST) --target $(TARGET)

# Produce themis-<target>.tar.gz in the repo root, so the workflow's
# upload-artifacts step finds it without path acrobatics. Stage under
# the workspace (not /tmp) so the same recipe works under sandboxes
# that restrict TMPDIR (e.g. local Make runs from within Claude Code).
cli-package:
	@if [ -z "$(TARGET)" ]; then echo "usage: make cli-package TARGET=<rust-target>"; exit 2; fi
	@set -euo pipefail; \
	STAGE="cli/target/$(TARGET)/release/.pkg-stage"; \
	rm -rf "$$STAGE"; \
	mkdir -p "$$STAGE"; \
	cp "cli/target/$(TARGET)/release/themis" "$$STAGE/themis"; \
	tar -C "$$STAGE" -czf "themis-$(TARGET).tar.gz" themis; \
	rm -rf "$$STAGE"; \
	echo "✓ themis-$(TARGET).tar.gz"

# ---------------------------------------------------------------------------
# MCP server test/build steps.
#
# Two Dockerfile targets exist:
#   runtime  — the production image: slim binary + python-site, no toolchain.
#              Published to GHCR by the release-mcp-themis-lake workflow.
#   dev      — extends the base Python image with Rust, uv, and the full
#              source + venv so the test suite can run inside Docker.
#              Built by CI in the resolve job; never pushed.
#
# `mcp-test` (bare cargo) is still used locally where the toolchain and
# venv are already present. CI always uses the dev image.
# ---------------------------------------------------------------------------

# The python-backed tools spawn a real interpreter from
# `$(MCP_PYTHON_DIR)/.venv`, so the test suite needs it present. `uv sync`
# is idempotent and fast, so we run it unconditionally before the tests to
# spare contributors the cryptic "python/.venv missing" panic.
mcp-python-sync:
	@command -v uv >/dev/null 2>&1 || { \
	  echo "error: 'uv' not found — install it (https://docs.astral.sh/uv/) so the MCP tests can build $(MCP_PYTHON_DIR)/.venv"; \
	  exit 1; \
	}
	uv sync --directory $(MCP_PYTHON_DIR)

mcp-test: mcp-python-sync
	cargo test --manifest-path $(MCP_MANIFEST)

mcp-build:
	docker build \
	  --target runtime \
	  -t themis-lake:latest \
	  -f mcp-servers/themis-lake/Dockerfile .

mcp-dev-build:
	docker build \
	  --target dev \
	  -t themis-lake:dev \
	  -f mcp-servers/themis-lake/Dockerfile .

# ---------------------------------------------------------------------------
# Deploy the MCP server as a Databricks App
#
# The Databricks Apps runtime is a managed Ubuntu 22.04 + Python 3.11
# environment; there is no BYO container path, so we can't just deploy the
# GHCR image. Instead, `mcp-databricks-build` produces a binary + python-site
# pair that's ABI-matched to that runtime (see the `mcp-databricks-builder`
# Dockerfile stage), and `mcp-databricks-package` bundles them with a
# rendered `app.yaml` into a tarball that `databricks sync` + `databricks
# apps deploy` can consume.
#
# `mcp-databricks-smoke` is the local end-to-end check: run the packaged
# binary against a local wiki over HTTP and verify tools/list responds. It
# is the same shape as the workflow's smoke step so you can debug packaging
# issues without pushing anything.
# ---------------------------------------------------------------------------

MCP_DATABRICKS_BUILD_DIR := mcp-servers/themis-lake/target/databricks-app
MCP_DATABRICKS_ARTIFACT_DIR := $(MCP_DATABRICKS_BUILD_DIR)/artifact
MCP_DATABRICKS_TEMPLATE := mcp-servers/themis-lake/databricks-app/app.yaml.tmpl
MCP_DATABRICKS_TARBALL := $(MCP_DATABRICKS_BUILD_DIR)/themis-lake-mcp-databricks-app-$(VERSION).tar.gz
# Defaults chosen to match this repo's own wiki so `make mcp-databricks-smoke`
# and `make mcp-databricks-deploy` work out of the box for forks that keep the
# same repo layout. Override on the command line to point elsewhere.
THEMIS_GIT_OWNER ?= epilif1017a
THEMIS_GIT_REPO ?= themis-lake
THEMIS_GIT_BRANCH ?= master

# Databricks Apps runs linux/amd64, so the deploy artifact must be built for
# that platform. CI (ubuntu-latest) is native amd64. On Apple Silicon,
# Docker's default QEMU emulation segfaults rustc during builds — enable
# Rosetta in Docker Desktop ("Use Rosetta for x86/amd64 emulation") and it
# just works. If you need a native-arch smoke locally without deploying,
# override with `make mcp-databricks-build MCP_DATABRICKS_PLATFORM=linux/arm64`.
MCP_DATABRICKS_PLATFORM ?= linux/amd64

# Build the Ubuntu 22.04 / Python 3.11 stage, then extract the two artifacts
# (`themis-lake` binary + `python-site/`) to $(MCP_DATABRICKS_BUILD_DIR)/staging.
mcp-databricks-build:
	@rm -rf $(MCP_DATABRICKS_BUILD_DIR)/staging
	@mkdir -p $(MCP_DATABRICKS_BUILD_DIR)/staging
	docker build \
	  --target mcp-databricks-builder \
	  --platform $(MCP_DATABRICKS_PLATFORM) \
	  -t themis-lake:mcp-databricks-app \
	  -f mcp-servers/themis-lake/Dockerfile .
	@# `docker cp` needs a container to copy from — spin one from the image,
	@# extract from the two paths the builder stage produces
	@# (target/release/ and /opt/python-site), then discard. `set -e` + `&&`
	@# between the cp calls fails the recipe on a partial extraction rather
	@# than silently packaging a broken staging tree.
	@set -euo pipefail; \
	  cid=$$(docker create --platform $(MCP_DATABRICKS_PLATFORM) themis-lake:mcp-databricks-app); \
	  trap "docker rm -f $$cid >/dev/null" EXIT; \
	  docker cp $$cid:/app/mcp-servers/themis-lake/target/release/themis-lake $(MCP_DATABRICKS_BUILD_DIR)/staging/themis-lake \
	    && docker cp $$cid:/opt/python-site $(MCP_DATABRICKS_BUILD_DIR)/staging/python-site
	@echo "✓ artifacts extracted to $(MCP_DATABRICKS_BUILD_DIR)/staging (platform: $(MCP_DATABRICKS_PLATFORM))"

# Assemble the tarball: binary + python-site + rendered app.yaml. envsubst
# fills the three THEMIS_GIT_* literals in the template; the token is left
# as a `valueFrom` and resolved by Databricks at runtime.
mcp-databricks-package: require-version mcp-databricks-build
	@if [ "$(MCP_DATABRICKS_PLATFORM)" != "linux/amd64" ]; then \
	  echo "✗ MCP_DATABRICKS_PLATFORM=$(MCP_DATABRICKS_PLATFORM) — Databricks Apps runs linux/amd64 only."; \
	  echo "  Run without the override, or with MCP_DATABRICKS_PLATFORM=linux/amd64."; \
	  exit 2; \
	fi
	@rm -rf $(MCP_DATABRICKS_ARTIFACT_DIR)
	@mkdir -p $(MCP_DATABRICKS_ARTIFACT_DIR)
	@cp $(MCP_DATABRICKS_BUILD_DIR)/staging/themis-lake $(MCP_DATABRICKS_ARTIFACT_DIR)/themis-lake
	@chmod +x $(MCP_DATABRICKS_ARTIFACT_DIR)/themis-lake
	@cp -r $(MCP_DATABRICKS_BUILD_DIR)/staging/python-site $(MCP_DATABRICKS_ARTIFACT_DIR)/python-site
	@THEMIS_GIT_OWNER=$(THEMIS_GIT_OWNER) \
	  THEMIS_GIT_REPO=$(THEMIS_GIT_REPO) \
	  THEMIS_GIT_BRANCH=$(THEMIS_GIT_BRANCH) \
	  envsubst '$${THEMIS_GIT_OWNER} $${THEMIS_GIT_REPO} $${THEMIS_GIT_BRANCH}' \
	  < $(MCP_DATABRICKS_TEMPLATE) > $(MCP_DATABRICKS_ARTIFACT_DIR)/app.yaml
	@tar -C $(MCP_DATABRICKS_ARTIFACT_DIR) -czf $(MCP_DATABRICKS_TARBALL) .
	@echo "✓ packaged $(MCP_DATABRICKS_TARBALL)"

# Local end-to-end: run the packaged linux/amd64 binary inside the same
# Ubuntu 22.04 image it was built against, against a local wiki (this
# repo). Hits /mcp with initialize + tools/list and asserts
# answer_from_wiki is advertised. Runs cross-arch on macOS via Rosetta —
# executing the amd64 binary directly on the host would fail with
# "cannot execute binary file".
mcp-databricks-smoke: mcp-databricks-build
	@echo "→ launching packaged binary in linux/amd64 container"
	@set -euo pipefail; \
	  docker rm -f themis-lake-smoke >/dev/null 2>&1 || true; \
	  docker run --rm -d --name themis-lake-smoke \
	    --platform $(MCP_DATABRICKS_PLATFORM) \
	    -p 127.0.0.1:8000:8000 \
	    -e THEMIS_TRANSPORT=http \
	    -e THEMIS_HTTP_HOST=0.0.0.0 \
	    -e THEMIS_HTTP_PORT=8000 \
	    -e THEMIS_SOURCE=local \
	    -e THEMIS_LOCAL_ROOT=/repo \
	    -e THEMIS_PYTHON_SITE=/opt/python-site \
	    -v $(CURDIR):/repo:ro \
	    --entrypoint /app/mcp-servers/themis-lake/target/release/themis-lake \
	    themis-lake:mcp-databricks-app >/dev/null; \
	  trap "docker rm -f themis-lake-smoke >/dev/null 2>&1 || true" EXIT; \
	  $(MAKE) --no-print-directory _smoke-handshake \
	    SMOKE_URL=http://127.0.0.1:8000/mcp \
	    SMOKE_AUTH= \
	    SMOKE_LOG_CMD="docker logs themis-lake-smoke"

# Same JSON-RPC handshake as mcp-databricks-smoke but against the deployed
# Databricks App. Fetches the app URL from `databricks apps get` and
# authenticates with the caller's Databricks OAuth token — same pair the
# CLI itself uses, no PAT plumbing required. Set APP_NAME to select which
# app to hit; defaults to `mcp-themis-lake` so a fresh clone works out of
# the box.
mcp-databricks-smoke-remote: APP_NAME ?= mcp-themis-lake
mcp-databricks-smoke-remote:
	@if ! command -v jq >/dev/null 2>&1; then \
	  echo "✗ jq not on PATH — install jq"; exit 2; \
	fi
	@if ! command -v databricks >/dev/null 2>&1; then \
	  echo "✗ databricks CLI not on PATH"; exit 2; \
	fi
	@set -euo pipefail; \
	  echo "→ resolving app URL + auth token for $(APP_NAME)"; \
	  app_url=$$(databricks apps get $(APP_NAME) -o json | jq -r .url); \
	  if [ -z "$$app_url" ] || [ "$$app_url" = "null" ]; then \
	    echo "✗ apps get $(APP_NAME) returned no url — is the app deployed?"; \
	    exit 1; \
	  fi; \
	  token=$$(databricks auth token -o json | jq -r .access_token); \
	  if [ -z "$$token" ] || [ "$$token" = "null" ]; then \
	    echo "✗ databricks auth token returned no access_token — run 'databricks auth login --host …'"; \
	    exit 1; \
	  fi; \
	  $(MAKE) --no-print-directory _smoke-handshake \
	    SMOKE_URL=$$app_url/mcp \
	    SMOKE_AUTH="Bearer $$token" \
	    SMOKE_LOG_CMD="databricks apps logs $(APP_NAME) --tail-lines 40"

# Internal: drive an initialize → notifications/initialized → tools/list
# handshake against SMOKE_URL and assert `answer_from_wiki` is advertised.
# Optional SMOKE_AUTH is added as `Authorization: <SMOKE_AUTH>` — leave
# empty for unauthenticated (local docker) targets. SMOKE_LOG_CMD is run
# on failure to help diagnose (e.g. `docker logs …` or `databricks apps
# logs …`). Not intended to be called directly; use `mcp-databricks-smoke`
# or `mcp-databricks-smoke-remote`.
_smoke-handshake:
	@set -euo pipefail; \
	  auth_arg=""; \
	  if [ -n "$(SMOKE_AUTH)" ]; then auth_arg="-H \"Authorization: $(SMOKE_AUTH)\""; fi; \
	  init='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"smoke","version":"0"}}}'; \
	  work=$$(mktemp -d); \
	  trap "rm -rf $$work" EXIT; \
	  headers=$$work/headers; \
	  body=$$work/body; \
	  session=""; \
	  for i in $$(seq 1 30); do \
	    : > "$$headers"; \
	    if eval "curl -fsS -D $$headers -o $$body -X POST '$(SMOKE_URL)' \
	         $$auth_arg \
	         -H 'content-type: application/json' \
	         -H 'accept: application/json, text/event-stream' \
	         -d '$$init' >/dev/null 2>&1"; then \
	      session=$$(grep -i '^mcp-session-id:' "$$headers" | awk '{print $$2}' | tr -d '\r'); \
	      if [ -n "$$session" ]; then break; fi; \
	    fi; \
	    sleep 1; \
	  done; \
	  if [ -z "$$session" ]; then \
	    echo "✗ initialize never succeeded within 30s against $(SMOKE_URL)"; \
	    if [ -n "$(SMOKE_LOG_CMD)" ]; then \
	      echo "--- server logs ---"; \
	      $(SMOKE_LOG_CMD) 2>&1 | tail -40 || true; \
	    fi; \
	    echo "--- last response body (if any) ---"; \
	    cat "$$body" 2>/dev/null || true; \
	    exit 1; \
	  fi; \
	  eval "curl -fsS -X POST '$(SMOKE_URL)' \
	    $$auth_arg \
	    -H 'mcp-session-id: $$session' \
	    -H 'content-type: application/json' \
	    -H 'accept: application/json, text/event-stream' \
	    -d '{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}' >/dev/null"; \
	  resp=$$(eval "curl -fsS -X POST '$(SMOKE_URL)' \
	    $$auth_arg \
	    -H 'mcp-session-id: $$session' \
	    -H 'content-type: application/json' \
	    -H 'accept: application/json, text/event-stream' \
	    -d '{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}'"); \
	  echo "$$resp"; \
	  echo "$$resp" | grep -q '"answer_from_wiki"' \
	    || { echo "✗ tools/list did not include answer_from_wiki"; exit 1; }; \
	  echo "✓ streamable-http smoke test passed"

# Configuration knobs for provisioning. Kept as constants because the app
# and secret names have to match what `app.yaml.tmpl` references
# (valueFrom: themis-git-token) — moving them here would break that
# contract silently. Override only if you know what you're doing.
MCP_DATABRICKS_SECRET_SCOPE ?= themis-lake
MCP_DATABRICKS_SECRET_KEY ?= themis-git-token
MCP_DATABRICKS_APP_CONFIG_TEMPLATE := mcp-servers/themis-lake/databricks-app/app-config.json.tmpl

# Export THEMIS_GIT_TOKEN into the recipe's environment so the deploy target
# can read it as a shell variable (`$$THEMIS_GIT_TOKEN`) rather than a make
# expansion (`$(THEMIS_GIT_TOKEN)`) — that keeps the token out of the recipe
# text seen by `make -n`, out of the shell's parsed command line, and off
# argv (the CLI reads it from stdin).
export THEMIS_GIT_TOKEN

# Deploy via the databricks CLI. Idempotent, does everything needed to get
# the app running on a fresh workspace or refresh an existing one:
#
#   1. Ensure the secret scope exists.
#   2. Resolve the GitHub PAT and upsert the secret. Preference order:
#         a. $THEMIS_GIT_TOKEN in the environment (CI via workflow `env:`,
#            or exported locally before invoking make).
#         b. Silent TTY prompt (interactive local runs). Nothing lands in
#            shell history, argv, or `make -n` output.
#         c. If neither is available AND the secret already exists in
#            Databricks, reuse it as-is (routine redeploy).
#      A first deploy / rotation without a token in a non-interactive
#      session hard-fails with clear guidance.
#   3. Ensure the Databricks App exists with the resource grant that binds
#      `valueFrom: themis-git-token` (in app.yaml) to the secret above.
#      Databricks separates resource *declaration* (on the app object,
#      with a permission grant) from resource *reference* (in app.yaml)
#      so repo write access can't silently escalate to secret scopes —
#      the grant is done via `databricks apps create/update --json`.
#   4. Sync the packaged artifact and trigger the deploy.
#
# The caller must be authenticated on the host (`databricks auth login
# --host …`, or DATABRICKS_HOST/DATABRICKS_TOKEN env vars in CI). VERSION
# is used only to name the tarball; the deploy itself just syncs the
# artifact directory.
mcp-databricks-deploy: require-version mcp-databricks-package
	@if ! command -v databricks >/dev/null 2>&1; then \
	  echo "✗ databricks CLI not on PATH — install from https://docs.databricks.com/dev-tools/cli/install.html"; \
	  exit 2; \
	fi
	@if [ -z "$(APP_NAME)" ]; then \
	  echo "APP_NAME is required, e.g. make mcp-databricks-deploy APP_NAME=mcp-themis-lake VERSION=0.2.0"; \
	  exit 2; \
	fi
	@if ! command -v jq >/dev/null 2>&1; then \
	  echo "✗ jq not on PATH — install jq (matches the repo convention used in skills/, README)"; \
	  exit 2; \
	fi
	@set -euo pipefail; \
	  scope=$(MCP_DATABRICKS_SECRET_SCOPE); \
	  key=$(MCP_DATABRICKS_SECRET_KEY); \
	  work=$$(mktemp -d); \
	  trap "rm -rf $$work" EXIT; \
	  if databricks secrets list-scopes -o json \
	       | jq -e --arg s "$$scope" 'if type == "array" then .[]? else .scopes[]? end | select(.name==$$s)' >/dev/null; then \
	    echo "· secret scope $$scope already exists"; \
	  else \
	    echo "→ creating secret scope $$scope"; \
	    databricks secrets create-scope $$scope; \
	  fi; \
	  secret_exists=false; \
	  set +e; \
	  databricks secrets list-secrets $$scope -o json 2>/dev/null \
	    | jq -e --arg k "$$key" 'if type == "array" then .[]? else .secrets[]? end | select(.key==$$k)' >/dev/null 2>&1; \
	  rc=$$?; \
	  set -e; \
	  if [ "$$rc" = "0" ]; then secret_exists=true; fi; \
	  if [ -n "$${THEMIS_GIT_TOKEN:-}" ]; then \
	    echo "→ upserting secret $$scope/$$key (from THEMIS_GIT_TOKEN env)"; \
	    printf '%s' "$$THEMIS_GIT_TOKEN" | databricks secrets put-secret $$scope $$key >/dev/null; \
	  elif [ -e /dev/tty ]; then \
	    if $$secret_exists; then \
	      prompt_hint="press Enter to reuse the existing secret"; \
	    else \
	      prompt_hint="required — no existing secret to reuse"; \
	    fi; \
	    printf 'GitHub PAT for %s/%s (%s): ' "$$scope" "$$key" "$$prompt_hint" > /dev/tty; \
	    IFS= read -rs entered < /dev/tty; \
	    printf '\n' > /dev/tty; \
	    if [ -n "$$entered" ]; then \
	      echo "→ upserting secret $$scope/$$key (from prompt)"; \
	      printf '%s' "$$entered" | databricks secrets put-secret $$scope $$key >/dev/null; \
	      unset entered; \
	    elif $$secret_exists; then \
	      echo "· reusing existing secret $$scope/$$key"; \
	    else \
	      echo "✗ secret $$scope/$$key does not exist and no token was entered"; \
	      exit 2; \
	    fi; \
	  else \
	    if $$secret_exists; then \
	      echo "· THEMIS_GIT_TOKEN not set and non-interactive — reusing existing secret $$scope/$$key"; \
	    else \
	      echo "✗ secret $$scope/$$key does not exist and no THEMIS_GIT_TOKEN in env (non-interactive session)"; \
	      echo "   Pass THEMIS_GIT_TOKEN=<pat> or run interactively so the deploy can prompt for it."; \
	      exit 2; \
	    fi; \
	  fi; \
	  cfg=$$work/app-config.json; \
	  APP_NAME=$(APP_NAME) SCOPE=$$scope SECRET_KEY=$$key \
	    envsubst '$${APP_NAME} $${SCOPE} $${SECRET_KEY}' \
	    < $(MCP_DATABRICKS_APP_CONFIG_TEMPLATE) > $$cfg; \
	  if databricks apps get $(APP_NAME) >/dev/null 2>&1; then \
	    echo "→ updating app $(APP_NAME) (resource grant)"; \
	    databricks apps update $(APP_NAME) --json "@$$cfg" >/dev/null; \
	  else \
	    echo "→ creating app $(APP_NAME) (with resource grant)"; \
	    databricks apps create --json "@$$cfg" >/dev/null; \
	  fi; \
	  user=$$(databricks current-user me -o json | jq -r .userName); \
	  remote="/Users/$$user/$(APP_NAME)"; \
	  stage=$$work/sync; \
	  mkdir -p "$$stage"; \
	  cp -a $(MCP_DATABRICKS_ARTIFACT_DIR)/. "$$stage/"; \
	  echo "→ syncing $$stage → $$remote"; \
	  databricks sync --full "$$stage" "$$remote"; \
	  echo "→ granting the app SP CAN_READ on $$remote"; \
	  sp_id=$$(databricks apps get $(APP_NAME) -o json | jq -r .service_principal_client_id); \
	  dir_id=$$(databricks workspace get-status "$$remote" -o json | jq -r .object_id); \
	  databricks workspace update-permissions directories $$dir_id --json "{\"access_control_list\":[{\"service_principal_name\":\"$$sp_id\",\"permission_level\":\"CAN_READ\"}]}" >/dev/null; \
	  echo "→ deploying $(APP_NAME) from /Workspace$$remote"; \
	  databricks apps deploy $(APP_NAME) --source-code-path "/Workspace$$remote"; \
	  echo "✓ deploy triggered — watch progress with 'databricks apps get $(APP_NAME)'"

# ---------------------------------------------------------------------------
# Guard rails for the release-* targets.
# ---------------------------------------------------------------------------

require-version:
	@if [ -z "$(VERSION)" ]; then \
	  echo "VERSION is required, e.g. make release-cli VERSION=0.2.0"; \
	  exit 2; \
	fi

require-clean:
	@if [ -n "$$(git status --porcelain)" ]; then \
	  echo "✗ working tree is dirty — commit or stash first"; \
	  git status --short; \
	  exit 2; \
	fi

require-on-default:
	@branch=$$(git rev-parse --abbrev-ref HEAD); \
	if [ "$$branch" != "$(DEFAULT_BRANCH)" ]; then \
	  echo "✗ not on $(DEFAULT_BRANCH) (currently on $$branch)"; \
	  exit 2; \
	fi

require-gh:
	@if ! command -v gh >/dev/null 2>&1; then \
	  echo "✗ gh CLI not on PATH — install from https://cli.github.com/"; \
	  exit 2; \
	fi; \
	if ! gh auth status >/dev/null 2>&1; then \
	  echo "✗ gh is not authenticated — run \`gh auth login\` first"; \
	  exit 2; \
	fi

# Assistant-behavior eval targets live in their own include so the harness
# stays self-contained under evals/. Placed last so `help` remains the
# default goal.
include evals/Makefile.include

