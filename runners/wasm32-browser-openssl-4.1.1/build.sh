#!/bin/bash
# Build OpenSSL 4.1.1 libcrypto with emscripten and `cpt --features openssl` for
# wasm32-unknown-emscripten against it; copy cpt.js/cpt.wasm into dist/.
# (Phase A only; run-bench.sh builds nothing.)
#
#   runners/wasm32-browser-openssl-4.1.1/build.sh
#
# Scratch / third-party: $WORK (default /tmp/wasm32-browser-openssl-4.1.1): emsdk/, src/, build/,
# openssl-simd128/ (install prefix; openssl/ with SIMD128=0).
# Cargo: tool/target/wasm32-browser-openssl-4.1.1-simd128 (or without the suffix with SIMD128=0).
set -euo pipefail

COMBO=wasm32-browser-openssl-4.1.1
V=4.1.1
SHA256=cb6a1080edd2f71fd0cf785d57df479fe67998aa166151f407cb50e50db8fc62
EMSDK_VERSION="${EMSDK_VERSION:-latest}"
# wasm SIMD128 for both C and Rust (lead decision: all wasm combos use simd128). SIMD128=0 disables.
SIMD128="${SIMD128:-1}"
if [ "$SIMD128" = 1 ]; then CSIMD=-msimd128; RSIMD="-C target-feature=+simd128"; SUF=-simd128; else CSIMD=; RSIMD=; SUF=; fi
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WORK="${WORK:-/tmp/$COMBO}"
PREFIX="$WORK/openssl$SUF"
mkdir -p "$WORK/src" "$WORK/build"

# 1. emsdk
if [ ! -d "$WORK/emsdk" ]; then
    git clone --depth 1 https://github.com/emscripten-core/emsdk.git "$WORK/emsdk"
fi
if ! [ -x "$WORK/emsdk/upstream/emscripten/emcc" ]; then
    "$WORK/emsdk/emsdk" install "$EMSDK_VERSION"
    "$WORK/emsdk/emsdk" activate "$EMSDK_VERSION"
fi
# shellcheck disable=SC1091
source "$WORK/emsdk/emsdk_env.sh" >/dev/null 2>&1
emcc --version | head -1

# 2. OpenSSL tarball (official GitHub release), sha256 checked against the pin and the .sha256 file
cd "$WORK/src"
base="https://github.com/openssl/openssl/releases/download/openssl-$V"
[ -f "openssl-$V.tar.gz" ] || curl -fsSLO "$base/openssl-$V.tar.gz"
[ -f "openssl-$V.tar.gz.sha256" ] || curl -fsSLO "$base/openssl-$V.tar.gz.sha256"
got="$(shasum -a 256 "openssl-$V.tar.gz" | cut -d' ' -f1)"
pub="$(cut -d' ' -f1 "openssl-$V.tar.gz.sha256")"
[ "$got" = "$SHA256" ] && [ "$got" = "$pub" ] || { echo "sha256 mismatch: $got / $pub / $SHA256" >&2; exit 1; }

# 3. OpenSSL with emscripten: portable C only (no-asm), single-threaded, static libcrypto
if [ ! -f "$PREFIX/lib/libcrypto.a" ]; then
    rm -rf "$WORK/build/openssl$SUF"; mkdir -p "$WORK/build/openssl$SUF"
    tar xzf "$WORK/src/openssl-$V.tar.gz" -C "$WORK/build/openssl$SUF"
    cd "$WORK/build/openssl$SUF/openssl-$V"
    emconfigure ./Configure linux-generic32 no-asm no-threads no-shared no-dso no-sock no-tests \
        no-docs no-apps no-afalgeng no-ui-console no-engine -O3 $CSIMD \
        --prefix="$PREFIX" --libdir=lib CC=emcc AR=emar RANLIB=emranlib
    # emconfigure + CC=emcc makes Configure derive CROSS_COMPILE=<emscripten dir>/em, which then
    # prefixes CC again ("ememcc"); clear it.
    sed -i.bak 's|^CROSS_COMPILE=.*|CROSS_COMPILE=|' Makefile
    emmake make -j"$(sysctl -n hw.ncpu 2>/dev/null || nproc)" build_libs
    make install_dev
fi

# 4. cpt for wasm32-unknown-emscripten (std main(); driven from a Web Worker via callMain)
rustup target add wasm32-unknown-emscripten >/dev/null
cd "$ROOT/tool"
export CARGO_TARGET_DIR="$ROOT/tool/target/$COMBO$SUF"
export OPENSSL_DIR="$PREFIX" OPENSSL_STATIC=1
LINK="-sALLOW_MEMORY_GROWTH=1 -sSTACK_SIZE=8388608 -sMODULARIZE=1 -sEXPORT_NAME=createCpt \
-sINVOKE_RUN=0 -sEXIT_RUNTIME=1 -sEXPORTED_RUNTIME_METHODS=callMain,FS -sENVIRONMENT=web,worker,node"
RUSTFLAGS="$RSIMD"
for a in $LINK; do RUSTFLAGS="$RUSTFLAGS -C link-arg=$a"; done
export RUSTFLAGS="${RUSTFLAGS# }"
cargo build --release --locked --target wasm32-unknown-emscripten --no-default-features --features openssl

# 5. dist/
OUTDIR="$CARGO_TARGET_DIR/wasm32-unknown-emscripten/release"
mkdir -p "$HERE/dist"
cp "$OUTDIR/cpt.js" "$OUTDIR/cpt.wasm" "$HERE/dist/"
{
    echo "{"
    echo "  \"emscripten\": \"$(emcc --version | head -1 | sed -E 's/.* ([0-9]+\.[0-9]+\.[0-9]+).*/\1/')\","
    echo "  \"rustc\": \"$(rustc --version)\","
    echo "  \"openssl\": \"$V\","
    echo "  \"openssl_sha256\": \"$SHA256\","
    echo "  \"openssl_cflags\": \"-O3 $CSIMD\","
    echo "  \"rustflags\": \"$RUSTFLAGS\""
    echo "}"
} > "$HERE/dist/build-info.json"
ls -la "$HERE/dist"
