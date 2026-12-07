# aarch64-linux / aws-lc-rs

Status: complete. Benchmark run 2026-12-07 18:24:50Z to 18:26:58Z (UTC), via `run-bench.sh`, as the only
benchmark running on the host. 77 records in `results/aarch64-linux-aws-lc-rs.jsonl` (matches expectation).

## Build / run method

- Image `cpt-native:arm64` (built from `docker/native/Dockerfile`, default `FEATURES=rustcrypto,aws-lc-rs,rind`,
  no extra `RUSTFLAGS`), image id `sha256:e6fcda43b7f6…`, created 2026-12-07T09:56:30-08:00. One binary
  with three backends; this combo selects `--backend aws-lc-rs`. No rebuild for this combo.
- Run natively (no emulation): `docker run --platform linux/arm64` on an Apple M4 Pro host; Docker engine
  29.8.2, linux/arm64 VM kernel 7.2.12 (OrbStack).
- Runner: `runners/aarch64-linux-aws-lc-rs/run-bench.sh` (wraps the `docker run` in `scripts/bench-lock.sh`;
  `--time-ms 500 --samples 3`, warmup default 100 ms, `--target aarch64-linux --runtime "docker linux/arm64"`,
  not `--emulated`; writes `results/aarch64-linux-aws-lc-rs.jsonl`, overwriting).

## Versions

- Rust: rustc 1.98.1 (48a229cea 2026-09-01), target `aarch64-unknown-linux-gnu`, profile release,
  RUSTFLAGS empty (no `target-cpu`; aws-lc's own asm does runtime CPU dispatch).
- Crates: aws-lc-rs 1.19.0, aws-lc-sys 0.47.0 (non-FIPS); bundled AWS-LC 5.12.0, compiled by cc + cmake
  with Debian bookworm clang/gcc inside `rust:1.98.1-bookworm`.
- Runtime base: `debian:bookworm-slim`.

## CPU features (`cpt info` inside the container)

`neon aes pmull sha2 sha3 dit` (aarch64-unknown-linux-gnu).

## Verify (`cpt verify --backend aws-lc-rs`, in the container)

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 53 | 0 | 37 |
| sig | 74 | 0 | 12 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 13 | 0 | 15 |
| **total** | **214** | **0** | **96** |

37 of the passes skipped some sub-checks (vector-import limitations declared by `cpt list`: ML-KEM has no
seed (d||z) import or deterministic encapsulation; ML-DSA has no deterministic signing). All skips are
reasons `cpt list` declares.

## N/A (from `cpt list`)

- X448 keygen/encap/decap: aws-lc-rs has no X448.
- MLKEM768-P256, MLKEM768-X25519, MLKEM1024-P384 (generic hybrids) keygen/encap/decap: no ML-KEM
  DeriveKeyPair(seed) import (only expanded-dk) and no SHAKE256 API, both needed by the draft's seed expansion.
- Ed448 (all ops): aws-lc-rs has no Ed448.
- batch-verify (Ed25519, P-256, P-384, P-521, ML-DSA-44/65/87): no batch verification API.
- AEGIS-128L/256/128X2/128X4/256X2/256X4 encrypt/decrypt: aws-lc-rs has no AEGIS.
- SHAKE128/SHAKE256 derive: aws-lc-rs exposes no SHAKE/XOF API (AWS-LC has it only via aws-lc-sys FFI).

## Expected records

77 measurements (kem 18, sig 21, aead 18, hash 18, kdf 2), from a throwaway full run with tiny timings.

## Caveats

- Linux VM on macOS (Docker/OrbStack): timings include VM scheduling effects; not bare-metal Linux.
- RNG is AWS-LC's internal DRBG; ECDSA uses random nonces, ML-DSA signing is hedged.
- No `-C target-cpu`; AWS-LC selects its aarch64 asm paths (AES/PMULL/SHA2/SHA3) at runtime.

## Summary of results (median ns/op, 500 ms x 3 samples)

- KEM: ML-KEM-768 keygen/encap/decap 6.6 / 6.7 / 7.8 us; ML-KEM-1024 9.3 / 9.7 / 11.4 us. X25519
  keygen 5.3 us, encap 21.8 us, decap 16.5 us. ECDH P-256 5.6 / 36.1 / 30.6 us; P-384 and P-521 are much
  slower (P-384 encap 137 us, P-521 encap 257 us). ML-KEM is about 3x faster than X25519 per encap/decap.
- Sig: Ed25519 sign 5.7 us, verify 27.9 us. P-256 sign 10.0 us, verify 27.4 us; P-384 55.5 / 144 us;
  P-521 109 / 285 us. ML-DSA-44/65/87 sign 41.7 / 63.9 / 86.0 us, verify 12.5 / 20.8 / 33.7 us
  (signing is hedged and uses rejection sampling, so per-call time varies; each sample averages many iterations).
- AEAD at 16 KiB: AES-128-GCM about 8.4 GB/s encrypt, AES-256-GCM about 7.8 GB/s, ChaCha20-Poly1305 about
  2.05 GB/s. At 64 B, AES-GCM is about 56-62 ns/op.
- Hash at 16 KiB: SHA-256 about 3.0 GB/s (SHA-2 instructions), SHA-384/512 about 1.67 GB/s, SHA3-256/384/512
  about 0.97 / 0.76 / 0.52 GB/s.
- KDF: HKDF-SHA256 366 ns, HKDF-SHA384 771 ns (32-byte output).

## Anomalies / sanity check

- No zero, negative or absurd values; `emulated` is false on all records; nothing was emitted for N/A combos.
- The phase A smoke run (20 ms samples, taken while other agents were compiling) was 1.3-2.5x slower
  for hashes than this run, which confirms that the earlier numbers were contended. Only this run counts.
- The X25519 encap/decap to keygen ratio (about 4x) is expected: keygen uses the fixed-base
  (precomputed) path, while encap/decap do a variable-base scalar multiplication.
- SHA3 at 64 B costs the same (about 174 ns) for all three output sizes because each is a single Keccak
  permutation.
