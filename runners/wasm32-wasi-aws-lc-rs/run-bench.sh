#!/bin/bash
# Full benchmark: aws-lc-rs on wasm32-wasip1 under wasmtime. Builds nothing (run build.sh first).
# Usage: run-bench.sh [extra cpt bench filter args, e.g. --category hash]
# Env overrides (smoke tests only): OUT, TIME_MS (500), SAMPLES (3), WARMUP_MS (100).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WASM=/tmp/wasm32-wasi-aws-lc-rs/cpt.wasm
OUT="${OUT:-$ROOT/results/wasm32-wasi-aws-lc-rs.jsonl}"
[ -f "$WASM" ] || { echo "missing $WASM; run build.sh first" >&2; exit 1; }
mkdir -p "$(dirname "$OUT")"
OUTDIR="$(cd "$(dirname "$OUT")" && pwd)"; OUTFILE="$(basename "$OUT")"
WT="wasmtime $(wasmtime --version | awk '{print $2}')"
exec "$ROOT/scripts/bench-lock.sh" wasmtime run --dir "$OUTDIR::/out" "$WASM" \
    bench --backend aws-lc-rs --time-ms "${TIME_MS:-500}" --samples "${SAMPLES:-3}" --warmup-ms "${WARMUP_MS:-100}" \
    --target wasm32-wasi --runtime "$WT (wasm32-wasip1)" \
    --out "/out/$OUTFILE" "$@"
