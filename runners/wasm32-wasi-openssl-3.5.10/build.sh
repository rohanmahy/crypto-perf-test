#!/usr/bin/env bash
# Build OpenSSL 3.5.10 libcrypto for wasm32-wasip1 with wasi-sdk, then `cpt --features openssl`
# for wasm32-wasip1 linked statically against it. Everything third-party lives under $WORK.
# Usage: runners/wasm32-wasi-openssl-3.5.10/build.sh   (idempotent; re-extracts OpenSSL each run)
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
WORK=/tmp/wasm32-wasi-openssl-3.5.10

OPENSSL_VERSION=3.5.10
OPENSSL_SHA256=809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03
WASI_SDK_VERSION=34.0
WASI_SDK_TAG=wasi-sdk-34
WASI_SDK_SHA256=9c59398106b417f8f14913380fdf0097a8cc0ff4af9eb3ce0065a859e88d49e9  # arm64-macos

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) SDK_PLAT=arm64-macos ;;
  Darwin-x86_64) SDK_PLAT=x86_64-macos; WASI_SDK_SHA256= ;;
  Linux-x86_64) SDK_PLAT=x86_64-linux; WASI_SDK_SHA256= ;;
  Linux-aarch64) SDK_PLAT=arm64-linux; WASI_SDK_SHA256= ;;
  *) echo "unsupported host" >&2; exit 1 ;;
esac

mkdir -p "$WORK/dl" "$WORK/src" "$WORK/extralib"
cd "$WORK/dl"
SDK_TGZ=wasi-sdk-$WASI_SDK_VERSION-$SDK_PLAT.tar.gz
[ -f "$SDK_TGZ" ] || curl -fsSLO "https://github.com/WebAssembly/wasi-sdk/releases/download/$WASI_SDK_TAG/$SDK_TGZ"
OSSL_TGZ=openssl-$OPENSSL_VERSION.tar.gz
OSSL_URL=https://github.com/openssl/openssl/releases/download/openssl-$OPENSSL_VERSION
[ -f "$OSSL_TGZ" ] || curl -fsSLO "$OSSL_URL/$OSSL_TGZ"
[ -f "$OSSL_TGZ.sha256" ] || curl -fsSLO "$OSSL_URL/$OSSL_TGZ.sha256"

sha() { shasum -a 256 "$1" | awk '{print $1}'; }
[ "$(sha "$OSSL_TGZ")" = "$OPENSSL_SHA256" ] || { echo "openssl sha256 mismatch (pin)" >&2; exit 1; }
[ "$(sha "$OSSL_TGZ")" = "$(awk '{print $1}' "$OSSL_TGZ.sha256")" ] || { echo "openssl sha256 mismatch (published)" >&2; exit 1; }
if [ -n "$WASI_SDK_SHA256" ]; then
  [ "$(sha "$SDK_TGZ")" = "$WASI_SDK_SHA256" ] || { echo "wasi-sdk sha256 mismatch" >&2; exit 1; }
fi

SDK=$WORK/wasi-sdk-$WASI_SDK_VERSION-$SDK_PLAT
[ -x "$SDK/bin/clang" ] || tar xzf "$WORK/dl/$SDK_TGZ" -C "$WORK"
SYSROOT=$SDK/share/wasi-sysroot

# --- OpenSSL -----------------------------------------------------------------------------------
rm -rf "$WORK/src/openssl-$OPENSSL_VERSION" "$WORK/prefix"
tar xzf "$WORK/dl/$OSSL_TGZ" -C "$WORK/src"
cd "$WORK/src/openssl-$OPENSSL_VERSION"
patch -p1 < "$HERE/wasi-getentropy.patch"

# linux-generic32: plain-C ILP32 Unix target (wasm32 is ILP32). no-asm: no wasm asm exists.
# no-pic: avoid -fPIC (GOT indirection on wasm) since we only link statically.
# -D_WASI_EMULATED_GETPID: getpid() comes from wasi-sdk's libwasi-emulated-getpid.a.
# -msimd128: wasm SIMD128 on (autovectorisation only), same as the other wasm32-wasi combos.
# OPENSSL_NO_SECURE_MEMORY: no mmap/mlock in WASI. (bss_log.c already defines NO_SYSLOG for WASI.)
CC="$SDK/bin/clang" AR="$SDK/bin/llvm-ar" RANLIB="$SDK/bin/llvm-ranlib" \
CFLAGS="--target=wasm32-wasip1 --sysroot=$SYSROOT -O3 -msimd128 -D_WASI_EMULATED_GETPID -DOPENSSL_NO_SECURE_MEMORY" \
./Configure linux-generic32 --prefix="$WORK/prefix" --libdir=lib \
  no-asm no-pic no-threads no-sock no-afalgeng no-ui-console no-shared no-dso no-module \
  no-tests no-docs no-apps
make -j"$(sysctl -n hw.ncpu 2>/dev/null || nproc)" build_libs > "$WORK/make.log" 2>&1 || { tail -50 "$WORK/make.log"; exit 1; }
make install_dev > "$WORK/install.log" 2>&1

# Only the getpid emulation lib is needed. Copy it alone into a private dir: putting the whole
# wasi-sdk sysroot on -L would make rust-lld pick wasi-sdk's libc.a over Rust's self-contained one
# (mismatched crt1 -> "undefined symbol: __wasi_init_tp").
cp "$SYSROOT/lib/wasm32-wasip1/libwasi-emulated-getpid.a" "$WORK/extralib/"

# --- cpt ---------------------------------------------------------------------------------------
cd "$REPO/tool"
export CARGO_TARGET_DIR="$REPO/tool/target/wasm32-wasi-openssl-3.5.10"
export OPENSSL_DIR="$WORK/prefix" OPENSSL_STATIC=1 OPENSSL_NO_VENDOR=1
export CC_wasm32_wasip1="$SDK/bin/clang" AR_wasm32_wasip1="$SDK/bin/llvm-ar"
export CFLAGS_wasm32_wasip1="--target=wasm32-wasip1 --sysroot=$SYSROOT -msimd128"
export CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="-C target-feature=+simd128 -L $WORK/extralib -l static=wasi-emulated-getpid"
cargo build --release --target wasm32-wasip1 --no-default-features --features openssl
ls -la "$CARGO_TARGET_DIR/wasm32-wasip1/release/cpt.wasm"
