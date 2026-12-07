#!/bin/bash
# Full benchmark for combo wasm32-browser-rind (SPEC defaults: --time-ms 500 --samples 3).
# wasm32-unknown-unknown (wasm-bindgen, simd128 ON) running in a module Web Worker in
# Playwright's headless Chromium (chromium-headless-shell), page served from a local static
# server with COOP/COEP (crossOriginIsolated). Not emulated.
# Builds nothing: needs www/pkg (build.sh) and node_modules + Playwright's Chromium.
# The Playwright run is wrapped in scripts/bench-lock.sh on the host.
#
#   runners/wasm32-browser-rind/run-bench.sh [extra driver bench args, e.g. --category hash]
#
# Env overrides (for smoke tests): OUT (path relative to repo root or absolute, default
# results/wasm32-browser-rind.jsonl), TIME_MS (500), SAMPLES (3).
# Labels: --target wasm32-browser, --runtime "chromium <version> headless" (version detected
# from the launched browser by driver.mjs).
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${OUT:-results/wasm32-browser-rind.jsonl}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"

[ -f "$HERE/www/pkg/cpt_browser_rind_bg.wasm" ] || { echo "missing www/pkg (run build.sh)" >&2; exit 1; }
[ -d "$HERE/node_modules/playwright" ] || { echo "missing node_modules (run build.sh)" >&2; exit 1; }

case "$OUT" in
    /*) ;;
    *)  OUT="$ROOT/$OUT" ;;
esac
mkdir -p "$(dirname "$OUT")"

cd "$HERE"
exec "$ROOT/scripts/bench-lock.sh" node "$HERE/driver.mjs" bench --backend rind \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --target wasm32-browser \
    --out "$OUT" "$@"
