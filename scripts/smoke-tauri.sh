#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
SOCKET="scio-smoke-$$"
TMP_HOME="$(mktemp -d)"
MUTTER_PID=""
VITE_PID=""

cleanup() {
  [ -n "$VITE_PID" ] && kill "$VITE_PID" 2>/dev/null || true
  [ -n "$MUTTER_PID" ] && kill "$MUTTER_PID" 2>/dev/null || true
  wait "$VITE_PID" "$MUTTER_PID" 2>/dev/null || true
  rm -rf "$TMP_HOME" "${XDG_RUNTIME_DIR:-/tmp}/${SOCKET}" "${XDG_RUNTIME_DIR:-/tmp}/${SOCKET}.lock"
}
trap cleanup EXIT

if ! command -v mutter >/dev/null 2>&1; then
  echo "mutter introuvable (requis pour le smoke test GUI headless)" >&2
  exit 1
fi

cargo build -q -p scio

mutter --headless --no-x11 --virtual-monitor 1280x800 --wayland-display "$SOCKET" >/dev/null 2>&1 &
MUTTER_PID=$!
for _ in $(seq 1 40); do
  [ -S "${XDG_RUNTIME_DIR}/${SOCKET}" ] && break
  sleep 0.15
done
[ -S "${XDG_RUNTIME_DIR}/${SOCKET}" ] || { echo "socket Wayland non prêt" >&2; exit 1; }

pnpm dev >/dev/null 2>&1 &
VITE_PID=$!
for _ in $(seq 1 40); do
  curl -sf http://localhost:1420/ >/dev/null && break
  sleep 0.15
done
curl -sf http://localhost:1420/ >/dev/null || { echo "Vite non prêt sur :1420" >&2; exit 1; }

set +e
HOME="$TMP_HOME" \
  XDG_CONFIG_HOME="$TMP_HOME/.config" \
  XDG_DATA_HOME="$TMP_HOME/.local/share" \
  XDG_CACHE_HOME="$TMP_HOME/.cache" \
  WAYLAND_DISPLAY="$SOCKET" \
  GDK_BACKEND=wayland \
  WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  WEBKIT_DISABLE_COMPOSITING_MODE=1 \
  timeout 4s ./target/debug/scio >"$TMP_HOME/scio.stderr" 2>&1
RC=$?
set -e

if [ "$RC" -ne 124 ]; then
  echo "scio s'est arrêté prématurément (code $RC)" >&2
  cat "$TMP_HOME/scio.stderr" >&2
  exit 1
fi

LOG_FILE="$(find "$TMP_HOME/.local/share/dev.gomerinho.scio/logs" -name 'scio.*.log' | head -n 1 || true)"
if [ -z "$LOG_FILE" ] || ! grep -q "Scio démarré" "$LOG_FILE"; then
  echo "log applicatif manquant ou incomplet" >&2
  exit 1
fi

CACHE_COUNT="$(find "$TMP_HOME/.local/share/dev.gomerinho.scio/WebKitCache" -type f 2>/dev/null | wc -l)"
if [ "$CACHE_COUNT" -lt 1 ]; then
  echo "WebKitGTK n'a chargé aucun asset frontend" >&2
  exit 1
fi

echo "smoke:tauri OK (log: $(cat "$LOG_FILE"), cache WebKit: ${CACHE_COUNT} fichiers)"
