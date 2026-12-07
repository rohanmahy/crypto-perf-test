# wasm32-browser-aws-lc-rs

Status: complete. Full benchmark run 2026-12-07 18:57:14Z - 18:59:21Z (UTC), exit 0, 77 records in
`results/wasm32-browser-aws-lc-rs.jsonl` (`--time-ms 500 --samples 3`, through bench-lock).

## Build
- Target: `wasm32-unknown-emscripten` (not wasm-bindgen / wasm32-unknown-unknown: aws-lc-sys needs a
  C toolchain + libc, which emscripten provides). Run in headless Chromium via Playwright. Not emulated.
- Method: `runners/wasm32-browser-aws-lc-rs/build.sh`. The **unmodified** `cpt` binary
  (`tool/src/main.rs`) is linked as an emscripten program with `-sINVOKE_RUN=0 -sMODULARIZE=1
  -sEXPORT_NAME=createCpt -sEXPORTED_RUNTIME_METHODS=callMain -sALLOW_MEMORY_GROWTH=1
  -sSTACK_SIZE=8MiB -sENVIRONMENT=web,worker,node --embed-file vectors@/vectors` (link args passed only
  to the final crate via `cargo rustc -- -C link-arg=...`). The page (`www/index.html`) starts a
  Web Worker (`www/worker.js`) per invocation, which instantiates the module and calls
  `Module.callMain(argv)`; stdout/stderr lines are posted back to the page and forwarded to Node by
  the Playwright driver (`driver.mjs`). stdout of `cpt bench` (JSONL records) goes to the `--out` file.
- aws-lc-sys 0.47 supports emscripten out of the box: default cc builder (not cmake) with emcc as the
  C compiler (cc crate default for this target), prebuilt "universal" bindings, symbol prefix
  `aws_lc_0_47_0`, no `-pthread` on emscripten, no CPU jitter entropy on wasm, generic C (no assembly).
- Toolchain: rustc 1.98.1, release profile (opt-level 3, thin LTO, codegen-units 1); emsdk "latest" =
  emcc 7.0.3 (6503d1c639b451875dddf2391902505bc7a1f3ce), installed in /tmp/wasm32-browser-aws-lc-rs/emsdk.
- Crates: aws-lc-rs 1.19.0, aws-lc-sys 0.47.0; library AWS-LC 5.12.0.
- RUSTFLAGS: `-C target-feature=+simd128`; `CFLAGS_wasm32_unknown_emscripten=-msimd128`, C at -O3 (cc crate follows cargo opt-level 3); emcc link at rustc release defaults (SIMD128 on for
  Rust and C, as for all wasm combos). AWS-LC has no hand-written wasm SIMD, so only auto-vectorisation.
- Runtime: Chromium 159.0.8154.6 headless (Playwright 1.65.2, chromium_headless_shell-1255), page
  served from 127.0.0.1 with COOP/COEP headers (`crossOriginIsolated=true`, 5 us `performance.now()`
  resolution). Clock: `std::time::Instant` -> emscripten `clock_gettime(CLOCK_MONOTONIC)` ->
  `performance.now()`. Randomness: AWS-LC DRBG seeded from emscripten `getentropy()` ->
  `crypto.getRandomValues`.
- Record labels: target `wasm32-browser`, runtime `chromium 159.0.8154.6 headless (emscripten)`.
- `cpt info`: target wasm32-unknown-emscripten, rustflags `-C target-feature=+simd128`, cpu features
  `simd128`; backend aws-lc-rs: aws-lc-rs 1.19.0, aws-lc-sys 0.47.0, AWS-LC 5.12.0, RNG AWS-LC
  internal DRBG, ECDSA random nonce, ML-DSA hedged.
- Artifacts: `runners/wasm32-browser-aws-lc-rs/www/cpt.wasm` 2,321,944 bytes (includes the embedded
  vectors, ~1.1 MB), sha256 4a0853d2a8786e48172344b8284e6ccc32f6d8875f9dce349b6f37a5b2cd1c62;
  `www/cpt.js` 58,886 bytes (emscripten glue).

## Verify
`node driver.mjs verify --backend aws-lc-rs` (in Chromium): kem 53/0/37, sig 74/0/12, aead 31/0/32,
hash 43/0/0, kdf 13/0/15 (pass/fail/skip) — TOTAL pass 214, fail 0, skip 96 (37 passes skipped some
sub-checks). Identical to wasm32-wasi-aws-lc-rs. Every skip is a declared N/A or an import-form
limitation (e.g. no ML-KEM seed import).

## N/A (from `cpt list`)
- X448 (kem), Ed448 (sig): aws-lc-rs has no X448 / Ed448.
- MLKEM768-P256, MLKEM768-X25519, MLKEM1024-P384: aws-lc-rs has no ML-KEM DeriveKeyPair(seed) import
  and no SHAKE256 API, both needed by the draft's seed expansion.
- batch-verify (all sig algs): aws-lc-rs has no batch verification API.
- AEGIS-* (all six): aws-lc-rs has no AEGIS.
- SHAKE128, SHAKE256 (kdf): aws-lc-rs exposes no SHAKE/XOF API.

Expected records: 77 (kem 18, sig 21, aead 18, hash 18, kdf 2) — confirmed by a smoke run.

## Benchmark
`runners/wasm32-browser-aws-lc-rs/run-bench.sh` (`TIME_MS`/`SAMPLES` env, default 500/3; `OUT`
default `results/wasm32-browser-aws-lc-rs.jsonl`) runs
`scripts/bench-lock.sh node driver.mjs --out ... bench --backend aws-lc-rs --target wasm32-browser
--runtime "chromium <ver> headless (emscripten)" --time-ms 500 --samples 3` (single worker thread).

## Caveats
- Emscripten, not wasm-bindgen like the other wasm32-browser combos: different libc/allocator
  (emscripten dlmalloc vs Rust's default on wasm32-unknown-unknown) and different glue, but the hot
  paths are pure wasm in both cases; the clock is the same `performance.now()`.
- Runs in a dedicated Web Worker (not the page main thread).
- AWS-LC on wasm is generic C: no AES/PMULL/SHA instructions, no assembly, so AES-GCM uses AWS-LC's
  constant-time software AES (expect it to be slow relative to native).
- emcc warns `unexpected binaryen version: 134 (expected 133)` (emsdk latest packaging; harmless) and
  `WASM_BIGINT is deprecated` (passed by rustc).

## Results summary (vs wasm32-wasi-aws-lc-rs, same AWS-LC 5.12.0 C code, wasmtime 51 / Cranelift)
- Sanity: 77/77 records (matches the expected count and the WASI run's keys exactly), all
  `ns_per_op` > 0, `iters` plausible, runtime label `chromium 159.0.8154.6 headless (emscripten)`,
  `emulated: false`. No absurd values.
- Chromium (V8 TurboFan) is consistently a bit **faster** than wasmtime for the same library: median
  ratio browser/WASI ~0.90 (range 0.69-1.01).
  - Curve25519 benefits most: X25519 encap/decap 0.69-0.72, Ed25519 sign/verify 0.74-0.77
    (64-bit multiply-heavy field arithmetic, apparently code-generated better by V8).
  - P-384/P-521 ~0.85-0.88; AES-GCM, SHA-3, ML-KEM ~0.88-0.93; ML-DSA sign ~0.94-0.98.
  - SHA-384/SHA-512 identical (1.00-1.01).
- Absolute examples (browser): AES-128-GCM 16 KiB ~99 MB/s (software AES, no AES instructions in
  wasm), ChaCha20-Poly1305 16 KiB ~735 MB/s, SHA-256 16 KiB ~513 MB/s, SHA-512 ~870 MB/s;
  ML-KEM-768 keygen/encap/decap 22.2/20.7/19.0 us; ML-DSA-65 sign/verify 241/63 us;
  P-256 ECDSA sign/verify 98/242 us; Ed25519 sign/verify 16.8/51.1 us; X25519 decap 39.7 us.
- Anomalies: none beyond the expected wasm patterns (P-384 is slower than P-521 in AWS-LC's generic
  C build, exactly as in the WASI run, so it is a property of AWS-LC's portable C code paths for
  these curves, not of the browser; cause not investigated); AES-GCM is ~7x slower than ChaCha20-Poly1305).
