#!/bin/bash
# Full benchmark of OpenSSL 3.5.10 (emscripten build of cpt) in headless Chromium via Playwright.
# Builds nothing: needs dist/cpt.{js,wasm} (build-cpt.sh) and node_modules (npm ci) to exist.
#
#   runners/wasm32-browser-openssl-3.5.10/run-bench.sh [extra cpt bench args...]
#
# Env: OUT (default results/wasm32-browser-openssl-3.5.10.jsonl, overwritten), TIME_MS (500),
# SAMPLES (3) -- SPEC defaults; extra args are filters/options other than these (e.g. --category hash).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
OUT="${OUT:-$REPO/results/wasm32-browser-openssl-3.5.10.jsonl}"
for f in "$HERE/dist/cpt.js" "$HERE/dist/cpt.wasm" "$HERE/node_modules/playwright/package.json"; do
    [ -e "$f" ] || { echo "missing $f (run build-cpt.sh / npm ci first)" >&2; exit 2; }
done
mkdir -p "$(dirname "$OUT")"
# The JSONL is streamed from cpt's stdout in the page into $OUT (truncated at start).
# @RUNTIME@ is replaced by run.mjs with "chromium <version> headless (emscripten)".
"$REPO/scripts/bench-lock.sh" node "$HERE/run.mjs" --stdout-to "$OUT" -- \
    bench --backend openssl --time-ms "${TIME_MS:-500}" --samples "${SAMPLES:-3}" \
    --target wasm32-browser --runtime @RUNTIME@ "$@"
echo "records: $(grep -c . "$OUT") in $OUT" >&2
