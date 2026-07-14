#!/usr/bin/env bash
#
# evals/preflight.sh — check (and, where safe, install) the dependencies the
# themis-lake eval harness needs, then hand off to mcp-up.sh.
#
# Philosophy: for the installable dependencies this script *installs* the
# missing piece after a prompt, then re-checks. The single exception is
# **docker** — operators run different runtimes (Docker Desktop, Rancher
# Desktop, colima, …), so a missing/unreachable daemon fails fast with a hint
# rather than the script guessing. promptfoo is never installed globally; it is
# provided on demand via `npx --yes` and only verified here.
#
# Consent: prompts before each install by default. Pass --yes (or set
# THEMIS_EVALS_ASSUME_YES=1, or run under CI) to approve every install
# non-interactively. Declining a prompt aborts with that dependency's distinct
# exit code and a copy-pasteable manual command.
#
# Distinct exit codes (also documented in evals/README.md):
#   10 docker   11 node   12 jq   13 ollama   14 ollama daemon
#   15 model    16 opencode   17 promptfoo   18 ~/.themis/config   19 port 8000

set -euo pipefail

# The eval model is fixed in evals/opencode.json; keep this in sync with it.
OPENCODE_MODEL="${OPENCODE_MODEL:-qwen3.5:4b}"
OLLAMA_HOST="${OLLAMA_HOST:-http://127.0.0.1:11434}"
THEMIS_CONFIG="${THEMIS_CONFIG:-$HOME/.themis/config}"
EVAL_PORT="${EVAL_PORT:-8000}"
EVAL_CONTAINER="${EVAL_CONTAINER:-themis-lake-eval}"

# --yes on the command line, THEMIS_EVALS_ASSUME_YES=1, or any CI env → auto-approve.
ASSUME_YES=0
for arg in "$@"; do
  case "$arg" in
    --yes|-y) ASSUME_YES=1 ;;
  esac
done
if [ "${THEMIS_EVALS_ASSUME_YES:-0}" = "1" ] || [ -n "${CI:-}" ]; then
  ASSUME_YES=1
fi

# ---- pretty output -------------------------------------------------------
info() { printf '  · %s\n' "$*"; }
ok()   { printf '  \033[32m✓\033[0m %s\n' "$*"; }
warn() { printf '  \033[33m!\033[0m %s\n' "$*" >&2; }
step() { printf '\n\033[1m%s\033[0m\n' "$*"; }
die()  { printf '  \033[31m✗\033[0m %s\n' "$1" >&2; exit "$2"; }

have() { command -v "$1" >/dev/null 2>&1; }

# confirm "<message>" — auto-yes under ASSUME_YES, else read Y/n from the TTY.
confirm() {
  if [ "$ASSUME_YES" = "1" ]; then
    info "auto-approving: $1"
    return 0
  fi
  local reply
  printf '  → %s [Y/n] ' "$1" >&2
  read -r reply </dev/tty || reply="n"
  case "$reply" in
    ""|y|Y|yes|YES) return 0 ;;
    *) return 1 ;;
  esac
}

# pm_install <brew-pkg> <apt-pkg> <dnf-pkg> — install via the detected package
# manager. brew on macOS; apt-get / dnf on Linux (via sudo). Returns non-zero
# if no supported manager is found so the caller can print a manual hint.
pm_install() {
  local brew_pkg="$1" apt_pkg="$2" dnf_pkg="$3"
  if have brew; then
    brew install "$brew_pkg"
  elif have apt-get; then
    sudo apt-get update && sudo apt-get install -y "$apt_pkg"
  elif have dnf; then
    sudo dnf install -y "$dnf_pkg"
  else
    return 1
  fi
}

is_macos() { [ "$(uname -s)" = "Darwin" ]; }

# ---- 1. docker (check-only) ---------------------------------------------
step "[1/10] docker"
if ! have docker; then
  die "docker not on PATH — install a container runtime (Docker Desktop, Rancher Desktop, or colima) and retry." 10
fi
if ! docker info >/dev/null 2>&1; then
  die "docker is installed but the daemon is unreachable — start Docker Desktop / Rancher Desktop / 'colima start' and retry." 10
fi
ok "docker present and daemon reachable"

# ---- 2. node + npx -------------------------------------------------------
step "[2/10] node + npx"
if ! have node || ! have npx; then
  warn "node/npx not found (promptfoo is fetched via 'npx --yes')"
  if confirm "install Node.js via the system package manager?"; then
    pm_install node nodejs nodejs || die "no supported package manager found — install Node.js manually: https://nodejs.org/" 11
  else
    die "declined — install Node.js manually: https://nodejs.org/" 11
  fi
  have node && have npx || die "Node.js install did not put node/npx on PATH — install manually: https://nodejs.org/" 11
fi
ok "node $(node --version) / npx present"

# ---- 3. jq ---------------------------------------------------------------
step "[3/10] jq"
if ! have jq; then
  warn "jq not found"
  if confirm "install jq via the system package manager?"; then
    pm_install jq jq jq || die "no supported package manager found — install jq manually (e.g. 'brew install jq')." 12
  else
    die "declined — install jq manually (e.g. 'brew install jq' / 'apt install jq')." 12
  fi
  have jq || die "jq install did not put jq on PATH." 12
fi
ok "jq present"

# ---- 4. ollama binary ----------------------------------------------------
step "[4/10] ollama"
if ! have ollama; then
  warn "ollama not found"
  if is_macos; then
    if confirm "install ollama via 'brew install ollama'?"; then
      brew install ollama || die "brew install ollama failed — see https://ollama.com/download" 13
    else
      die "declined — install ollama manually: https://ollama.com/download" 13
    fi
  else
    if confirm "install ollama via 'curl -fsSL https://ollama.com/install.sh | sh'?"; then
      curl -fsSL https://ollama.com/install.sh | sh || die "ollama install script failed — see https://ollama.com/download" 13
    else
      die "declined — install ollama manually: https://ollama.com/download" 13
    fi
  fi
  have ollama || die "ollama install did not put ollama on PATH." 13
fi
ok "ollama present"

# ---- 5. ollama daemon ----------------------------------------------------
step "[5/10] ollama daemon"
if ! curl -fsS "$OLLAMA_HOST/api/version" >/dev/null 2>&1; then
  warn "ollama daemon not reachable at $OLLAMA_HOST"
  if confirm "start 'ollama serve' in the background?"; then
    nohup ollama serve >/tmp/ollama-eval.log 2>&1 &
    info "started ollama serve (log: /tmp/ollama-eval.log) — waiting for it to answer…"
    for _ in $(seq 1 30); do
      if curl -fsS "$OLLAMA_HOST/api/version" >/dev/null 2>&1; then break; fi
      sleep 1
    done
  fi
  curl -fsS "$OLLAMA_HOST/api/version" >/dev/null 2>&1 \
    || die "ollama daemon still unreachable — run 'ollama serve' (or launch the app) and retry." 14
fi
ok "ollama daemon reachable"

# ---- 6. ollama model -----------------------------------------------------
step "[6/10] model: $OPENCODE_MODEL"
if ! ollama list 2>/dev/null | awk '{print $1}' | grep -qx "$OPENCODE_MODEL"; then
  warn "model '$OPENCODE_MODEL' not pulled"
  if confirm "run 'ollama pull $OPENCODE_MODEL'?"; then
    ollama pull "$OPENCODE_MODEL" || die "ollama pull $OPENCODE_MODEL failed." 15
  else
    die "declined — pull it with 'ollama pull $OPENCODE_MODEL'." 15
  fi
fi
ok "model '$OPENCODE_MODEL' available"

# ---- 7. opencode ---------------------------------------------------------
step "[7/10] opencode"
if ! have opencode; then
  warn "opencode not found"
  if is_macos && have brew; then
    if confirm "install opencode via 'brew install sst/tap/opencode'?"; then
      brew install sst/tap/opencode || die "brew install opencode failed — see https://opencode.ai/docs/install/" 16
    else
      die "declined — install opencode manually: https://opencode.ai/docs/install/" 16
    fi
  else
    if confirm "install opencode via 'curl -fsSL https://opencode.ai/install | bash'?"; then
      curl -fsSL https://opencode.ai/install | bash || die "opencode install script failed — see https://opencode.ai/docs/install/" 16
    else
      die "declined — install opencode manually: https://opencode.ai/docs/install/" 16
    fi
  fi
  have opencode || die "opencode install did not put opencode on PATH — you may need to open a new shell." 16
fi
ok "opencode present"

# ---- 8. promptfoo (verify via npx, no global install) --------------------
step "[8/10] promptfoo (npx)"
if ! npx --yes promptfoo@latest --version >/dev/null 2>&1; then
  die "'npx --yes promptfoo@latest --version' failed — check network access and that Node.js is healthy." 17
fi
ok "promptfoo resolves via npx"

# ---- 9. ~/.themis/config -------------------------------------------------
step "[9/10] $THEMIS_CONFIG"
if [ ! -f "$THEMIS_CONFIG" ]; then
  die "$THEMIS_CONFIG not found — run 'themis config set --repo … --branch … --themis-git-token …'." 18
fi
if ! grep -Eq '^THEMIS_GIT_TOKEN=.+' "$THEMIS_CONFIG"; then
  die "$THEMIS_CONFIG has no non-empty THEMIS_GIT_TOKEN= — set it with 'themis config set --themis-git-token …'." 18
fi
ok "themis config present with a token"

# ---- 10. port 127.0.0.1:8000 --------------------------------------------
step "[10/10] port 127.0.0.1:$EVAL_PORT"
port_holder=""
if have lsof; then
  port_holder="$(lsof -nP -iTCP@127.0.0.1:"$EVAL_PORT" -sTCP:LISTEN -t 2>/dev/null || true)"
fi
if [ -n "$port_holder" ]; then
  # Tolerate the case where our own eval container already holds the port.
  if docker ps --filter "name=^/${EVAL_CONTAINER}$" --format '{{.Names}}' 2>/dev/null | grep -qx "$EVAL_CONTAINER"; then
    ok "port held by the existing '$EVAL_CONTAINER' container — will be re-used"
  else
    die "port 127.0.0.1:$EVAL_PORT is in use by another process (PID $port_holder) — free it and retry." 19
  fi
else
  ok "port 127.0.0.1:$EVAL_PORT is free"
fi

step "preflight passed — all dependencies satisfied."
