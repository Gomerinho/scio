#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
DISPLAY_NUM=$((90 + ($$ % 50)))
DISPLAY_STR=":${DISPLAY_NUM}"
TMP_HOME="$(mktemp -d)"
SHOT_PATH="${SCIO_SMOKE_SHOT:-$TMP_HOME/scio-window.png}"
XVFB_PID=""
VITE_PID=""
SCIO_PID=""

cleanup() {
  [ -n "$SCIO_PID" ] && kill "$SCIO_PID" 2>/dev/null || true
  [ -n "$VITE_PID" ] && kill "$VITE_PID" 2>/dev/null || true
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null || true
  wait "$SCIO_PID" "$VITE_PID" "$XVFB_PID" 2>/dev/null || true
  rm -rf "$TMP_HOME"
}
trap cleanup EXIT

for bin in Xvfb import identify; do
  if ! command -v "$bin" >/dev/null 2>&1; then
    echo "$bin introuvable (requis pour le smoke test GUI pixel)" >&2
    exit 1
  fi
done

cargo build -q -p scio

Xvfb "$DISPLAY_STR" -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
XVFB_PID=$!
for _ in $(seq 1 40); do
  [ -S "/tmp/.X11-unix/X${DISPLAY_NUM}" ] && break
  sleep 0.1
done
[ -S "/tmp/.X11-unix/X${DISPLAY_NUM}" ] || { echo "Xvfb non prêt sur $DISPLAY_STR" >&2; exit 1; }

pnpm dev >/dev/null 2>&1 &
VITE_PID=$!
for _ in $(seq 1 40); do
  curl -sf http://localhost:1420/ >/dev/null && break
  sleep 0.15
done
curl -sf http://localhost:1420/ >/dev/null || { echo "Vite non prêt sur :1420" >&2; exit 1; }

HOME="$TMP_HOME" \
  XDG_CONFIG_HOME="$TMP_HOME/.config" \
  XDG_DATA_HOME="$TMP_HOME/.local/share" \
  XDG_CACHE_HOME="$TMP_HOME/.cache" \
  DBUS_SESSION_BUS_ADDRESS="" \
  DISPLAY="$DISPLAY_STR" \
  GDK_BACKEND=x11 \
  WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  WEBKIT_DISABLE_COMPOSITING_MODE=1 \
  ./target/debug/scio >"$TMP_HOME/scio.stderr" 2>&1 &
SCIO_PID=$!

COLORS=0
LOG_FILE=""
for _ in $(seq 1 25); do
  if ! kill -0 "$SCIO_PID" 2>/dev/null; then
    echo "scio s'est arrêté prématurément" >&2
    cat "$TMP_HOME/scio.stderr" >&2
    exit 1
  fi
  DISPLAY="$DISPLAY_STR" import -window root "$SHOT_PATH" 2>/dev/null || true
  if [ -s "$SHOT_PATH" ]; then
    COLORS="$(identify -format '%k' "$SHOT_PATH" 2>/dev/null || echo 0)"
  fi
  LOG_FILE="$(find "$TMP_HOME/.local/share/dev.gomerinho.scio/logs" -name 'scio.*.log' 2>/dev/null | head -n 1 || true)"
  if [ "${COLORS:-0}" -ge 20 ] && [ -n "$LOG_FILE" ] && grep -q "Scio démarré" "$LOG_FILE"; then
    break
  fi
  sleep 0.35
done

if ! kill -0 "$SCIO_PID" 2>/dev/null; then
  echo "scio a crashé pendant le rendu" >&2
  cat "$TMP_HOME/scio.stderr" >&2
  exit 1
fi

if [ -z "$LOG_FILE" ] || ! grep -q "Scio démarré" "$LOG_FILE"; then
  echo "log applicatif manquant ou incomplet" >&2
  cat "$TMP_HOME/scio.stderr" >&2
  exit 1
fi

if [ "${COLORS:-0}" -lt 20 ]; then
  echo "fenêtre GTK/WebKitGTK vide ou non rendue (${COLORS} couleurs uniques)" >&2
  cat "$TMP_HOME/scio.stderr" >&2
  exit 1
fi

echo "smoke:tauri OK (couleurs: ${COLORS}, log: $(cat "$LOG_FILE"))"
