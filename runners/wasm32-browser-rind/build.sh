#!/bin/bash
# Build the wasm32-browser-rind harness (phase A only; run-bench.sh never builds).
#
#   runners/wasm32-browser-rind/build.sh
#
# 1. wasm-bindgen-cli 0.2.130 (must equal the wasm-bindgen crate version) into /tmp/<combo>/wbg
# 2. cargo build --release --target wasm32-unknown-unknown (cpt lib, rind backend only;
#    getrandom's wasm_js backend is enabled by tool/Cargo.toml for wasm32-unknown-unknown).
#    RUSTFLAGS="-C target-feature=+simd128" (lead decision: all wasm combos use simd128 ON;
#    no wide-arithmetic). SIMD128=0 builds without it.
# 3. wasm-bindgen --target web -> www/pkg/
# 4. npm ci/install playwright + `npx playwright install chromium`
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
COMBO=wasm32-browser-rind
SCRATCH=/tmp/$COMBO
WBG_VERSION=0.2.130
export CARGO_TARGET_DIR="$REPO/tool/target/$COMBO"

if [ "${SIMD128:-1}" = 1 ]; then
    export RUSTFLAGS="-C target-feature=+simd128"
else
    unset RUSTFLAGS
fi

WBG="$SCRATCH/wbg/bin/wasm-bindgen"
if [ ! -x "$WBG" ] || ! "$WBG" --version | grep -q "$WBG_VERSION"; then
    CARGO_TARGET_DIR="$SCRATCH/cli-target" cargo install wasm-bindgen-cli --version "$WBG_VERSION" \
        --locked --root "$SCRATCH/wbg"
fi

rustup target add wasm32-unknown-unknown >/dev/null
(cd "$HERE" && cargo build --release --target wasm32-unknown-unknown)
rm -rf "$HERE/www/pkg"
"$WBG" --target web --no-typescript --out-dir "$HERE/www/pkg" \
    "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/cpt_browser_rind.wasm"

(cd "$HERE" && npm install --no-audit --no-fund && npx playwright install chromium)
echo "built: $HERE/www/pkg"
