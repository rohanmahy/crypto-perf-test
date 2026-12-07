# wasm32-wasi-aws-lc-rs

Status: complete. Full benchmark run 2026-12-07 18:43:18Z – 18:45:26Z (UTC) via
`runners/wasm32-wasi-aws-lc-rs/run-bench.sh` (`--time-ms 500 --samples 3 --warmup-ms 100`, under
`scripts/bench-lock.sh`). 77 records in `wasm32-wasi-aws-lc-rs.jsonl` (as expected), all
target `wasm32-wasi`, runtime `wasmtime 51.0.1 (wasm32-wasip1)`, emulated false; no zero/negative
or absurd values.

## Build
- Target: `wasm32-wasip1` (WASI preview 1), run under wasmtime. Not emulated (wasm JIT/AOT via Cranelift
  on the host, Apple M4 Pro).
- Method: `runners/wasm32-wasi-aws-lc-rs/build.sh` — aws-lc-sys cc builder (no cmake) with wasi-sdk 34
  clang (LLVM 23.1.0-wasi-sdk) as `CC_wasm32_wasip1`, `--sysroot=<wasi-sdk>/share/wasi-sysroot -msimd128`,
  prebuilt "universal" bindings, symbol prefix `aws_lc_0_47_0`. AWS-LC compiles in its `OPENSSL_WASM_WASI`
  configuration: generic C (no assembly), no threads, `getentropy()` randomness, no jitter entropy.
- Toolchain: rustc 1.98.1, cargo 1.98.1, release profile (opt-level 3, thin LTO, codegen-units 1);
  C compiled by the cc crate at the cargo opt-level (-O3).
- Crates: aws-lc-rs 1.19.0, aws-lc-sys 0.47.0; library AWS-LC 5.12.0.
- RUSTFLAGS: `-C target-feature=+simd128`; CFLAGS: `-msimd128` (wasm SIMD128 on for Rust and C, same as
  wasm32-wasi-rustcrypto). AWS-LC has no hand-written wasm SIMD code, so SIMD only matters through
  compiler auto-vectorisation.
- Runtime: wasmtime 51.0.1 (default config, Cranelift).
- `cpt info`: target wasm32-wasip1, cpu features `simd128`; backend aws-lc-rs: RNG AWS-LC internal DRBG,
  ECDSA random nonce, ML-DSA hedged.
- Module: `/tmp/wasm32-wasi-aws-lc-rs/cpt.wasm`, 1,446,684 bytes,
  sha256 1170361beceb24820dcef814bb534521da86a978f8117ba770325df24c756e56.

## Verify
`cpt verify --backend aws-lc-rs` under wasmtime: kem 53/0/37, sig 74/0/12, aead 31/0/32, hash 43/0/0,
kdf 13/0/15 (pass/fail/skip) — TOTAL pass 214, fail 0, skip 96 (37 passes skipped some sub-checks).
Every skip is a declared N/A or an import-form
limitation (e.g. no ML-KEM seed import).

## N/A (from `cpt list`)
X448, Ed448 (no such algorithms in aws-lc-rs); hybrid KEMs (no ML-KEM DeriveKeyPair(seed) import and no
SHAKE API); batch-verify (no API); AEGIS (none); SHAKE128/256 (no XOF API in aws-lc-rs).
Measured: 53 alg/op rows → 77 records expected (aead/hash at 3 sizes each).

## Caveats
- Everything in AWS-LC runs as portable C on wasm: no AES-NI/ARMv8 crypto, no assembly bignum or
  SHA/ChaCha code, so this compares the generic C paths, not the optimised native ones. AES-GCM uses
  AWS-LC's portable (no-hardware) AES/GHASH fallback.

## Notable results
- ML-KEM is fast relative to ECDH even as portable C: ML-KEM-768 keygen/encap/decap ~24/22/21 us vs
  X25519 25/83/58 us and P-256 73/315/244 us.
- AES-GCM is slow without hardware AES: ~85-88 MB/s (AES-128) and ~66-68 MB/s (AES-256) at 1-16 KiB,
  versus ChaCha20-Poly1305 at ~630-705 MB/s, i.e. ChaCha is ~8-10x faster on wasm.
- SHA-384/SHA-512 (~875 MB/s at 16 KiB) beat SHA-256 (~500 MB/s): the 64-bit-word SHA-2 benefits from
  wasm's native i64 ops.
- ML-DSA sign 159/247/312 us, verify 42/66/109 us (44/65/87).

## Anomalies
- P-521 is faster than P-384 for every op (e.g. ECDH decap 456 us vs 921 us; ECDSA verify 626 us vs
  988 us). The ordering is consistent across all kem and sig ops, so it is
  unlikely to be noise. A plausible (unverified) explanation is that AWS-LC's portable P-521 code path is
  more efficient on wasm than its P-384 path.
