#!/bin/bash
# Build cpt (aws-lc-rs backend) for wasm32-unknown-emscripten and copy it into www/.
#
#   runners/wasm32-browser-aws-lc-rs/build.sh
#
# Needs: rustup target wasm32-unknown-emscripten; emsdk (default /tmp/wasm32-browser-aws-lc-rs/emsdk,
# override with EMSDK_DIR). aws-lc-sys builds AWS-LC with emcc (its builder supports emscripten).
# The unmodified `cpt` binary (tool/src/main.rs) is linked as an emscripten program: the page calls
# Module.callMain([...argv]) in a Web Worker; vectors/ is embedded into MEMFS at /vectors.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
HERE="$ROOT/runners/wasm32-browser-aws-lc-rs"
EMSDK_DIR="${EMSDK_DIR:-/tmp/wasm32-browser-aws-lc-rs/emsdk}"
# shellcheck disable=SC1091
source "$EMSDK_DIR/emsdk_env.sh" >/dev/null 2>&1
export CARGO_TARGET_DIR="$ROOT/tool/target/wasm32-browser-aws-lc-rs"
# wasm SIMD128 on for both Rust and C (lead decision: all wasm combos use simd128); SIMD128=0 disables.
if [ "${SIMD128:-1}" = 1 ]; then
  export RUSTFLAGS="-C target-feature=+simd128"
  export CFLAGS_wasm32_unknown_emscripten="-msimd128"
else
  unset RUSTFLAGS CFLAGS_wasm32_unknown_emscripten
fi
cd "$ROOT/tool"
LINK=(
  -sINVOKE_RUN=0                       # the page calls callMain(argv) itself
  -sEXPORTED_RUNTIME_METHODS=callMain
  -sMODULARIZE=1 -sEXPORT_NAME=createCpt
  -sENVIRONMENT=web,worker,node        # node only for quick local checks
  -sALLOW_MEMORY_GROWTH=1
  -sSTACK_SIZE=8388608                 # emscripten's 64 KiB default is too small for ML-DSA etc.
  "--embed-file=$ROOT/vectors@/vectors"
)
ARGS=()
for a in "${LINK[@]}"; do ARGS+=(-C "link-arg=$a"); done
cargo rustc --release --target wasm32-unknown-emscripten --no-default-features --features aws-lc-rs \
  --bin cpt -- "${ARGS[@]}"
OUT="$CARGO_TARGET_DIR/wasm32-unknown-emscripten/release"
cp "$OUT/cpt.js" "$OUT/cpt.wasm" "$HERE/www/"
emcc --version | head -1 > "$HERE/www/emcc-version.txt"
echo "built: $HERE/www/cpt.js, cpt.wasm"
