#!/bin/bash
# Build OpenSSL 3.5.10 libcrypto (static) with emscripten, into $W/openssl-wasm.
set -euo pipefail
W=${W:-/tmp/wasm32-browser-openssl-3.5.10}
V=3.5.10
SHA=809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03
source "$W/emsdk/emsdk_env.sh" >/dev/null 2>&1
mkdir -p "$W/dl" "$W/src"
cd "$W/dl"
[ -f openssl-$V.tar.gz ] || curl -sSLO https://github.com/openssl/openssl/releases/download/openssl-$V/openssl-$V.tar.gz
[ -f openssl-$V.tar.gz.sha256 ] || curl -sSLO https://github.com/openssl/openssl/releases/download/openssl-$V/openssl-$V.tar.gz.sha256
got=$(shasum -a 256 openssl-$V.tar.gz | cut -d' ' -f1)
pub=$(cut -d' ' -f1 openssl-$V.tar.gz.sha256)
[ "$got" = "$SHA" ] && [ "$got" = "$pub" ] || { echo "sha256 mismatch: $got vs $SHA / $pub" >&2; exit 1; }
rm -rf "$W/src/openssl-$V"
tar -xzf openssl-$V.tar.gz -C "$W/src"
cd "$W/src/openssl-$V"
# Plain Configure (emconfigure makes OpenSSL prepend a CROSS_COMPILE prefix to emcc).
# linux-generic32: plain C, 32-bit (wasm32 is ILP32). no-asm: no platform assembly exists for wasm.
./Configure linux-generic32 \
    --prefix="$W/openssl-wasm" --libdir=lib --openssldir="$W/openssl-wasm/ssl" \
    no-asm no-threads no-shared no-dso no-sock no-tests no-docs no-apps no-afalgeng \
    no-ui-console no-secure-memory no-engine no-module \
    CC=emcc AR=emar RANLIB=emranlib -O3 -msimd128
make -j"$(sysctl -n hw.ncpu)" build_libs
make install_dev
echo "built: $(ls "$W/openssl-wasm/lib")"
