#!/bin/bash
# Cross-compile OpenSSL 4.1.1 (libcrypto + libssl, static) to wasm32-wasip1 with wasi-sdk.
# Output: $WORK/prefix (include/, lib/libcrypto.a, lib/libssl.a). See README.md.
set -euo pipefail
WORK="${WORK:-/tmp/wasm32-wasi-openssl-4.1.1}"
OSSL_VER=4.1.1
OSSL_SHA256=cb6a1080edd2f71fd0cf785d57df479fe67998aa166151f407cb50e50db8fc62
WASI_SDK_VER=34
WASI_SDK_SHA256=9c59398106b417f8f14913380fdf0097a8cc0ff4af9eb3ce0065a859e88d49e9   # arm64-macos
WASI_SDK="$WORK/wasi-sdk-$WASI_SDK_VER.0-arm64-macos"
mkdir -p "$WORK"
cd "$WORK"

if [ ! -d "$WASI_SDK" ]; then
    curl -sSLO "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-$WASI_SDK_VER/wasi-sdk-$WASI_SDK_VER.0-arm64-macos.tar.gz"
    echo "$WASI_SDK_SHA256  wasi-sdk-$WASI_SDK_VER.0-arm64-macos.tar.gz" | shasum -a 256 -c -
    tar xzf "wasi-sdk-$WASI_SDK_VER.0-arm64-macos.tar.gz"
fi
if [ ! -f "openssl-$OSSL_VER.tar.gz" ]; then
    curl -sSLO "https://github.com/openssl/openssl/releases/download/openssl-$OSSL_VER/openssl-$OSSL_VER.tar.gz"
fi
echo "$OSSL_SHA256  openssl-$OSSL_VER.tar.gz" | shasum -a 256 -c -

rm -rf build prefix
mkdir build
tar xzf "openssl-$OSSL_VER.tar.gz" -C build --strip-components 1
cd build

SYSROOT="$WASI_SDK/share/wasi-sysroot"
export CC="$WASI_SDK/bin/clang --target=wasm32-wasip1 --sysroot=$SYSROOT"
export AR="$WASI_SDK/bin/llvm-ar"
export RANLIB="$WASI_SDK/bin/llvm-ranlib"
# WASI libc lacks signals/mmap/getpid/process clocks unless the emulation shims are requested.
WASI_DEFS="-D_WASI_EMULATED_SIGNAL -D_WASI_EMULATED_MMAN -D_WASI_EMULATED_GETPID -D_WASI_EMULATED_PROCESS_CLOCKS"

./Configure linux-generic32 \
    --prefix="$WORK/prefix" --libdir=lib \
    no-asm no-threads no-shared no-dso no-tests no-apps no-docs no-sock no-dgram no-http \
    no-afalgeng no-ui-console no-secure-memory no-async no-engine no-quic \
    -DOPENSSL_NO_SECURE_MEMORY $WASI_DEFS -O3 -msimd128

make -j"$(sysctl -n hw.ncpu)" build_libs
make install_dev
echo "OpenSSL $OSSL_VER for wasm32-wasip1 installed in $WORK/prefix"
