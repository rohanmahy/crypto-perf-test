#!/bin/bash
# Build cpt.wasm (wasm32-wasip1, --features openssl) against the wasi-sdk-built OpenSSL 4.1.1.
# Prerequisite: build-openssl.sh. Output: tool/target/wasm32-wasi-openssl-4.1.1/wasm32-wasip1/release/cpt.wasm
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
WORK="${WORK:-/tmp/wasm32-wasi-openssl-4.1.1}"
WASI_SDK="$WORK/wasi-sdk-34.0-arm64-macos"
SYSROOT="$WASI_SDK/share/wasi-sysroot"

export CARGO_TARGET_DIR="$REPO/tool/target/wasm32-wasi-openssl-4.1.1"
# Target-specific variables so host build scripts are unaffected.
export WASM32_WASIP1_OPENSSL_DIR="$WORK/prefix"
export WASM32_WASIP1_OPENSSL_STATIC=1
export WASM32_WASIP1_OPENSSL_NO_VENDOR=1
export CC_wasm32_wasip1="$WASI_SDK/bin/clang"
export CFLAGS_wasm32_wasip1="--sysroot=$SYSROOT"
export AR_wasm32_wasip1="$WASI_SDK/bin/llvm-ar"
# libcrypto references the WASI emulation shims (signal, mman, getpid, process clocks).
# Copy only those archives into a private dir: putting wasi-sdk's whole lib dir on -L would make
# `-lc` resolve to wasi-sdk's libc instead of Rust's self-contained one (crt1 mismatch).
EMU="$WORK/emu-libs"
mkdir -p "$EMU"
cp "$SYSROOT"/lib/wasm32-wasip1/libwasi-emulated-*.a "$EMU/"
export CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="${EXTRA_RUSTFLAGS:--C target-feature=+simd128} -L native=$EMU -l static=wasi-emulated-signal -l static=wasi-emulated-mman -l static=wasi-emulated-getpid -l static=wasi-emulated-process-clocks"

cd "$REPO/tool"
cargo build --release --target wasm32-wasip1 --no-default-features --features openssl
ls -l "$CARGO_TARGET_DIR/wasm32-wasip1/release/cpt.wasm"
