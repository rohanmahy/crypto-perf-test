# wasm32-wasi-openssl-3.5.10

Status: complete. Benchmark run 2026-12-07 18:45:33Z - 18:48:12Z UTC (exit 0), 96 records.

## Build
- Host: Apple M4 Pro, macOS (Darwin 25.6.0). Not emulated (wasmtime JIT-compiles wasm to native aarch64).
- Recipe: `runners/wasm32-wasi-openssl-3.5.10/README.md` / `build.sh`.
- OpenSSL 3.5.10 (official tarball, sha256 809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03,
  matches published `.sha256`), static libcrypto.a built with wasi-sdk 34.0 (clang 23.1.0-wasi-sdk),
  Configure target `linux-generic32`,
  `no-asm no-pic no-threads no-sock no-afalgeng no-ui-console no-shared no-dso no-module no-tests no-docs no-apps`,
  CFLAGS `--target=wasm32-wasip1 -O3 -msimd128 -D_WASI_EMULATED_GETPID -DOPENSSL_NO_SECURE_MEMORY`.
- One source patch: `runners/wasm32-wasi-openssl-3.5.10/wasi-getentropy.patch` — DRBG seeding via
  `getentropy()` -> WASI `random_get` (3.5.10 has no WASI entropy path; 4.x does).
- Rust: rustc 1.98.1 (48a229cea 2026-09-01), target `wasm32-wasip1`, release profile (opt-level 3, thin LTO,
  codegen-units 1), `--no-default-features --features openssl`.
- RUSTFLAGS: `-C target-feature=+simd128 -L /tmp/wasm32-wasi-openssl-3.5.10/extralib -l static=wasi-emulated-getpid`.
- Crates: openssl 0.10.82, openssl-sys 0.9.118 (+ direct EVP FFI). Runtime-reported library:
  `OpenSSL 3.5.10 1 Dec 2026`.
- Module: `tool/target/wasm32-wasi-openssl-3.5.10/wasm32-wasip1/release/cpt.wasm` (2,721,936 B,
  sha256 7e304bed8b1c74114e6ab7ea2cc5af20747510530ebc8d04b37904cdcb9960bd).

## Runtime
- wasmtime 51.0.1 (af889753a 2026-12-04), `wasmtime run` defaults (Cranelift, SIMD enabled).
- `cpt info`: target wasm32-wasip1, cpu features `simd128`.
- Clock: WASI `clock_time_get`. RNG: OpenSSL DRBG seeded from WASI `random_get` (patched), Rust side
  `getrandom` also `random_get`.
- Labels: `--target wasm32-wasi --runtime "wasmtime 51.0.1 (wasm32-wasip1)"`, emulated = false.

## Verify
`wasmtime run --dir vectors::/vectors cpt.wasm verify --vectors /vectors`

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 94 | 0 | 0 |
| sig | 87 | 0 | 0 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 28 | 0 | 0 |
| total | 283 | 0 | 32 |

All 32 skips are AEGIS (N/A: OpenSSL has no AEGIS). No passes skipped sub-checks.

## Coverage / N/A
Full openssl backend matrix: 70 alg/op pairs, **96 records** expected (kem 30, sig 24, aead 18, hash 18,
kdf 6); confirmed by a tiny full smoke run (96 records).
- AEGIS-*: OpenSSL has no AEGIS implementation.
- batch-verify (all sig algs): OpenSSL has no batch signature verification API.

## Caveats
- `no-asm`: all OpenSSL code is portable C compiled to wasm (no AES/SHA/bignum assembly, no hardware
  AES; AES-GCM uses the constant-time C fallback and will be slow). `-msimd128` only enables clang
  autovectorisation; OpenSSL has no wasm SIMD code.
- `linux-generic32` => 32-bit bignum limbs (`BN_ULONG` = 32 bit) and no `ec_nistp_64_gcc_128`; EC/ECDSA
  are therefore slower than a 64-bit-limb build would be. Same config as wasm32-wasi-openssl-4.1.1, so
  3.5 vs 4.1 on WASI is like-for-like (4.1.1 build differs slightly: PIC default, a few more `no-*`
  options, no patch).
- `no-threads`: single-threaded build (benchmark is single-threaded anyway).
- Phase-A smoke runs were done while other agents were compiling; those numbers are meaningless.

## Benchmark
`runners/wasm32-wasi-openssl-3.5.10/run-bench.sh` -> `results/wasm32-wasi-openssl-3.5.10.jsonl`
(`--time-ms 500 --samples 3`, warmup default 100 ms, wrapped in `scripts/bench-lock.sh`, nothing else
benchmarking concurrently). Run 2026-12-07 18:45:33Z to 18:48:12Z UTC, exit 0, **96 records** (as expected),
no errors or traps.

### Sanity check / notable results
- All values plausible; no zero/absurd ns_per_op. Encrypt vs decrypt, and ECDH encap ~= keygen + decap, all
  consistent.
- Practically identical to wasm32-wasi-openssl-4.1.1 (same C code paths on WASI): e.g. X25519 decap 41.3 vs
  41.2 us, P-256 decap 595 vs 599 us, ML-KEM-768 decap 23.4 vs 23.4 us, SHA-256 16 KiB 32.8 vs 32.9 us;
  AES-128-GCM 16 KiB 92 vs 98 us (3.5.10 ~6% faster, possibly `no-pic`).
- Biggest wasm penalties vs native aarch64-linux-openssl-3.5.10 (asm): AES-128-GCM 16 KiB 92 us vs 2.1 us
  (~45x, constant-time C AES + GHASH, no AES/PMULL instructions); NIST curves P-256 sign 625 us vs 12 us
  (~50x, generic 32-bit-limb BN EC code instead of the nistz256 asm); P-384/P-521 likewise (1.2 / 3.8-4 ms).
- Comparatively small penalties: X25519 decap (~2.2x, 64-bit C field code), ML-KEM-768 decap (~1.9x); SHA-256 16 KiB ~6x (no SHA2 instructions).
- ChaCha20-Poly1305 (657 MB/s) is ~3.7x faster than AES-128-GCM (178 MB/s) here.
- SHA-512/384 faster than SHA-256 per byte (865 vs 500 MB/s), as usual for 64-bit-capable C code.
- SHA3-256/384/512 at 64 B are all ~410 ns (single Keccak permutation each), as expected.
