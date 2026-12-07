#!/bin/bash
# Full benchmark: OpenSSL 4.1.1 libcrypto (emscripten, no-asm) via cpt in headless Chromium (Playwright).
# Builds nothing: needs dist/cpt.{js,wasm} + dist/build-info.json (build.sh) and node_modules
# (npm ci) with Playwright's chromium already installed.
#
#   runners/wasm32-browser-openssl-4.1.1/run-bench.sh [extra cpt bench args...]
#
# Env overrides (for smoke tests): OUT (path relative to repo root or absolute, default
# results/wasm32-browser-openssl-4.1.1.jsonl), TIME_MS (500), SAMPLES (3).
# Labels: --target wasm32-browser, --runtime "chromium <ver> headless (emscripten <ver>)" (filled in
# by run.mjs from the launched browser and dist/build-info.json). Not emulated.
set -euo pipefail

COMBO=wasm32-browser-openssl-4.1.1
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${OUT:-$ROOT/results/$COMBO.jsonl}"
case "$OUT" in /*) ;; *) OUT="$ROOT/$OUT" ;; esac
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"

for f in dist/cpt.js dist/cpt.wasm dist/build-info.json node_modules/playwright/package.json; do
    [ -f "$HERE/$f" ] || { echo "missing $HERE/$f (run build.sh / npm ci)" >&2; exit 1; }
done
mkdir -p "$(dirname "$OUT")"
rm -f "$OUT"

"$ROOT/scripts/bench-lock.sh" node "$HERE/run.mjs" --show-info --out "$OUT" bench \
    --backend openssl --target wasm32-browser \
    --time-ms "$TIME_MS" --samples "$SAMPLES" "$@"

echo "wrote $OUT ($(wc -l < "$OUT" | tr -d ' ') records)" >&2
