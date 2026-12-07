# wasm32-wasi-aws-lc-rs

aws-lc-rs 1.19.0 / aws-lc-sys 0.47.0 (AWS-LC 5.12.0) built for **wasm32-wasip1** with wasi-sdk 34,
run under wasmtime. No emscripten needed; no shared-file edits.

## How it builds (`build.sh`)

aws-lc-sys 0.47 supports WASI out of the box:
- its default **cc builder** (not cmake) compiles AWS-LC; the prebuilt "universal" Rust bindings are
  used (no bindgen needed);
- AWS-LC `include/openssl/target.h` defines `OPENSSL_WASM_WASI` for `__wasi__` (no sockets, TTY,
  threads; randomness from `getentropy()`), and the builder disables CPU jitter entropy on wasm;
- no assembly on wasm (generic C implementations).

All it needs is a wasm-capable clang + WASI sysroot, given through the cc crate's per-target env:

```sh
WASI_SDK=/tmp/wasm32-wasi-aws-lc-rs/wasi-sdk-34.0-arm64-macos   # gh release download wasi-sdk-34 -R WebAssembly/wasi-sdk
CARGO_TARGET_DIR=tool/target/wasm32-wasi-aws-lc-rs \
CC_wasm32_wasip1=$WASI_SDK/bin/clang AR_wasm32_wasip1=$WASI_SDK/bin/llvm-ar \
CFLAGS_wasm32_wasip1="--sysroot=$WASI_SDK/share/wasi-sysroot -msimd128" \
RUSTFLAGS="-C target-feature=+simd128" \
  cargo build --release --target wasm32-wasip1 --no-default-features --features aws-lc-rs
```

(Apple's /usr/bin/clang cannot be used: it has no wasm32 target libc headers.) The module is copied
to `/tmp/wasm32-wasi-aws-lc-rs/cpt.wasm` (~1.4 MB).

Notes for a browser (wasm32-unknown-unknown / emscripten) attempt: aws-lc-sys's builder also has
explicit emscripten handling (`builder/cc_builder.rs`: no `-pthread` on emscripten, `_XOPEN_SOURCE`)
— not tried here because WASI worked directly.

## Verify

```sh
wasmtime run --dir vectors::/vectors /tmp/wasm32-wasi-aws-lc-rs/cpt.wasm verify --vectors /vectors --backend aws-lc-rs
```
pass 214, fail 0, skip 96 (all skips are `cpt list` N/A declarations or import-form limitations).

## Bench (`run-bench.sh`)

Runs `scripts/bench-lock.sh wasmtime run --dir results::/out cpt.wasm bench --backend aws-lc-rs
--time-ms 500 --samples 3 --warmup-ms 100 --target wasm32-wasi --runtime "wasmtime 51.0.1 (wasm32-wasip1)"
--out /out/wasm32-wasi-aws-lc-rs.jsonl`. Expected 77 records. Smoke-test overrides via env
`OUT TIME_MS SAMPLES WARMUP_MS`, extra args = filters (e.g. `--category hash`).
