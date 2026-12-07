#!/bin/bash
# Full benchmark: OpenSSL 4.1.1 (wasi-sdk build) via cpt --features openssl, wasm32-wasip1, wasmtime.
# Builds nothing; needs build-openssl.sh + build-cpt.sh to have been run.
#   runners/wasm32-wasi-openssl-4.1.1/run-bench.sh [extra cpt bench args]
# Env: OUT (default results/wasm32-wasi-openssl-4.1.1.jsonl), TIME_MS (500), SAMPLES (3), WARMUP_MS (100).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WASM="${WASM:-$ROOT/tool/target/wasm32-wasi-openssl-4.1.1/wasm32-wasip1/release/cpt.wasm}"
OUT="${OUT:-$ROOT/results/wasm32-wasi-openssl-4.1.1.jsonl}"
[ -f "$WASM" ] || { echo "missing $WASM; run build-openssl.sh and build-cpt.sh first" >&2; exit 1; }
command -v wasmtime >/dev/null || { echo "wasmtime not found" >&2; exit 1; }
mkdir -p "$(dirname "$OUT")"
OUTDIR="$(cd "$(dirname "$OUT")" && pwd)"; OUTFILE="$(basename "$OUT")"
WT="wasmtime $(wasmtime --version | awk '{print $2}')"
exec "$ROOT/scripts/bench-lock.sh" wasmtime run --dir "$OUTDIR::/out" "$WASM" \
    bench --backend openssl --time-ms "${TIME_MS:-500}" --samples "${SAMPLES:-3}" --warmup-ms "${WARMUP_MS:-100}" \
    --target wasm32-wasi --runtime "$WT (wasm32-wasip1)" \
    --out "/out/$OUTFILE" "$@"
