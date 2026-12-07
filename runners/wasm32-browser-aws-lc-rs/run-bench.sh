#!/bin/bash
# Full benchmark: library aws-lc-rs, target wasm32-browser (headless Chromium via Playwright,
# emscripten build of the unmodified cpt binary, run in a Web Worker). Not emulated.
# Builds nothing: requires www/cpt.js + www/cpt.wasm (./build.sh) and node_modules (npm install).
#
#   runners/wasm32-browser-aws-lc-rs/run-bench.sh [extra cpt bench args, e.g. --category hash]
# (use TIME_MS/SAMPLES env, not --time-ms/--samples, to change those)
#
# Env: OUT (default results/wasm32-browser-aws-lc-rs.jsonl, relative to repo root or absolute),
# TIME_MS (500), SAMPLES (3).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
HERE="$ROOT/runners/wasm32-browser-aws-lc-rs"
cd "$ROOT"

OUT="${OUT:-results/wasm32-browser-aws-lc-rs.jsonl}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"

for f in www/cpt.js www/cpt.wasm node_modules/playwright; do
    [ -e "$HERE/$f" ] || { echo "missing $HERE/$f (run build.sh / npm install first)" >&2; exit 1; }
done

case "$OUT" in /*) ;; *) OUT="$ROOT/$OUT" ;; esac
mkdir -p "$(dirname "$OUT")"
rm -f "$OUT"

# @CHROMIUM@ is replaced by the driver with the launched Chromium's version.
exec "$ROOT/scripts/bench-lock.sh" node "$HERE/driver.mjs" --out "$OUT" bench \
    --backend aws-lc-rs \
    --target wasm32-browser \
    --runtime "chromium @CHROMIUM@ headless (emscripten)" \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    "$@"
