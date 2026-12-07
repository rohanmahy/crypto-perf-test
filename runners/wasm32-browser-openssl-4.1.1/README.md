# wasm32-browser-openssl-4.1.1

`cpt --features openssl` linked against OpenSSL 4.1.1 libcrypto, both compiled with emscripten for
`wasm32-unknown-emscripten`, run in headless Chromium (Playwright) inside a Web Worker.

## Files
| file | purpose |
|---|---|
| `build.sh` | full recipe: emsdk, OpenSSL tarball (sha256-pinned), OpenSSL build, cpt build, copy to `dist/` |
| `dist/` | build output: `cpt.js` (emscripten MODULARIZE glue, `createCpt`), `cpt.wasm`, `build-info.json` |
| `www/index.html` | page; `window.runCpt(args)` spawns a worker per invocation and resolves to the exit code |
| `www/worker.js` | fetches `vectors/*.json` into MEMFS `/vectors`, instantiates a fresh module, `callMain(args)`; stdout/stderr lines are posted back |
| `run.mjs` | Playwright driver: static server (www/, dist/, repo vectors/) with COOP/COEP => `crossOriginIsolated` (5 us `performance.now()`), launches chromium headless, streams cpt stdout to `--out` / stdout, stderr to stderr; exit code = cpt's |
| `run-bench.sh` | full benchmark (builds nothing), wrapped in `scripts/bench-lock.sh` |

## Recipe (what build.sh does)
1. emsdk `latest` (= emscripten 7.0.3) cloned/installed under `/tmp/wasm32-browser-openssl-4.1.1/emsdk`.
2. `openssl-4.1.1.tar.gz` from the official GitHub release; sha256 must equal both the published
   `.sha256` and the pin `cb6a1080...fc62`.
3. `emconfigure ./Configure linux-generic32 no-asm no-threads no-shared no-dso no-sock no-tests no-docs
   no-apps no-afalgeng no-ui-console no-engine -O3 -msimd128 --prefix=... CC=emcc AR=emar RANLIB=emranlib`,
   then **clear `CROSS_COMPILE=` in the Makefile** (Configure derives `<emscripten dir>/em` from
   `CC=emcc` under emconfigure and the build would invoke `ememcc`), `emmake make build_libs`,
   `make install_dev`. No source patches. Seeding: OpenSSL 4.1.1's `getentropy()` path for
   `__EMSCRIPTEN__` (-> `crypto.getRandomValues`).
4. `OPENSSL_DIR=<prefix> OPENSSL_STATIC=1 cargo build --release --locked --target wasm32-unknown-emscripten
   --no-default-features --features openssl` with
   `RUSTFLAGS="-C target-feature=+simd128 -C link-arg=-sALLOW_MEMORY_GROWTH=1 -C link-arg=-sSTACK_SIZE=8388608
   -C link-arg=-sMODULARIZE=1 -C link-arg=-sEXPORT_NAME=createCpt -C link-arg=-sINVOKE_RUN=0
   -C link-arg=-sEXIT_RUNTIME=1 -C link-arg=-sEXPORTED_RUNTIME_METHODS=callMain,FS
   -C link-arg=-sENVIRONMENT=web,worker,node"`. No changes to shared code were needed: `cpt` is the
   unmodified `main()`; std's clock on emscripten is `clock_gettime` -> `performance.now()`,
   getrandom uses `getentropy`.
5. `SIMD128=0 ./build.sh` builds a non-SIMD variant (separate prefix / CARGO_TARGET_DIR).

The same `dist/cpt.js` also runs under node (`ENVIRONMENT` includes node), handy for debugging.

## Usage
```sh
npm ci                                   # playwright 1.65.2; chromium from ~/Library/Caches/ms-playwright
./build.sh
node run.mjs --show-info info
node run.mjs verify --vectors /vectors --backend openssl
OUT=/tmp/x.jsonl TIME_MS=20 SAMPLES=1 ./run-bench.sh --category hash    # smoke
./run-bench.sh                                                          # full -> results/wasm32-browser-openssl-4.1.1.jsonl
```
