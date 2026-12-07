#!/bin/bash
# Full benchmark: OpenSSL 3.5.10 (libcrypto cross-compiled to wasm32-wasip1 with wasi-sdk, statically
# linked into cpt.wasm) under wasmtime on the host. Not emulated (wasm JIT-compiled by Cranelift).
# Requires tool/target/wasm32-wasi-openssl-3.5.10/wasm32-wasip1/release/cpt.wasm (build.sh). Builds nothing.
#
#   runners/wasm32-wasi-openssl-3.5.10/run-bench.sh      # full run -> results/wasm32-wasi-openssl-3.5.10.jsonl
#   OUT=/tmp/x.jsonl TIME_MS=20 SAMPLES=1 runners/wasm32-wasi-openssl-3.5.10/run-bench.sh --category hash
#
# Extra args (filters such as --category/--alg/--op) are appended to `cpt bench`; override
# --time-ms/--samples via TIME_MS/SAMPLES (SPEC defaults 500/3).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WASM="${WASM:-$ROOT/tool/target/wasm32-wasi-openssl-3.5.10/wasm32-wasip1/release/cpt.wasm}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"
OUT="${OUT:-$ROOT/results/wasm32-wasi-openssl-3.5.10.jsonl}"
mkdir -p "$(dirname "$OUT")"
OUTDIR="$(cd "$(dirname "$OUT")" && pwd)"
OUTFILE="$(basename "$OUT")"

[ -f "$WASM" ] || { echo "missing $WASM (run runners/wasm32-wasi-openssl-3.5.10/build.sh)" >&2; exit 1; }
command -v wasmtime >/dev/null || { echo "wasmtime not found" >&2; exit 1; }
WT_VER="$(wasmtime --version | awk '{print $2}')"

exec "$ROOT/scripts/bench-lock.sh" wasmtime run --dir "$OUTDIR::/out" "$WASM" \
    bench --backend openssl --target wasm32-wasi \
    --runtime "wasmtime $WT_VER (wasm32-wasip1)" \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --out "/out/$OUTFILE" "$@"
