# wasm32-browser-openssl-4.1.1

Status: complete. Full benchmark run 2026-12-07 19:05:37Z – 19:08:15Z (UTC), 96 records, exit 0.

## Build
- Host: Apple M4 Pro, macOS (Darwin 25.6.0). Not emulated (V8 JIT-compiles wasm to native aarch64).
- Recipe: `runners/wasm32-browser-openssl-4.1.1/README.md` / `build.sh`.
- Toolchain: emscripten 7.0.3 (emsdk `latest`, emsdk commit 6f5f24b; emcc warns "unexpected binaryen
  version 134 (expected 133)", harmless), rustc 1.98.1 (48a229cea 2026-09-01), target
  `wasm32-unknown-emscripten`, release profile (opt-level 3, thin LTO, codegen-units 1),
  `--no-default-features --features openssl`.
- OpenSSL 4.1.1 (official tarball, sha256 cb6a1080edd2f71fd0cf785d57df479fe67998aa166151f407cb50e50db8fc62),
  static libcrypto.a, `emconfigure ./Configure linux-generic32 no-asm no-threads no-shared no-dso no-sock
  no-tests no-docs no-apps no-afalgeng no-ui-console no-engine -O3 -msimd128`. No source patches
  (only `CROSS_COMPILE=` cleared in the generated Makefile). RNG seeding: `getentropy()`
  (OpenSSL's `__EMSCRIPTEN__` path) -> `crypto.getRandomValues`.
- RUSTFLAGS: `-C target-feature=+simd128` + emscripten link args (`-sALLOW_MEMORY_GROWTH=1
  -sSTACK_SIZE=8388608 -sMODULARIZE=1 -sEXPORT_NAME=createCpt -sINVOKE_RUN=0 -sEXIT_RUNTIME=1
  -sEXPORTED_RUNTIME_METHODS=callMain,FS -sENVIRONMENT=web,worker,node`).
  `cpt info` cpu features: `simd128`.
- Crates: openssl 0.10.82, openssl-sys 0.9.118 (+ direct EVP FFI). Runtime-reported library:
  `OpenSSL 4.1.1 1 Dec 2026`.
- Output: `cpt.wasm` ~2.2 MB + `cpt.js` 62 KB glue. No shared-code changes.

## Runtime
- Chromium 159.0.8154.6 headless (Playwright 1.65.2 `chromium_headless_shell-1255`), page served on
  127.0.0.1 with COOP/COEP (`crossOriginIsolated = true`, so `performance.now()` has 5 us
  resolution). cpt's unmodified `main()` runs via `callMain` in a dedicated Web Worker (fresh module per
  invocation); vectors are fetched into MEMFS.
- Clock: Rust std `Instant` -> emscripten `clock_gettime(CLOCK_MONOTONIC)` -> `performance.now()`.
- Labels: `--target wasm32-browser --runtime "chromium 159.0.8154.6 headless (emscripten 7.0.3)"`,
  emulated = false.

## Verify
`node runners/wasm32-browser-openssl-4.1.1/run.mjs verify --vectors /vectors --backend openssl` (in Chromium)

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 94 | 0 | 0 |
| sig | 87 | 0 | 0 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 28 | 0 | 0 |
| total | 283 | 0 | 32 |

Identical to native OpenSSL 4.1.1. All 32 skips are AEGIS (N/A: OpenSSL has no AEGIS).

## Coverage / N/A
Full openssl backend matrix: 70 alg/op pairs, **96 records** expected (kem 30, sig 24, aead 18,
hash 18, kdf 6); confirmed by a phase-A tiny full run (`--time-ms 5 --samples 1 --warmup-ms 5`).
- AEGIS-*: OpenSSL has no AEGIS implementation.
- batch-verify (all sig algs): OpenSSL has no batch signature verification API.

## Caveats
- `no-asm`: all OpenSSL code is portable C compiled to wasm (no AES/SHA/bignum assembly, no hardware
  AES); AES-GCM uses OpenSSL's constant-time C fallback and will be slow. `-msimd128` only enables
  autovectorisation (OpenSSL has no wasm SIMD intrinsics).
- `no-threads`: single-threaded build.
- Benchmark runs in a Web Worker (not the main thread), so page rendering does not interfere.
- Phase-A smoke runs were done while other agents were compiling; their numbers are meaningless.

## Benchmark
`runners/wasm32-browser-openssl-4.1.1/run-bench.sh` -> `results/wasm32-browser-openssl-4.1.1.jsonl`
(`--time-ms 500 --samples 3`, default warmup 100 ms, Playwright driver wrapped in
`scripts/bench-lock.sh`). Run 2026-12-07 19:05:37Z – 19:08:15Z UTC, ~2.6 min, crossOriginIsolated = true,
no errors in the log.

### Sanity check
- 96 records (kem 30, sig 24, aead 18, hash 18, kdf 6), all `emulated: false`, all with the runtime label
  `chromium 159.0.8154.6 headless (emscripten 7.0.3)`, all ns_per_op > 0, no absurd values.
- Against `wasm32-wasi-openssl-4.1.1` (same OpenSSL source, same no-asm/-O3/-msimd128 flags, wasi-sdk
  + wasmtime 51): browser/wasi ns-per-op ratio median 0.91 (range 0.77–1.19). So Chromium/V8 runs this
  code about 10% faster than wasmtime/Cranelift.

### Notable results
- Bulk throughput at 16 KiB: ChaCha20-Poly1305 ~650 MB/s, AES-128-GCM ~160 MB/s, AES-256-GCM ~138 MB/s
  (no-asm constant-time C AES, no hardware AES in wasm), SHA-512 ~830 MB/s, SHA-256 ~510 MB/s,
  SHA3-256 ~430 MB/s.
- ML-KEM-768 keygen/encap/decap 29.5/13.8/21.7 us. ML-DSA-65 keygen/sign/verify 121/444/95 us.
- Classic ECC (portable C bignum, no asm) is slow: P-256 ECDH keygen 0.51 ms, ECDSA P-256
  sign/verify 0.55/0.41 ms, P-521 sign 3.8 ms. X25519 (16 us keygen) and Ed25519 (16 us sign,
  44 us verify) use OpenSSL's dedicated 64-bit-limb code and are far faster. So the ECC hybrids are
  dominated by ECC: MLKEM768-P256 encap 1.04 ms against MLKEM768-X25519 encap 68 us.
- ECDH "encap" is about 2× keygen as expected (ephemeral keygen plus DH).

### Anomalies
- X448 keygen and Ed448 keygen/sign are ~18% *slower* in the browser than under wasmtime, while
  X448/Ed448 decap/verify are 6–16% faster. Fixed-base curve448 scalar multiplication seems to JIT
  less well in V8; this is a reproducible codegen difference, not noise (it shows up the same way in
  all three fixed-base ops).
- Ed25519 verify is 23% faster in the browser than under wasmtime, the largest gap; otherwise there's
  nothing unusual.
- ML-DSA sign is ~5% slower in the browser (hedged signing has data-dependent rejection loops, so
  it's noisier).
