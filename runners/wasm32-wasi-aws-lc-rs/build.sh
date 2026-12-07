#!/bin/bash
# Build cpt (aws-lc-rs backend only) for wasm32-wasip1 with wasi-sdk. Phase A only.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WORK=/tmp/wasm32-wasi-aws-lc-rs
WASI_SDK_VER=34
WASI_SDK="${WASI_SDK:-$WORK/wasi-sdk-$WASI_SDK_VER.0-arm64-macos}"
if [ ! -x "$WASI_SDK/bin/clang" ]; then
    mkdir -p "$WORK/dl"
    gh release download "wasi-sdk-$WASI_SDK_VER" -R WebAssembly/wasi-sdk \
        -p "wasi-sdk-$WASI_SDK_VER.0-arm64-macos.tar.gz" -D "$WORK/dl" --clobber
    tar xzf "$WORK/dl/wasi-sdk-$WASI_SDK_VER.0-arm64-macos.tar.gz" -C "$WORK"
    xattr -dr com.apple.quarantine "$WASI_SDK" 2>/dev/null || true
fi
cd "$ROOT/tool"
# aws-lc-sys 0.47 builds AWS-LC with its cc builder (no cmake) and the prebuilt "universal"
# bindings; AWS-LC's target.h has OPENSSL_WASM_WASI support (no asm, no threads, getentropy()).
# wasm SIMD128 on for both Rust and C (same as the other wasm32-wasi combos).
CARGO_TARGET_DIR="$ROOT/tool/target/wasm32-wasi-aws-lc-rs" \
CC_wasm32_wasip1="$WASI_SDK/bin/clang" \
AR_wasm32_wasip1="$WASI_SDK/bin/llvm-ar" \
CFLAGS_wasm32_wasip1="--sysroot=$WASI_SDK/share/wasi-sysroot -msimd128" \
RUSTFLAGS="-C target-feature=+simd128" \
    cargo build --release --target wasm32-wasip1 --no-default-features --features aws-lc-rs
mkdir -p "$WORK"
cp "$ROOT/tool/target/wasm32-wasi-aws-lc-rs/wasm32-wasip1/release/cpt.wasm" "$WORK/cpt.wasm"
echo "built $WORK/cpt.wasm"
