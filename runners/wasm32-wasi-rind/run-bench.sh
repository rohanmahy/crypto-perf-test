#!/bin/bash
# Full benchmark for combo wasm32-wasi-rind (SPEC defaults: --time-ms 500 --samples 3).
# Runs the prebuilt wasm32-wasip1 module under wasmtime on the macOS host (Apple M4 Pro, not
# emulated), --backend rind. Builds nothing; the wasmtime invocation is wrapped in
# scripts/bench-lock.sh. rind uses its portable (pure Rust, no asm) backend on wasm32, with
# 32-bit limbs (no wide-arithmetic; see results/wasm32-wasi-rind.md for why).
#
# Prebuilt module (build once, from tool/; same flags as the other wasm32-wasi combos):
#   RUSTFLAGS="-C target-feature=+simd128" CARGO_TARGET_DIR=target/wasm32-wasi-rind \
#     cargo build --release --target wasm32-wasip1 --no-default-features --features rind
#
#   runners/wasm32-wasi-rind/run-bench.sh [extra cpt bench args...]
#
# Env overrides (for smoke tests): OUT (default results/wasm32-wasi-rind.jsonl, relative to repo
# root or absolute), TIME_MS (500), SAMPLES (3), WASM (module path).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WASM="${WASM:-$ROOT/tool/target/wasm32-wasi-rind/wasm32-wasip1/release/cpt.wasm}"
OUT="${OUT:-results/wasm32-wasi-rind.jsonl}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"

[ -f "$WASM" ] || { echo "missing $WASM (build it, see header)" >&2; exit 1; }
command -v wasmtime >/dev/null || { echo "wasmtime not found" >&2; exit 1; }
WT_VER="$(wasmtime --version | awk '{print $2}')"

case "$OUT" in
    /*) OUT_DIR="$(dirname "$OUT")" ;;
    *)  OUT_DIR="$ROOT/$(dirname "$OUT")" ;;
esac
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT_FILE="$(basename "$OUT")"

# wasmtime defaults: Cranelift, opt-level=2 (speed), wasm SIMD enabled, no fuel/epoch limits.
exec "$ROOT/scripts/bench-lock.sh" wasmtime run --dir "$OUT_DIR::/out" "$WASM" \
    bench --backend rind \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --target wasm32-wasi --runtime "wasmtime $WT_VER (wasm32-wasip1)" \
    --out "/out/$OUT_FILE" "$@"
