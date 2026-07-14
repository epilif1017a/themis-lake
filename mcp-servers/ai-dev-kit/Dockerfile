# Pin to linux/amd64 because plutoprint (a transitive dependency of
# databricks-tools-core) ships prebuilt wheels only for manylinux_2_28_x86_64;
# building from source on linux/arm64 needs a C/C++ toolchain + plutobook's
# native deps and isn't worth the image bloat. On Apple Silicon this runs
# under emulation — fine for an I/O-bound MCP server.
FROM --platform=linux/amd64 python:3.12-slim AS builder

ARG AI_DEV_KIT_REF=v0.1.12

# Use the official uv distroless image rather than `pip install uv`: the
# pip-installed uv wheel segfaults under QEMU when this image is built on
# linux/arm64 hosts, but the binary from the upstream image runs fine.
COPY --from=ghcr.io/astral-sh/uv:0.8 /uv /usr/local/bin/uv

RUN apt-get update \
    && apt-get install -y --no-install-recommends git \
    && rm -rf /var/lib/apt/lists/*

RUN git clone --depth 1 --branch ${AI_DEV_KIT_REF} \
    https://github.com/databricks-solutions/ai-dev-kit.git /opt/ai-dev-kit

RUN uv venv /opt/venv \
    && uv pip install --python /opt/venv/bin/python --no-cache \
        /opt/ai-dev-kit/databricks-tools-core \
        /opt/ai-dev-kit/databricks-mcp-server


FROM --platform=linux/amd64 python:3.12-slim

# Upgrade OS packages to clear known CVEs in the base image.
RUN apt-get update \
    && apt-get upgrade -y \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /opt/venv /opt/venv
COPY --from=builder /opt/ai-dev-kit/databricks-mcp-server/run_server.py /opt/run_server.py

RUN useradd --system --create-home --uid 1000 mcp
USER mcp

# The container expects DATABRICKS_HOST and DATABRICKS_TOKEN in its
# env. See the README for a one-liner that resolves both from a
# ~/.databrickscfg profile on the host so short-lived OAuth tokens
# refresh on every launch.

ENTRYPOINT ["/opt/venv/bin/python", "/opt/run_server.py"]
