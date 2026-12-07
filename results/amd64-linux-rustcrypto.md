# amd64-linux-rustcrypto

**EMULATED.** x86_64 Linux binary run in Docker `--platform linux/amd64` on an Apple M4 Pro
(macOS). Docker engine is OrbStack (server 29.8.2, kernel 7.2.12-orbstack); x86_64 translation is
done by **Rosetta 2** (Linux Rosetta), not QEMU. Numbers reflect Rosetta-translated x86 code
running on Apple silicon, not any real x86 CPU. Records carry `"emulated": true` and runtime
`docker linux/amd64 (emulated)`.

## Build

- Image `cpt-native:amd64` (id `sha256:3efb8dce574e...`), built 2026-12-07 with
  `docker build --platform linux/amd64 -f docker/native/Dockerfile -t cpt-native:amd64 .`
  (unmodified shared Dockerfile; build stage itself also ran under Rosetta).
- Binary: `x86_64-unknown-linux-gnu`, release profile, `cargo build --release --locked
  --no-default-features --features rustcrypto,aws-lc-rs,rind`; benchmarks use `--backend rustcrypto`.
- Toolchain: rustc 1.98.1 (48a229cea 2026-09-01), base `rust:1.98.1-bookworm`; runtime
  `debian:bookworm-slim` (Debian 12.15, glibc 2.36).
- RUSTFLAGS: empty (no `target-cpu`, so baseline x86-64 codegen; crates use runtime CPU detection).
- Crates (from `cpt info`): aes-gcm 0.11.1, chacha20poly1305 0.11.0, sha2 0.11.3, sha3 0.12.0,
  shake 0.1.0, hkdf 0.13.0, p256/p384/p521 0.14.0, ml-kem 0.3.4, ml-dsa 0.1.2,
  ed448-goldilocks 0.14.0-pre.15, x448 0.14.0-pre.12, x25519-dalek 3.0.0, ed25519-dalek 3.0.0,
  aegis 0.9.22 (bundled libaegis C). RNG: getrandom SysRng. ECDSA: RFC 6979 + added randomness;
  ML-DSA: hedged.

## CPU features

- `/proc/cpuinfo` model name: `VirtualApple @ 2.50GHz`.
- `cpt info` detected (of aes, pclmulqdq, sha, avx, avx2, bmi2, adx, avx512f, vaes, vpclmulqdq):
  **aes pclmulqdq** only.
- Absent: SHA-NI, AVX, AVX2, AVX-512, VAES, VPCLMULQDQ, ADX. (`/proc/cpuinfo` lists bmi1/bmi2/fma/
  f16c/movbe, but std's `is_x86_feature_detected!("bmi2")` returns false here; cause not investigated,
  presumably a CPUID/XSAVE inconsistency in Rosetta.) Rosetta 2 does not translate AVX/AVX2 by default.
- Consequence: AES-GCM uses AES-NI + PCLMULQDQ paths; SHA-256 has no SHA-NI (software); anything
  with AVX2 backends (e.g. ChaCha20, Keccak, ML-KEM/ML-DSA SIMD paths, curve25519 AVX2 backend) falls
  back to portable/SSE2 code.

## Verify

`docker run --rm --platform linux/amd64 cpt-native:amd64 verify --backend rustcrypto`:
pass 316, fail 0, skip 0 (kem 94, sig 88, aead 63, hash 43, kdf 28).

## N/A (from `cpt list`)

83 alg/op combinations supported; 7 N/A, all batch-verify:
- Ed448 batch-verify: ed448-goldilocks has no batch verification API
- P-256 / P-384 / P-521 batch-verify: p256/p384/p521 ecdsa crates have no batch verification API
- ML-DSA-44 / -65 / -87 batch-verify: ml-dsa crate has no batch verification API

## Running

`runners/amd64-linux-rustcrypto/run-bench.sh` (wraps `docker run` in `scripts/bench-lock.sh`;
`--time-ms 500 --samples 3`, `--target amd64-linux --runtime "docker linux/amd64 (emulated)"
--emulated`) writes `results/amd64-linux-rustcrypto.jsonl`. Expected records: 133
(kem 30, sig 25, aead 54, hash 18, kdf 6).

## Caveats

- Emulated (Rosetta): absolute numbers are not representative of native x86_64 hardware, and the
  relative ranking between algorithms is distorted by which ISA extensions Rosetta exposes (no AVX*)
  and how well individual instruction sequences translate.
- Single-threaded, runs under the global bench lock; Docker/OrbStack VM overhead applies.

## Run

- Full run 2026-12-07, started 19:08:25 UTC (lock queueing included) and finished 19:12:05 UTC, using
  `runners/amd64-linux-rustcrypto/run-bench.sh` (500 ms × 3 samples, median). Image
  `cpt-native:amd64` sha256:3efb8dce574e; nothing was rebuilt.
- Sanity check: 133 records (kem 30, sig 25, aead 54, hash 18, kdf 6), as expected. All records
  have `emulated: true`, target `amd64-linux`, runtime `docker linux/amd64 (emulated)`, and positive
  ns/op and iteration counts. Only one note: Ed25519 batch-verify is reported "batch of 64, per signature".

## Summary of results

The figures below are slowdowns relative to `aarch64-linux-rustcrypto` (native arm64 Docker, same
host and crate versions).

- **Public-key operations run 1.2–2.0× slower than native.** ML-DSA is about 1.2–1.4×. ECC,
  X25519/X448, Ed25519/Ed448 and the hybrid KEMs are about 1.3–1.8×. ML-KEM is about 1.9–2.0×.
  Examples: X25519 keygen 13.2 µs; P-256 sign/verify 68/258 µs; ML-KEM-768 encap/decap 48/67 µs;
  ML-DSA-65 sign/verify 563/65 µs. These are portable 64-bit integer code paths, which Rosetta
  translates well.
- **Hash/XOF:** SHA-512/384 run 2.5× slower (≈700 MB/s at 16 KiB), and SHA-3/SHAKE about 1.9×.
  **SHA-256 is 8.2× slower** (≈353 MB/s): no SHA-NI is exposed, so sha2 falls back to software,
  whereas native arm64 uses the SHA2 extensions. HKDF-SHA256 is 6.8× slower for the same reason.
- **AES-GCM is ~9× slower** (≈568 MB/s at 16 KiB). AES-NI and PCLMULQDQ are detected and used, but
  Rosetta has to translate each AES-NI/PCLMUL instruction into ARMv8 AES/PMULL sequences. It cannot
  match native ARMv8 AES code, which is also wider and interleaved.
- **ChaCha20-Poly1305 is only 1.3–1.4× slower** (≈825 MB/s at 16 KiB). Here it beats AES-GCM, which
  reverses the native ordering, because the code is SSE2 and Rosetta maps it well.
- **AEGIS (bundled libaegis C) is 45–73× slower**, the biggest anomaly: 34–338 MB/s for
  AEGIS-128L and 7–175 MB/s for the X2/X4 variants. This is not investigated in detail. AEGIS is almost entirely AES-round instructions (`aesenc` plus SSE loads/xors), so it is the most exposed to Rosetta's per-instruction AES-NI translation cost. It may also be taking libaegis's software fallback. The X2/X4 variants
  have no AVX2/VAES/AVX-512 available, so they run 2/4 128-bit lanes serially and are no faster than
  the 1× variants (often slower at small sizes).

## Anomalies / Rosetta caveats

- Every number here measures Rosetta 2 translating x86_64 to Apple M4 Pro. It is not an x86 CPU
  measurement. Integer-heavy code lands at about 1.5–2× native arm64. Code built on x86 crypto
  extensions (AES-NI, PCLMULQDQ) is penalised much more heavily, and SHA-NI, AVX2 and
  AVX-512 paths are not exercised at all. On real x86 hardware with AVX2/VAES/SHA-NI, AEGIS, AES-GCM
  and SHA-256 would rank very differently. Do not use these numbers to compare x86 against arm, or to
  rank AES-based AEADs on x86.
- P-521 sign (501 µs) and verify (523 µs) take nearly the same time, while P-256/P-384 verify is
  ~4× sign. The native arm64 run has the same pattern (the slowdown ratio is 1.5× for both), so this
  comes from the p521 crate, not from emulation.
- ChaCha20-Poly1305 and AES-GCM swap places relative to native. That is an emulation artifact (see above).
