# wasm32-browser-openssl-3.5.10

Status: complete. Full benchmark run 2026-12-07, 18:59:29Z to 19:02:07Z (96 records).

## Build

Recipe and scripts: `runners/wasm32-browser-openssl-3.5.10/` (README.md, `build-openssl.sh`,
`build-cpt.sh`, `run.mjs`, `web/`, `run-bench.sh`).

- OpenSSL 3.5.10, official tarball
  (sha256 `809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03`, equal to the published
  `.sha256`), compiled with emscripten to a static `libcrypto.a`:
  `./Configure linux-generic32 no-asm no-threads no-shared no-dso no-sock no-tests no-docs no-apps
  no-afalgeng no-ui-console no-secure-memory no-engine no-module CC=emcc AR=emar RANLIB=emranlib -O3
  -msimd128` (effective CFLAGS `-Wall -O3 -O3 -msimd128`; wasm SIMD per lead decision). Portable C only (no wasm assembly exists); `THIRTY_TWO_BIT` bignums
  with `BN_LLONG`. `cpt info` reports `OpenSSL 3.5.10 1 Dec 2026` at runtime.
- `cpt` (feature `openssl` only) for `wasm32-unknown-emscripten`, `cargo build --release --locked`,
  `OPENSSL_DIR=<emscripten openssl> OPENSSL_STATIC=1`. Crates: openssl 0.10.82, openssl-sys 0.9.118
  (+ direct EVP FFI). Profile: opt-level 3, thin LTO (Rust only), codegen-units 1.
- RUSTFLAGS: `-C target-feature=+simd128` plus emscripten link args: `-sINVOKE_RUN=0 -sEXPORTED_RUNTIME_METHODS=callMain,FS
  -sALLOW_MEMORY_GROWTH=1 -sSTACK_SIZE=8388608 -sMODULARIZE=1 -sEXPORT_NAME=createCpt
  -sENVIRONMENT=web,worker,node -sEXIT_RUNTIME=1`. No other target-cpu flags. Neither OpenSSL nor
  the backend has hand-written wasm SIMD code; SIMD comes only from LLVM auto-vectorization
  (`llvm-objdump` finds ~10k v128/i32x4/... instructions in libcrypto.a, ~11k in cpt.wasm).
- Toolchain: rustc 1.98.1 (48a229cea 2026-09-01), cargo 1.98.1, emscripten 7.0.3 (emsdk 6f5f24b,
  "latest"; harmless linker warnings: `WASM_BIGINT is deprecated`, `unexpected binaryen version 134
  (expected 133)`).
- Runtime: Chrome Headless Shell 159.0.8154.6 (Playwright 1.65.2, `chromium_headless_shell-1255`),
  Node v26.12.0, Apple M4 Pro host (macOS). Not emulated (wasm JIT-compiled by V8 natively on arm64).
- Execution: page served from 127.0.0.1 with COOP/COEP (`crossOriginIsolated = true`, ~5 us
  `performance.now()` resolution); cpt runs unmodified (`main()` via emscripten `callMain`) in a
  dedicated Web Worker, single-threaded. Clock: `std::time::Instant` -> emscripten `clock_gettime`
  -> `performance.now()`.
- CPU features (`cpt info`): `simd128`.
- Record labels: target `wasm32-browser`, runtime `chromium 159.0.8154.6 headless (emscripten)`,
  `emulated: false`.
- Shared-file edits: none.

## Verify

(Re-run after the simd128 rebuild; unchanged.)

`node runners/wasm32-browser-openssl-3.5.10/run.mjs -- verify` (in Chromium), exit 0:

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 94 | 0 | 0 |
| sig | 87 | 0 | 0 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 28 | 0 | 0 |
| **total** | **283** | **0** | **32** |

All 32 skips are AEGIS vectors (OpenSSL has no AEGIS), matching `cpt list`. Identical to the native
`cpt-openssl:3.5.10-arm64` image (283/0/32).

## N/A (from `cpt list`)

- AEGIS-128L, AEGIS-256, AEGIS-128X2, AEGIS-128X4, AEGIS-256X2, AEGIS-256X4 (encrypt/decrypt):
  OpenSSL has no AEGIS implementation.
- batch-verify for all signature algorithms: OpenSSL has no batch signature verification API.

Everything else is measured: 96 records expected (kem 30, sig 24, aead 18, hash 18, kdf 6).
A full-category smoke run (`--time-ms 10 --samples 1`) produced all 96 (re-run with simd128).

## Benchmark

`runners/wasm32-browser-openssl-3.5.10/run-bench.sh` (under `scripts/bench-lock.sh`, SPEC defaults
`--time-ms 500 --samples 3`, warmup 100 ms) -> `results/wasm32-browser-openssl-3.5.10.jsonl`.
Run 2026-12-07T18:59:29Z to 19:02:07Z (about 2.6 min), exit 0, 96 records, as expected. All
`ns_per_op`/`iters` values are positive; all records have the same target/runtime labels,
`emulated: false` and `library_version` 3.5.10. Same build as above (simd128 on), nothing rebuilt.

Notable results:
- Compared with the WASI build of the same library (`results/wasm32-wasi-openssl-3.5.10.jsonl`,
  wasmtime): same 96 keys; browser/WASI time ratio median 0.91 (range 0.81 to 1.18). So V8 is
  slightly faster than wasmtime for most of the portable C: SHA-3/SHAKE ~0.85, EC/X25519/ML-KEM
  ~0.9, ML-DSA ~1.0. Exceptions where the browser is slower: Ed448 keygen/sign and X448 keygen
  (~1.18, while Ed448 verify and X448 decap are faster at 0.82 to 0.84) and AES-GCM at 16 KiB
  (~1.11; table-based AES + GHASH).
- Throughput (16 KiB): ChaCha20-Poly1305 ~650 MB/s, SHA-512 ~835 MB/s, SHA-256 ~510 MB/s,
  SHA3-256 ~430 MB/s, AES-128-GCM only ~160 MB/s (portable table AES; ChaCha is ~4x faster here).
- Public-key: X25519 decap 37 us, Ed25519 sign 16 us / verify 44 us, ML-KEM-768 encap 14 us /
  decap 22 us, ML-DSA-65 sign 550 us / verify 120 us, P-256 ECDH decap 0.52 ms, P-384 1.09 ms,
  P-521 3.6 ms. MLKEM768-X25519 decap 59 us vs MLKEM768-P256 544 us (the P-256 part dominates).
- Compared with native `aarch64-linux-openssl-3.5.10` (asm): the slowdown is very uneven. AES-128-GCM
  16 KiB is ~49x slower (native uses AES/PMULL instructions), P-256 ~16x (native uses
  ecp_nistz256 asm), SHA-256 ~6x (SHA-2 instructions), ChaCha20-Poly1305 ~3.3x, SHA3-256 ~2.5x,
  X25519 ~2x, ML-KEM-768 ~1.8x, Ed25519 sign ~1.3x, ML-DSA-65 sign ~1.1x.

Anomalies: none beyond the above. No errors, no outliers that suggest timer or throttling
problems (the run was in a dedicated worker of a foreground headless page; 5 us timer).

## Caveats

- No assembly: OpenSSL's AES (table-based C, not constant-time-hardware AES), GHASH, ChaCha20,
  Poly1305, SHA-2/SHA-3, bignum and EC code are all the portable C fallbacks. Native builds use
  ARMv8 crypto extensions / NEON asm, so native vs browser ratios for OpenSSL are much larger than
  for pure-Rust libraries.
- P-256 uses OpenSSL's generic `EC_GFp_mont` path (the `ecp_nistz256` code is asm-only;
  `enable-ec_nistp_64_gcc_128` was not enabled, to keep upstream defaults), so P-curve ops are
  comparatively slow (~0.5 ms per P-256 op in the smoke run).
- wasm SIMD (simd128) is on, but only via compiler auto-vectorization of OpenSSL's portable C.
- 32-bit bignum limbs (`linux-generic32`, as wasm32 `long` is 32-bit), with 64-bit products via
  `BN_LLONG`.
- Randomness: OpenSSL's default "os" seed source, which emscripten backs with
  `crypto.getRandomValues` (DRBG seeding only; not in timed loops beyond normal reseeding).
