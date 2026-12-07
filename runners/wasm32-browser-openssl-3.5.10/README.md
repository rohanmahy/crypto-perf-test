# wasm32-browser-openssl-3.5.10

OpenSSL 3.5.10 libcrypto compiled to wasm with emscripten, linked into `cpt` (feature `openssl`)
built for `wasm32-unknown-emscripten`, and run in headless Chromium via Playwright.
No shared code changes were needed: `cpt`'s normal `main()` runs unmodified (emscripten
`callMain`), the openssl backend's direct EVP FFI works as-is.

## Recipe

Everything third-party lives under `$W=/tmp/wasm32-browser-openssl-3.5.10` (override with `W=`).

```sh
# 1. emsdk (tested: emsdk 6f5f24b, "latest" = emscripten 7.0.3)
git clone --depth 1 https://github.com/emscripten-core/emsdk.git $W/emsdk
$W/emsdk/emsdk install latest && $W/emsdk/emsdk activate latest
rustup target add wasm32-unknown-emscripten

# 2. OpenSSL 3.5.10 -> $W/openssl-wasm (static libcrypto.a, headers)
./build-openssl.sh          # downloads + sha256-checks the official tarball, Configure, make

# 3. cpt -> dist/cpt.js + dist/cpt.wasm (CARGO_TARGET_DIR = tool/target/wasm32-browser-openssl-3.5.10)
./build-cpt.sh

# 4. Playwright (uses the shared ms-playwright cache; chromium-headless-shell 1255)
npm ci                      # `npx playwright install chromium` if the browser is missing
```

OpenSSL configuration (`build-openssl.sh`): plain `./Configure` with `CC=emcc AR=emar RANLIB=emranlib`
(not `emconfigure`, which makes OpenSSL's Makefile prepend a bogus CROSS_COMPILE prefix):

```
linux-generic32 no-asm no-threads no-shared no-dso no-sock no-tests no-docs no-apps no-afalgeng
no-ui-console no-secure-memory no-engine no-module -O3 -msimd128
```

`linux-generic32` = portable C, 32-bit `BN_ULONG` with `BN_LLONG` (64-bit products), which matches
wasm32's ILP32 model. No assembly exists for wasm. `-msimd128` (lead decision: wasm SIMD on for all wasm builds)
only enables LLVM auto-vectorization; OpenSSL has no hand-written wasm SIMD. Only `build_libs` + `install_dev` are run.

`cpt` RUSTFLAGS (`build-cpt.sh`): `-C target-feature=+simd128` plus link settings passed as
`-C link-arg=`:
`-sINVOKE_RUN=0 -sEXPORTED_RUNTIME_METHODS=callMain,FS -sALLOW_MEMORY_GROWTH=1 -sSTACK_SIZE=8388608
-sMODULARIZE=1 -sEXPORT_NAME=createCpt -sENVIRONMENT=web,worker,node -sEXIT_RUNTIME=1`;
build env `OPENSSL_DIR=$W/openssl-wasm OPENSSL_STATIC=1`; `cargo build --release --locked
--target wasm32-unknown-emscripten --no-default-features --features openssl`.

## Running

`run.mjs` starts a local HTTP server (127.0.0.1, random port; serves `web/`, `dist/` and the repo's
`vectors/`, with COOP/COEP headers so the page is `crossOriginIsolated` and `performance.now()` has
~5 us resolution), opens it in headless Chromium, and runs cpt in a dedicated Web Worker
(`web/worker.js`: fresh module per invocation, vectors fetched into MEMFS at `/vectors` for `verify`).
cpt stdout/stderr are streamed back to the terminal; exit code is cpt's.

```sh
node run.mjs -- verify            # --vectors /vectors is added automatically
node run.mjs -- list
node run.mjs -- info
node run.mjs --stdout-to x.jsonl -- bench --category hash --runtime @RUNTIME@
./run-bench.sh                    # full benchmark under scripts/bench-lock.sh -> results/<combo>.jsonl
OUT=/tmp/x.jsonl TIME_MS=20 SAMPLES=1 ./run-bench.sh --warmup-ms 20 --category hash   # smoke
```

`@RUNTIME@` expands to `chromium <version> headless (emscripten)`.
Clock: Rust `std::time::Instant` -> emscripten `clock_gettime` -> `performance.now()`.
