#!/bin/bash
# Full benchmark for combo wasm32-browser-rustcrypto (SPEC defaults: --time-ms 500 --samples 3).
# Loads the prebuilt wasm-bindgen package (web/pkg, from build.sh) into headless Chromium via
# Playwright (run.mjs) and runs `bench --backend rustcrypto` in a dedicated Web Worker.
# Builds nothing. The Playwright run is wrapped in scripts/bench-lock.sh on the host.
#
#   runners/wasm32-browser-rustcrypto/run-bench.sh [extra bench args, e.g. --category hash]
#
# Env overrides (for smoke tests): OUT (default results/wasm32-browser-rustcrypto.jsonl, relative
# to repo root), TIME_MS (500), SAMPLES (3). Runtime label: "chromium <version> headless".
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${OUT:-results/wasm32-browser-rustcrypto.jsonl}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"
export PLAYWRIGHT_BROWSERS_PATH="${PLAYWRIGHT_BROWSERS_PATH:-/tmp/wasm32-browser-rustcrypto/ms-playwright}"

[ -f "$HERE/web/pkg/cpt_browser_rustcrypto_bg.wasm" ] || { echo "missing web/pkg (run build.sh)" >&2; exit 1; }
[ -d "$HERE/node_modules/playwright" ] || { echo "missing node_modules (npm ci in $HERE)" >&2; exit 1; }
ls -d "$PLAYWRIGHT_BROWSERS_PATH"/chromium_headless_shell-* >/dev/null 2>&1 || {
    echo "missing Chromium in $PLAYWRIGHT_BROWSERS_PATH (npx playwright install chromium)" >&2; exit 1; }

case "$OUT" in
    /*) ;;
    *)  OUT="$ROOT/$OUT" ;;
esac
mkdir -p "$(dirname "$OUT")"

cd "$HERE"
exec "$ROOT/scripts/bench-lock.sh" node "$HERE/run.mjs" bench --backend rustcrypto \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --target wasm32-browser \
    --out "$OUT" "$@"
