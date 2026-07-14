# syntax=docker/dockerfile:1.7

# Pin Python once — the rust-builder, py-builder, and runtime images must all
# agree on the minor version because PyO3 links libpython at build time.
ARG PYTHON_IMAGE=python:3.14-slim-bookworm

# ── Rust build stage ─────────────────────────────────────────────────────────
# Start from the same Python image as the runtime so the libpython we link
# against is identical to the one that loads at runtime.
FROM ${PYTHON_IMAGE} AS rust-builder
ENV CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    PATH=/usr/local/cargo/bin:$PATH
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates build-essential pkg-config \
    && rm -rf /var/lib/apt/lists/* \
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.89.0 --profile minimal

WORKDIR /app

# Cache deps before pulling in source.
COPY mcp-servers/themis-lake/Cargo.toml mcp-servers/themis-lake/Cargo.lock ./mcp-servers/themis-lake/
RUN mkdir mcp-servers/themis-lake/src \
    && echo 'fn main() {}' > mcp-servers/themis-lake/src/main.rs \
    && cargo build --release --manifest-path mcp-servers/themis-lake/Cargo.toml \
    && cargo clean --release -p themis-lake --manifest-path mcp-servers/themis-lake/Cargo.toml \
    && rm -rf mcp-servers/themis-lake/src

COPY mcp-servers/themis-lake/src ./mcp-servers/themis-lake/src
RUN cargo build --release --manifest-path mcp-servers/themis-lake/Cargo.toml

# ── Python build stage ───────────────────────────────────────────────────────
# Installs the themis_tools package + its PyPI deps into a self-contained
# directory we can copy straight into the runtime image.
FROM ${PYTHON_IMAGE} AS py-builder
COPY --from=ghcr.io/astral-sh/uv:0.8 /uv /usr/local/bin/uv
WORKDIR /py
COPY mcp-servers/themis-lake/python/pyproject.toml ./
COPY mcp-servers/themis-lake/python/themis_tools ./themis_tools
# Install into /opt/python-site (a single sys.path-able directory) — this
# bundles cowsay + themis_tools where the Rust binary expects to find them.
RUN uv pip install --target /opt/python-site --no-compile .

# ── Runtime image ────────────────────────────────────────────────────────────
FROM ${PYTHON_IMAGE} AS runtime
RUN useradd --system --create-home --uid 1000 mcp

COPY --from=rust-builder /app/mcp-servers/themis-lake/target/release/themis-lake /usr/local/bin/themis-lake
COPY --from=py-builder /opt/python-site /app/python-site

ENV THEMIS_PYTHON_SITE=/app/python-site \
    THEMIS_SOURCE=github
# THEMIS_GIT_OWNER / THEMIS_GIT_REPO / THEMIS_GIT_BRANCH / THEMIS_GIT_TOKEN
# are all required at `docker run` time. The expected wiring is
# `docker run --env-file ~/.themis/config …` — that file is managed by
# `themis config set …` and shared with the CLI. The server fails fast
# at startup if any of the four is unset.

USER mcp
ENTRYPOINT ["/usr/local/bin/themis-lake"]

# ── Dev image ─────────────────────────────────────────────────────────────────
# Extends the runtime image with the Rust toolchain, uv, and the full source
# tree so the CI test suite can run inside Docker against the same Python
# environment that ships in production.
#
# NOT published to GHCR — built locally in CI by the release-mcp workflow and
# discarded after tests pass.
FROM ${PYTHON_IMAGE} AS dev
ENV CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    PATH=/usr/local/cargo/bin:$PATH

RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates build-essential pkg-config git \
    && rm -rf /var/lib/apt/lists/* \
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.89.0 --profile minimal

COPY --from=ghcr.io/astral-sh/uv:0.8 /uv /usr/local/bin/uv

WORKDIR /app
COPY mcp-servers/themis-lake/Cargo.toml mcp-servers/themis-lake/Cargo.lock ./mcp-servers/themis-lake/
COPY mcp-servers/themis-lake/python ./mcp-servers/themis-lake/python

# Warm Cargo dep cache before copying source.
RUN mkdir mcp-servers/themis-lake/src \
    && echo 'fn main() {}' > mcp-servers/themis-lake/src/main.rs \
    && cargo build --tests --manifest-path mcp-servers/themis-lake/Cargo.toml \
    && cargo clean -p themis-lake --manifest-path mcp-servers/themis-lake/Cargo.toml \
    && rm -rf mcp-servers/themis-lake/src

# Build the Python venv once so `cargo test` can find it at
# mcp-servers/themis-lake/python/.venv (expected by test_support::local_venv_site).
RUN uv sync --project mcp-servers/themis-lake/python

COPY mcp-servers/themis-lake/src ./mcp-servers/themis-lake/src
COPY mcp-servers/themis-lake/tests ./mcp-servers/themis-lake/tests

# ── MCP-server-as-Databricks-App builder ────────────────────────────────────
# Builds the artifact that lets the themis-lake MCP server run as a
# Databricks App. Databricks Apps runs on Ubuntu 22.04 with Python 3.11;
# this stage matches that runtime exactly so the resulting binary +
# python-site are ABI-compatible with what the platform loads at deploy
# time (PyO3 links libpython at build time, so a build against
# python:3.14-slim would refuse to load on Apps).
#
# Not published to GHCR — the `make mcp-databricks-package` target builds
# this stage locally, extracts the two artifacts (`themis-lake` binary and
# `python-site/`) into a tarball, and hands them to `databricks apps
# deploy`.
#
# The main `runtime` image above stays on 3.14/bookworm because the stdio
# Docker path has no ABI constraint from Databricks — its users get
# whatever Python we bake in.
FROM ubuntu:22.04 AS mcp-databricks-builder
ENV DEBIAN_FRONTEND=noninteractive \
    CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    PATH=/usr/local/cargo/bin:$PATH
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        curl ca-certificates build-essential pkg-config \
        python3.11 python3.11-dev python3.11-venv \
    && rm -rf /var/lib/apt/lists/* \
    && ln -sf /usr/bin/python3.11 /usr/local/bin/python3 \
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.89.0 --profile minimal

COPY --from=ghcr.io/astral-sh/uv:0.8 /uv /usr/local/bin/uv

WORKDIR /app

# Point PyO3 at the 3.11 interpreter explicitly — auto-detection can otherwise
# pick up a different `python3` on the PATH and link against the wrong ABI.
ENV PYO3_PYTHON=/usr/bin/python3.11

COPY mcp-servers/themis-lake/Cargo.toml mcp-servers/themis-lake/Cargo.lock ./mcp-servers/themis-lake/
RUN mkdir mcp-servers/themis-lake/src \
    && echo 'fn main() {}' > mcp-servers/themis-lake/src/main.rs \
    && cargo build --release --manifest-path mcp-servers/themis-lake/Cargo.toml \
    && cargo clean --release -p themis-lake --manifest-path mcp-servers/themis-lake/Cargo.toml \
    && rm -rf mcp-servers/themis-lake/src

COPY mcp-servers/themis-lake/src ./mcp-servers/themis-lake/src
RUN cargo build --release --manifest-path mcp-servers/themis-lake/Cargo.toml

# Build the Python site-packages against 3.11 so any native wheels are
# ABI-compatible with the Apps runtime.
COPY mcp-servers/themis-lake/python/pyproject.toml /py/
COPY mcp-servers/themis-lake/python/themis_tools /py/themis_tools
RUN uv pip install --python /usr/bin/python3.11 --target /opt/python-site --no-compile /py

# The Makefile's `mcp-databricks-build` extracts the two artifacts directly
# from `/app/mcp-servers/themis-lake/target/release/themis-lake` and
# `/opt/python-site` via `docker cp` — no in-image copy step needed.
