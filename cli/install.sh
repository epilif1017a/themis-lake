#!/usr/bin/env bash
# themis CLI installer
#
# Usage (canonical public repo — no token needed):
#   curl -fsSL https://raw.githubusercontent.com/epilif1017a/themis-lake/master/cli/install.sh | bash
#
# Installing from a private fork? Export a PAT with Contents: read on
# that fork and point THEMIS_REPO at it:
#   export GITHUB_TOKEN=ghp_...
#   curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" \
#     https://raw.githubusercontent.com/<owner>/<repo>/master/cli/install.sh \
#     | THEMIS_REPO=<owner>/<repo> bash
#
# Overrides (read from environment):
#   GITHUB_TOKEN        GitHub PAT — only required for private forks.
#   THEMIS_REPO         GitHub repo to install from. Default: epilif1017a/themis-lake
#   THEMIS_VERSION      Release tag (e.g. v0.2.0 or cli-v0.2.0). Default: latest
#   THEMIS_INSTALL_DIR  Where to put the binary. Default: $HOME/.themis/bin

set -euo pipefail

REPO="${THEMIS_REPO:-epilif1017a/themis-lake}"
VERSION="${THEMIS_VERSION:-latest}"
INSTALL_DIR="${THEMIS_INSTALL_DIR:-$HOME/.themis/bin}"
GITHUB_TOKEN="${GITHUB_TOKEN:-}"

err()  { echo "themis-install: $*" >&2; }
info() { echo "themis-install: $*"; }

need() {
  command -v "$1" >/dev/null 2>&1 || { err "missing required command: $1"; exit 1; }
}

need curl
need tar
need uname
need mktemp

# Built once from GITHUB_TOKEN; shared by gh_api and gh_download.
AUTH_ARGS=()
[ -n "$GITHUB_TOKEN" ] && AUTH_ARGS=(-H "Authorization: Bearer $GITHUB_TOKEN")

TMP=$(mktemp -d) || { err "could not create temp directory"; exit 1; }
trap 'rm -rf "$TMP"' EXIT

# Call the GitHub API. Writes the response body to OUT, exits on HTTP errors.
gh_api() {
  local url="$1" out="$2"
  local http_code
  http_code=$(curl -sL \
    -H "Accept: application/vnd.github+json" \
    -H "X-GitHub-Api-Version: 2022-11-28" \
    ${AUTH_ARGS[@]+"${AUTH_ARGS[@]}"} \
    -o "$out" \
    -w "%{http_code}" \
    "$url") || true

  case "$http_code" in
    200) ;;
    401|403)
      err "GitHub API returned HTTP $http_code for: $url"
      err "if this is a private fork, export GITHUB_TOKEN to a PAT with Contents: read;"
      err "if it's a public repo, you may be hitting the unauthenticated rate limit —"
      err "  export GITHUB_TOKEN to any valid PAT (5000 req/h vs 60 req/h unauthenticated)."
      exit 1
      ;;
    404)
      err "GitHub API returned HTTP 404 for: $url"
      if [ -z "$GITHUB_TOKEN" ]; then
        err "check that THEMIS_REPO and THEMIS_VERSION are correct;"
        err "if the repo is private, export GITHUB_TOKEN and retry."
      else
        err "check that THEMIS_REPO and THEMIS_VERSION are correct."
      fi
      exit 1
      ;;
    *)
      err "GitHub API returned HTTP ${http_code:-unknown (curl transport error)} for: $url"
      exit 1
      ;;
  esac
}

# Download a GitHub release asset via the API. Works against public
# repos without a token and against private forks when GITHUB_TOKEN is
# set — the Accept header switches the response to the raw binary.
gh_download() {
  local url="$1" out="$2"
  local http_code
  http_code=$(curl -sL \
    -H "Accept: application/octet-stream" \
    ${AUTH_ARGS[@]+"${AUTH_ARGS[@]}"} \
    -o "$out" \
    -w "%{http_code}" \
    "$url") || true

  if [ "$http_code" != "200" ]; then
    err "download failed (HTTP $http_code) for $url"
    if [ "$http_code" = "401" ] || [ "$http_code" = "403" ]; then
      err "hit the unauthenticated rate limit or a private fork —"
      err "  export GITHUB_TOKEN to a PAT (public repos: any valid PAT;"
      err "  private forks: PAT with Contents: read on that fork)."
    elif [ "$http_code" = "404" ]; then
      err "check that THEMIS_REPO and THEMIS_VERSION are correct."
    fi
    exit 1
  fi
}

_os=$(uname -s)
_arch=$(uname -m)

case "$_os" in
  Darwin) OS=apple-darwin ;;
  Linux)  OS=unknown-linux-gnu ;;
  *)      err "unsupported OS: $_os — supported: Darwin, Linux"; exit 1 ;;
esac

case "$_arch" in
  x86_64|amd64)  ARCH=x86_64 ;;
  arm64|aarch64) ARCH=aarch64 ;;
  *)             err "unsupported architecture: $_arch — supported: x86_64, arm64/aarch64"; exit 1 ;;
esac

TARGET="${ARCH}-${OS}"

if [ "$VERSION" = "latest" ]; then
  info "resolving latest cli release for $REPO"
  gh_api "https://api.github.com/repos/${REPO}/releases?per_page=30" "$TMP/releases.json"
  VERSION=$(grep '"tag_name"' "$TMP/releases.json" \
    | grep '"cli-v' \
    | head -n1 \
    | sed 's/.*"tag_name": *"\([^"]*\)".*/\1/')
  if [ -z "$VERSION" ]; then
    err "could not resolve a 'cli-v*' release tag for $REPO"
    err "has a CLI release been cut? try THEMIS_VERSION=cli-vX.Y.Z."
    exit 1
  fi
fi

# Accept loose forms — v0.2.0 or 0.2.0 → cli-v0.2.0
case "$VERSION" in
  cli-*) ;;
  v*)    VERSION="cli-$VERSION" ;;
  *)     VERSION="cli-v$VERSION" ;;
esac

ASSET="themis-${TARGET}.tar.gz"
info "installing $VERSION ($TARGET) into $INSTALL_DIR"

gh_api "https://api.github.com/repos/${REPO}/releases/tags/${VERSION}" "$TMP/release.json"
# The `url` field precedes `name` in GitHub's asset objects; -B 8 gives a
# safe buffer in case GitHub ever adds fields between them.
ASSET_URL=$(grep -B 8 "\"name\": *\"${ASSET}\"" "$TMP/release.json" \
  | grep '"url": *"https://api.github.com' \
  | tail -n1 \
  | sed 's/.*"url": *"\([^"]*\)".*/\1/')

if [ -z "$ASSET_URL" ]; then
  err "asset '$ASSET' not found in release '$VERSION' of $REPO"
  err "check that the release exists and includes the asset for your platform."
  exit 1
fi

gh_download "$ASSET_URL" "$TMP/$ASSET"
tar -xzf "$TMP/$ASSET" -C "$TMP"

if [ ! -f "$TMP/themis" ]; then
  err "archive did not contain a 'themis' binary at the expected path"
  exit 1
fi

mkdir -p "$INSTALL_DIR"
mv -f "$TMP/themis" "$INSTALL_DIR/themis"
chmod +x "$INSTALL_DIR/themis"

info "installed $INSTALL_DIR/themis"
info "next step: run \`themis config set --repo OWNER/REPO --branch NAME --themis-git-token TOKEN\`"
info "  (the token is required by the themis-lake MCP server at runtime"
info "   to fetch wiki + skills from GitHub; the CLI itself doesn't use it)"

case ":${PATH:-}:" in
  *":$INSTALL_DIR:"*) ;;
  *)
    echo
    info "$INSTALL_DIR is not on your PATH."
    info "add this line to your shell rc (~/.bashrc, ~/.zshrc, ~/.config/fish/config.fish, ...):"
    echo
    echo "    export PATH=\"$INSTALL_DIR:\$PATH\""
    echo
    ;;
esac

"$INSTALL_DIR/themis" --version || true
