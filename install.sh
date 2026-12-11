#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

APP_NAME="Trip Planner"
APP_BUNDLE_NAME="${APP_NAME}.app"
MCP_BIN_NAME="trip-planner-mcp"

APP_DIR=""
BIN_DIR="${HOME}/.local/bin"
VAULT_ROOT="${HOME}/TripVault"
SKIP_APP=0
SKIP_MCP=0

usage() {
  cat <<EOF
Usage: ./install.sh [OPTIONS]

Build and install the Trip Planner desktop app and MCP server, then print the
MCP JSON configuration ready to paste into Gemini GUI / Antigravity.

Options:
  --app-dir <dir>   Directory to install "${APP_BUNDLE_NAME}"
                    (default: /Applications if writable, else ~/Applications)
  --bin-dir <dir>   Directory to install "${MCP_BIN_NAME}"
                    (default: ~/.local/bin)
  --vault <dir>     Vault directory to include in the printed MCP config
                    (default: ~/TripVault)
  --skip-app        Skip building and installing the desktop app
  --skip-mcp        Skip building and installing the MCP server binary
  -h, --help        Show this help message
EOF
}

expand_path() {
  local raw="$1"
  if [[ "$raw" == "~" ]]; then
    printf '%s\n' "$HOME"
  elif [[ "$raw" == "~/"* ]]; then
    printf '%s/%s\n' "$HOME" "${raw#~/}"
  else
    printf '%s\n' "$raw"
  fi
}

require_cmd() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "Error: required command '$1' was not found on PATH." >&2
    exit 1
  fi
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --app-dir)
      [[ $# -ge 2 ]] || { echo "Error: --app-dir requires a path." >&2; exit 1; }
      APP_DIR="$(expand_path "$2")"
      shift 2
      ;;
    --app-dir=*)
      APP_DIR="$(expand_path "${1#--app-dir=}")"
      shift
      ;;
    --bin-dir)
      [[ $# -ge 2 ]] || { echo "Error: --bin-dir requires a path." >&2; exit 1; }
      BIN_DIR="$(expand_path "$2")"
      shift 2
      ;;
    --bin-dir=*)
      BIN_DIR="$(expand_path "${1#--bin-dir=}")"
      shift
      ;;
    --vault)
      [[ $# -ge 2 ]] || { echo "Error: --vault requires a path." >&2; exit 1; }
      VAULT_ROOT="$(expand_path "$2")"
      shift 2
      ;;
    --vault=*)
      VAULT_ROOT="$(expand_path "${1#--vault=}")"
      shift
      ;;
    --skip-app)
      SKIP_APP=1
      shift
      ;;
    --skip-mcp)
      SKIP_MCP=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Error: unknown argument '$1'" >&2
      echo >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ -z "$APP_DIR" ]]; then
  if [[ -w "/Applications" ]]; then
    APP_DIR="/Applications"
  else
    APP_DIR="${HOME}/Applications"
  fi
fi

require_cmd cargo
require_cmd node

if [[ "$SKIP_APP" -eq 0 ]]; then
  require_cmd npm
  require_cmd npx
fi

cd "$REPO_ROOT"

INSTALLED_APP_PATH=""
INSTALLED_MCP_PATH="${BIN_DIR}/${MCP_BIN_NAME}"

# 1. Build & install main desktop application
if [[ "$SKIP_APP" -eq 0 ]]; then
  echo "==> Installing frontend dependencies (if needed)..."
  if [[ ! -d "${REPO_ROOT}/node_modules" ]]; then
    npm ci
  fi

  OS_NAME="$(uname -s)"
  if [[ "$OS_NAME" == "Darwin" ]]; then
    echo "==> Building ${APP_BUNDLE_NAME} (release)..."
    npx tauri build \
      --bundles app \
      --ignore-version-mismatches \
      --config '{"bundle":{"active":true}}'

    APP_BUNDLE_SRC="${REPO_ROOT}/target/release/bundle/macos/${APP_BUNDLE_NAME}"
    if [[ ! -d "$APP_BUNDLE_SRC" ]]; then
      echo "Error: expected app bundle not found at ${APP_BUNDLE_SRC}" >&2
      exit 1
    fi

    mkdir -p "$APP_DIR"
    INSTALLED_APP_PATH="${APP_DIR}/${APP_BUNDLE_NAME}"

    if pgrep -x "trip-planner" >/dev/null 2>&1; then
      echo "Note: Trip Planner is currently running. Restart it after installation to use the updated build."
    fi

    echo "==> Installing ${APP_BUNDLE_NAME} to ${INSTALLED_APP_PATH}..."
    rm -rf "$INSTALLED_APP_PATH"
    ditto "$APP_BUNDLE_SRC" "$INSTALLED_APP_PATH"
    xattr -dr com.apple.quarantine "$INSTALLED_APP_PATH" 2>/dev/null || true
  else
    echo "==> Building Trip Planner desktop binary (release)..."
    npx tauri build --no-bundle --ignore-version-mismatches

    APP_BIN_SRC="${REPO_ROOT}/target/release/trip-planner"
    if [[ ! -f "$APP_BIN_SRC" ]]; then
      echo "Error: expected desktop binary not found at ${APP_BIN_SRC}" >&2
      exit 1
    fi

    mkdir -p "$BIN_DIR"
    INSTALLED_APP_PATH="${BIN_DIR}/trip-planner"
    echo "==> Installing trip-planner binary to ${INSTALLED_APP_PATH}..."
    TMP_APP_BIN="${INSTALLED_APP_PATH}.tmp.$$"
    cp "$APP_BIN_SRC" "$TMP_APP_BIN"
    chmod 755 "$TMP_APP_BIN"
    mv -f "$TMP_APP_BIN" "$INSTALLED_APP_PATH"
  fi
fi

# 2. Build & install MCP server binary
if [[ "$SKIP_MCP" -eq 0 ]]; then
  echo "==> Building ${MCP_BIN_NAME} (release)..."
  cargo build --release -p trip-planner-mcp

  MCP_BIN_SRC="${REPO_ROOT}/target/release/${MCP_BIN_NAME}"
  if [[ ! -f "$MCP_BIN_SRC" ]]; then
    echo "Error: expected MCP binary not found at ${MCP_BIN_SRC}" >&2
    exit 1
  fi

  mkdir -p "$BIN_DIR"
  echo "==> Installing ${MCP_BIN_NAME} to ${INSTALLED_MCP_PATH}..."
  # Atomic swap so replacing a currently running MCP server never corrupts it
  TMP_MCP_BIN="${INSTALLED_MCP_PATH}.tmp.$$"
  cp "$MCP_BIN_SRC" "$TMP_MCP_BIN"
  chmod 755 "$TMP_MCP_BIN"
  mv -f "$TMP_MCP_BIN" "$INSTALLED_MCP_PATH"
  xattr -d com.apple.quarantine "$INSTALLED_MCP_PATH" 2>/dev/null || true

  MCP_VERSION="$("$INSTALLED_MCP_PATH" --version 2>&1)"
  echo "    Verified: ${MCP_VERSION}"
fi

echo
echo "================================================================================"
echo "Installation complete!"
if [[ -n "$INSTALLED_APP_PATH" ]]; then
  echo "  Desktop App : ${INSTALLED_APP_PATH}"
fi
if [[ "$SKIP_MCP" -eq 0 ]]; then
  echo "  MCP Binary  : ${INSTALLED_MCP_PATH}"
fi
echo "  Vault Path  : ${VAULT_ROOT}"
echo "================================================================================"

if [[ "$SKIP_MCP" -eq 0 && ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo
  echo "Note: ${BIN_DIR} is not on your PATH (not required for the MCP config below,"
  echo "since it uses the full path, but add it to ~/.zshrc if you want to run"
  echo "'${MCP_BIN_NAME}' directly in your terminal)."
fi

echo
echo "--------------------------------------------------------------------------------"
echo "Gemini Mac App (Connectors -> + Custom -> Local MCP)"
echo "--------------------------------------------------------------------------------"
echo "  Name        : Trip Planner"
echo "  Description : Plan visual trips, canvas cards/groups, schedules, and itineraries in your local Trip Planner Vault."
echo "  Command     : ${INSTALLED_MCP_PATH} --vault ${VAULT_ROOT}"
echo "  File Access : Check \"Allow full file access\" (required so the server can read/write ${VAULT_ROOT}, attach local photos, and export itineraries to ~/Downloads)"
echo
echo "--------------------------------------------------------------------------------"
echo "JSON MCP Config (Antigravity / Claude Desktop / Cursor / Gemini CLI)"
echo "--------------------------------------------------------------------------------"
echo
node -e '
const [command, vaultRoot] = process.argv.slice(1);
const config = {
  mcpServers: {
    "trip-planner": {
      command,
      args: [],
      env: {
        TRIP_PLANNER_VAULT_ROOT: vaultRoot,
      },
    },
  },
};
console.log(JSON.stringify(config, null, 2));
' "$INSTALLED_MCP_PATH" "$VAULT_ROOT"
echo
echo "If you already have other servers in \"mcpServers\", paste just the"
echo "\"trip-planner\" entry inside your existing \"mcpServers\" object."
