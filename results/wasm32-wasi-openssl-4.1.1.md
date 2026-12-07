# wasm32-wasi-openssl-4.1.1

Status: complete. Benchmark run 2026-12-07 19:48–19:51 CET (via `scripts/bench-lock.sh`), 96 records.

## Build
- Host: Apple M4 Pro, macOS (Darwin 25.6.0). Not emulated (wasmtime JIT-compiles to native aarch64).
- Recipe: `runners/wasm32-wasi-openssl-4.1.1/README.md` (`build-openssl.sh`, `build-cpt.sh`).
- OpenSSL 4.1.1 (official tarball, sha256 cb6a1080edd2f71fd0cf785d57df479fe67998aa166151f407cb50e50db8fc62),
  static libcrypto.a/libssl.a built with wasi-sdk 34 (clang 23.1.0-wasi-sdk), Configure target
  `linux-generic32`, `no-asm no-threads no-shared no-dso no-tests no-apps no-docs no-sock no-dgram no-http
  no-afalgeng no-ui-console no-secure-memory no-async no-engine no-quic`, CFLAGS
  `-O3 -msimd128 -DOPENSSL_NO_SECURE_MEMORY -D_WASI_EMULATED_{SIGNAL,MMAN,GETPID,PROCESS_CLOCKS}`.
  No source patches.
- Rust: rustc 1.98.1 (48a229cea 2026-09-01), target `wasm32-wasip1`, release profile (opt-level 3,
  thin LTO, codegen-units 1), `--no-default-features --features openssl`.
- RUSTFLAGS: `-C target-feature=+simd128` plus `-l static=wasi-emulated-*` link flags.
  `cpt info` cpu features: `simd128`.
- Crates: openssl 0.10.82, openssl-sys 0.9.118 (+ direct EVP FFI). Runtime-reported library:
  `OpenSSL 4.1.1 1 Dec 2026`.
- Module: `tool/target/wasm32-wasi-openssl-4.1.1/wasm32-wasip1/release/cpt.wasm` (~2.9 MB).

## Runtime
- wasmtime 51.0.1 (af889753a 2026-12-04), `wasmtime run` defaults (Cranelift, SIMD enabled).
- Clock: WASI `clock_time_get`. RNG: OpenSSL's DRBG seeded via `getentropy()` -> WASI `random_get`
  (OpenSSL 4.1.1's own `__wasi__` seeding path; the Rust side's getrandom also uses `random_get`).
- Labels: `--target wasm32-wasi --runtime "wasmtime 51.0.1 (wasm32-wasip1)"`, emulated = false.

## Verify
`wasmtime run --dir vectors::/vectors cpt.wasm verify --vectors /vectors --backend openssl`

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 94 | 0 | 0 |
| sig | 87 | 0 | 0 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 28 | 0 | 0 |
| total | 283 | 0 | 32 |

Identical to native aarch64-linux-openssl-4.1.1. All 32 skips are AEGIS (N/A: OpenSSL has no AEGIS).

## Coverage / N/A
Full openssl backend matrix (same as native): 70 alg/op pairs, **96 records** expected
(kem 30, sig 24, aead 18, hash 18, kdf 6).
- AEGIS-* : OpenSSL has no AEGIS implementation.
- batch-verify (all sig algs): OpenSSL has no batch signature verification API.

## Caveats
- `no-asm`: all OpenSSL code is portable C compiled to wasm (no AES/SHA/bignum assembly, no
  hardware AES); AES-GCM uses OpenSSL's constant-time C fallback and will be slow. C code compiled with
  `-msimd128` (autovectorisation only; OpenSSL has no wasm SIMD intrinsics).
- `no-threads`: single-threaded build (benchmark is single-threaded anyway; no lock overhead).
- Phase-A smoke runs were done while other agents were compiling; their numbers are meaningless.

## Benchmark
`runners/wasm32-wasi-openssl-4.1.1/run-bench.sh` -> `results/wasm32-wasi-openssl-4.1.1.jsonl`
(`--time-ms 500 --samples 3 --warmup-ms 100`, wrapped in `scripts/bench-lock.sh`).
Run 2026-12-07 19:48:21–19:50:58 CET, exit 0, 96/96 records (kem 30, sig 24, aead 18, hash 18, kdf 6),
no zero/negative/absurd values. Same binary as verified above (no rebuild).

### Notable results (vs native aarch64-linux-openssl-4.1.1 and wasm32-wasi-rustcrypto)
- Typical wasm penalty vs native OpenSSL: ~2x for ML-KEM, ML-DSA, SHA-512/384, SHA-3/SHAKE,
  X25519/Ed25519 (1.3-2.2x).
- ML-KEM / ML-DSA: OpenSSL-on-wasm is 3-8x faster than RustCrypto-on-wasm (ML-KEM-768 encap
  15.1 us vs 53.2 us; ML-DSA-65 sign 425 us vs 1.49 ms). Same for X448/Ed448 (2-4x faster).
- **P-256 is the big outlier: ~20-55x slower than native** (keygen 592 us vs 10.9 us, sign 636 us,
  verify 481 us). Native uses the `ecp_nistz256` assembly; with `no-asm` on a 32-bit target OpenSSL
  falls back to the generic BIGNUM EC code (the 64-bit `ecp_nistp256.c` needs `__uint128_t`/`enable-
  ec_nistp_64_gcc_128`, not used). RustCrypto p256 on wasm is ~9x faster. P-384/P-521 (generic on
  native too) are ~3-4x native and 2-3x slower than RustCrypto; MLKEM768-P256 hybrid inherits the P-256
  cost (13-26x native).
- AES-GCM: 137-167 MB/s at 16 KiB (36-55x slower than native AES/PMULL), ~30% slower than RustCrypto's
  soft AES on wasm. Expected: portable C table-free/constant-time fallback, no HW AES in wasm.
- ChaCha20-Poly1305: 654 MB/s at 16 KiB (3.3x native), slightly faster than RustCrypto on wasm.
- SHA-256: ~500 MB/s (6x native, which uses SHA2 instructions); SHA-512: ~850 MB/s (2x native).
- HKDF: 2.1-2.3 us, ~2x RustCrypto on wasm (EVP_KDF per-call overhead dominates at L=32).

### Anomalies / caveats
- None in the measurement itself (lock held for the whole run, no other bench concurrent).
- The P-256 gap is a build-configuration artefact (no-asm, 32-bit generic EC), not a wasmtime issue.

