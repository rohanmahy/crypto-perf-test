#!/bin/bash
# Build cpt (feature openssl) for wasm32-unknown-emscripten against the emscripten OpenSSL from
# build-openssl.sh, and copy cpt.js/cpt.wasm into dist/.
set -euo pipefail
W=${W:-/tmp/wasm32-browser-openssl-3.5.10}
HERE="$(cd "$(dirname "$0")" && pwd)"
TOOL="$HERE/../../tool"
source "$W/emsdk/emsdk_env.sh" >/dev/null 2>&1
export CARGO_TARGET_DIR="$TOOL/target/wasm32-browser-openssl-3.5.10"
export OPENSSL_DIR="$W/openssl-wasm" OPENSSL_STATIC=1 OPENSSL_NO_VENDOR=1
# Emscripten link settings: no auto-run (JS calls callMain), FS exported to load vectors into MEMFS,
# growable heap, 8 MiB stack (emscripten default is 64 KiB), factory function createCpt().
L=""
for a in -sINVOKE_RUN=0 -sEXPORTED_RUNTIME_METHODS=callMain,FS -sALLOW_MEMORY_GROWTH=1 \
         -sSTACK_SIZE=8388608 -sMODULARIZE=1 -sEXPORT_NAME=createCpt -sENVIRONMENT=web,worker,node \
         -sEXIT_RUNTIME=1; do
    L="$L -C link-arg=$a"
done
export RUSTFLAGS="-C target-feature=+simd128 ${EXTRA_RUSTFLAGS:-}$L"
cd "$TOOL"
cargo build --release --locked --target wasm32-unknown-emscripten --no-default-features --features openssl
mkdir -p "$HERE/dist"
cp "$CARGO_TARGET_DIR/wasm32-unknown-emscripten/release/cpt.js" "$CARGO_TARGET_DIR/wasm32-unknown-emscripten/release/cpt.wasm" "$HERE/dist/"
emcc --version | head -1 | sed 's/.*) \([0-9.]*\) .*/\1/' > "$HERE/dist/emscripten-version.txt"
{ rustc --version; cargo --version; emcc --version | head -1; } > "$HERE/dist/toolchain.txt"
cat "$HERE/dist/toolchain.txt"
