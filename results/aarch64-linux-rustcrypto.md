# aarch64-linux-rustcrypto

Target `aarch64-linux`, library RustCrypto, backend `rustcrypto`. Runtime label `docker linux/arm64`,
**not emulated** (native arm64 container on an Apple M4 Pro host).

## Build

- Image `cpt-native:arm64` (`docker/native/Dockerfile`, defaults: `FEATURES=rustcrypto,aws-lc-rs,rind`,
  `RUSTFLAGS=""`), built with `docker build --platform linux/arm64 -f docker/native/Dockerfile -t cpt-native:arm64 .`
  Image id `sha256:e6fcda43b7f6...`, created 2026-12-07 18:56 CET (after the last tool/src change).
  The binary contains three backends; `--backend rustcrypto` selects this one.
- Toolchain: rustc 1.98.1 (48a229cea 2026-09-01), base `rust:1.98.1-bookworm`, runtime `debian:bookworm-slim`,
  `cargo build --release --locked` (tool/Cargo.lock), target `aarch64-unknown-linux-gnu`.
- RUSTFLAGS: none (no `target-cpu`); crates use runtime CPU-feature detection where they support it.
- Crates (`cpt info`): aes-gcm 0.11.1, chacha20poly1305 0.11.0, sha2 0.11.3, sha3 0.12.0, shake 0.1.0,
  hkdf 0.13.0, p256 0.14.0, p384 0.14.0, p521 0.14.0, ml-kem 0.3.4, ml-dsa 0.1.2,
  ed448-goldilocks 0.14.0-pre.15, x448 0.14.0-pre.12, x25519-dalek 3.0.0, ed25519-dalek 3.0.0,
  aegis 0.9.22 (bundled libaegis C code, not pure-rust).
- RNG: getrandom SysRng (OS randomness per call). ECDSA signing: RFC 6979 with added randomness.
  ML-DSA signing: hedged.

## Runtime

- Host: Apple M4 Pro, macOS. Docker Engine 29.8.2; the Linux VM kernel is
  `7.2.12-orbstack` (OrbStack), aarch64. Container run with `--platform linux/arm64`.
- CPU features detected in the container (`cpt info`): `neon aes pmull sha2 sha3 dit`.

## Verify

`docker run --rm --platform linux/arm64 cpt-native:arm64 verify --backend rustcrypto` (exit 0):

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 94 | 0 | 0 |
| sig | 88 | 0 | 0 |
| aead | 63 | 0 | 0 |
| hash | 43 | 0 | 0 |
| kdf | 28 | 0 | 0 |
| **total** | **316** | **0** | **0** |

No sub-check skips.

## Benchmark

`runners/aarch64-linux-rustcrypto/run-bench.sh` = `scripts/bench-lock.sh docker run --rm --platform linux/arm64
-v results:/work/out cpt-native:arm64 bench --backend rustcrypto --time-ms 500 --samples 3 --target aarch64-linux
--runtime "docker linux/arm64" --out /work/out/aarch64-linux-rustcrypto.jsonl`.

Expected records: 133 (kem 30, sig 25, aead 54, hash 18, kdf 6).

## N/A (from `cpt list`)

| alg | op | reason |
|---|---|---|
| Ed448 | batch-verify | ed448-goldilocks has no batch verification API |
| P-256 / P-384 / P-521 (ECDSA) | batch-verify | p256/p384/p521 (ecdsa crate) have no batch verification API |
| ML-DSA-44 / 65 / 87 | batch-verify | ml-dsa crate has no batch verification API |

Everything else in SPEC.md is measured (incl. X448, Ed448, all hybrids, all AEGIS variants, SHAKE).

## Caveats

- Docker runs inside a Linux VM (OrbStack) on macOS; native arm64, but scheduling/timer behaviour of the
  VM may differ slightly from bare-metal Linux.
- `library_version` in records is the crate of the measured primitive (e.g. `sha2 0.11.3`).
- AEGIS uses the `aegis` crate's bundled C implementation (libaegis), not Rust code.
- No `-C target-cpu`; SIMD/crypto-extension use depends on each crate's runtime detection.

## Results

**Canonical run: run 2.** It ran 2026-12-07 20:22:25 to 20:26:03 CET (about 3.6 min) using `run-bench.sh` with
SPEC defaults (500 ms × 3 samples, 100 ms warmup), under `scripts/bench-lock.sh`, with nothing else running on
the machine. Its output is `results/aarch64-linux-rustcrypto.jsonl`.

Run 1 (19:20:31 to 19:24:09 CET) overlapped with other agents' unlocked verify and smoke runs. It is kept only
for comparison, at `/tmp/aarch64-linux-rustcrypto.run1.jsonl`.

`results/aarch64-linux-rustcrypto.jsonl` checks:
- 133 records (kem 30, sig 25, aead 54, hash 18, kdf 6), all unique.
- Every record is labelled `emulated:false` with the expected target and runtime.
- No record has a zero or absurd value.
- The 7 N/A lines (batch-verify) match `cpt list`.

### Run 1 vs run 2

For the 133 records, the run2/run1 ratio of ns/op has a median of 1.012 and ranges from 0.81 to 1.12. Six
records differ by more than 5%. Three differ by more than 10%:

| record | run 1 | run 2 | run2/run1 |
|---|---:|---:|---:|
| kem X25519 encap | 34.17 µs | 29.73 µs | 0.870 |
| kem P-384 encap | 646.5 µs | 522.6 µs | 0.808 |
| kem P-521 decap | 326.8 µs | 367.3 µs | 1.124 |

Two of the three large differences are ECDH encap, which does a keygen plus a DH. The rest agrees within a
few percent, so run 1 was only mildly disturbed.

**P-521 keygen, kem vs sig.** The discrepancy persists, so it is systematic, not noise:

| run | kem keygen | sig keygen |
|---|---:|---:|
| run 1 | 327 µs | 377 µs |
| run 2 | 331 µs | 380 µs |

Sig keygen is about 15% slower in both runs. For P-384 the two keygens are equal (100 vs 101 µs). Both paths
compute the public key with `elliptic_curve::PublicKey::from_secret_scalar`:
- kem: `SecretKey::random` → `public_key()`, plus a SEC1 encoding.
- sig: `ecdsa::SigningKey::random` → `NonZeroScalar` → `From<NonZeroScalar>`.

The kem path even does extra work, so the gap is not explained by the algorithm. It is probably a
codegen/inlining difference in p521's generic scalar-mul between the two monomorphisations. I have not
investigated further.

### Notable results (run 2, medians)

- **AEAD:** AES-GCM reaches about 5.5 GB/s (AES-128) and 5.1 GB/s (AES-256) at 16 KiB; aes-gcm uses the
  ARMv8 AES/PMULL instructions. ChaCha20-Poly1305 reaches about 1.08 GB/s. AEGIS-128L (libaegis C) is the
  fastest at about 16.9 GB/s at 16 KiB.
- **Hash:** SHA-256 reaches about 2.7 GB/s (SHA-2 instructions). SHA-512 reaches about 1.67 GB/s, which suggests
  it uses the SHA-512 instructions. SHA3-256 reaches about 1.0 GB/s.
- **KEM:** ML-KEM-768 runs keygen, encap and decap in 26 / 26 / 35 µs. X25519 decap takes 22 µs.
  P-256 ECDH decap takes 170 µs, P-384 420 µs and X448 232 µs. The MLKEM768-X25519 hybrid takes about
  56 µs to encap or decap; the P-curve hybrids are dominated by the ECDH part.
- **Signatures:** Ed25519 sign and verify take 8.5 / 19.4 µs, and batch verify takes 9.5 µs per signature
  (about 2× faster than single verify). ML-DSA-44/65/87 verify take 36 / 51 / 75 µs and sign take
  274 / 464 / 507 µs (hedged). ECDSA P-256 sign and verify take 41 / 187 µs.

### Anomalies

- **P-384 slower than P-521:** P-384 is slower at ECDSA verify (460 vs 385 µs) and at ECDH decap
  (420 vs 367 µs), in both runs. The RustCrypto crates use different field implementations, so this looks like
  a property of the crates.
- **P-521 sig keygen vs kem keygen:** about 15% slower in sig, reproducibly (see above).
- **ML-DSA-87 sign close to ML-DSA-65:** they differ by only about 9%, in both runs. Hedged signing has
  rejection-sampling variance.
- **AEGIS X2/X4 variants:** these are not faster than AEGIS-128L. NEON is 128-bit, so the variants gain no
  parallelism, and X4 pays a large fixed cost at 64 B (164 ns vs 34 ns). This is expected.
- **AEGIS-256 decrypt slower than encrypt:** about 7.6 GB/s versus 9.8 GB/s at 16 KiB, in both runs.
- **ChaCha20-Poly1305 at 64 B:** encrypt takes 381 ns versus 299 ns for decrypt, in both runs.
- **HKDF-SHA384:** it takes 675 ns, about 2.9× HKDF-SHA256 (230 ns), which is more than the raw hash ratio.
