#!/bin/bash
# Build the wasm-bindgen wrapper (RustCrypto backend) for wasm32-unknown-unknown and generate
# the JS glue into web/pkg/. Not used by run-bench.sh (which builds nothing).
#
# Needs: rustup target wasm32-unknown-unknown; wasm-bindgen-cli 0.2.130 (must equal the
# wasm-bindgen crate version) at $WASM_BINDGEN, default /tmp/wasm32-browser-rustcrypto/wbg/bin/wasm-bindgen
#   (cargo install wasm-bindgen-cli --version =0.2.130 --locked --root /tmp/wasm32-browser-rustcrypto/wbg)
# SIMD=1 (default) builds with -C target-feature=+simd128, matching wasm32-wasi-rustcrypto; SIMD=0 disables.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WASM_BINDGEN="${WASM_BINDGEN:-/tmp/wasm32-browser-rustcrypto/wbg/bin/wasm-bindgen}"
export CARGO_TARGET_DIR="$ROOT/tool/target/wasm32-browser-rustcrypto"
if [ "${SIMD:-1}" = 1 ]; then
    export RUSTFLAGS="-C target-feature=+simd128"
else
    export RUSTFLAGS=""
fi
cd "$HERE/wasm"
cargo build --release --locked --target wasm32-unknown-unknown
rm -rf "$HERE/web/pkg"
"$WASM_BINDGEN" --target web --out-dir "$HERE/web/pkg" \
    "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/cpt_browser_rustcrypto.wasm"
cat > "$HERE/web/pkg/build-info.json" <<JSON
{"rustc": "$(rustc --version)", "wasm_bindgen_cli": "$("$WASM_BINDGEN" --version)",
 "target": "wasm32-unknown-unknown", "profile": "release (opt-level=3, lto=thin, codegen-units=1)",
 "rustflags": "$RUSTFLAGS", "built": "$(date -u +%Y-%m-%dT%H:%M:%SZ)"}
JSON
ls -l "$HERE/web/pkg"
