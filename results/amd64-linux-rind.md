# amd64-linux / rind (EMULATED)

Status: benchmarked. Full run 2026-12-07 19:20:05Z to 19:22:13Z (UTC), `--time-ms 500 --samples 3`
(SPEC defaults), under `scripts/bench-lock.sh`. Output: `results/amd64-linux-rind.jsonl`, 77 records
(77 expected), all `"emulated": true`, no notes, no zero or absurd values.

**Every number here is from an x86_64 binary translated by Rosetta on an Apple M4 Pro. Results
show how Rosetta-translated x86_64 code performs, not how a real x86_64 CPU performs, and use a reduced
x86 feature set (no AVX/AVX2/BMI2/ADX/SHA-NI; see below).** Records carry `"emulated": true`.

## Build

- Image `cpt-native:amd64` from `docker/native/Dockerfile`, `docker build --platform linux/amd64`
  (default build args: `FEATURES=rustcrypto,aws-lc-rs,rind`, empty `RUSTFLAGS`). The same image
  serves the amd64 rustcrypto and aws-lc-rs combos; this combo runs it with `--backend rind`.
- The binary is a genuine x86_64 Linux ELF (`e_machine` 0x3e). It was compiled inside the amd64
  container (rustc itself ran under Rosetta), for target `x86_64-unknown-linux-gnu`, `release` profile.
- Toolchain: rustc 1.98.1 (48a229cea 2026-09-01), image `rust:1.98.1-bookworm`; runtime image
  `debian:bookworm-slim` (Debian 12.15, glibc 2.36).
- RUSTFLAGS: none, so baseline x86-64 target features (SSE2 only at compile time). All higher
  features are detected at runtime.
- Crate: rind 0.5.0 (crates.io, checksum dc8cb87a…), default features `ml-dsa`, `slh-dsa`; native `rind::` API.

## Runtime / emulation

- Host: Apple M4 Pro, macOS 26.7.3. The Docker engine is **OrbStack** (Docker 29.8.2, Linux kernel
  7.2.12-orbstack, aarch64 VM). It is not Docker Desktop.
- The amd64 container runs under **Rosetta** (Rosetta for Linux), not QEMU: `/proc/cpuinfo` model
  name is `VirtualApple @ 2.50GHz`.
- Raw `cpuid` inside the container: leaf1 ecx=6ed8320f edx=0f8b8b15; leaf7 ebx=00000108
  (bmi1, bmi2), ecx=edx=0. OSXSAVE is set but the AVX bit is clear.
- Features detected at runtime (std `is_x86_feature_detected!`, which rind's detector matches):
  aes, pclmulqdq, popcnt, ssse3, sse4.1, movbe. Absent: avx, avx2, avx512*, vaes, vpclmulqdq, sha,
  adx. bmi1/bmi2 are in cpuid but std (and rind) treat them as unavailable without AVX, so they
  count as absent.
- `cpt info` reports cpu features `aes pclmulqdq` (it only probes aes, pclmulqdq, sha, avx, avx2,
  bmi2, adx, avx512f, vaes, vpclmulqdq). rind reports `AES hardware: true`.

## rind backend selection

- Compile time: rind's `build.rs` sets `rind_backend="x86_64"` (the assembly backend, s2n-bignum /
  BoringSSL / OpenSSL-derived x86_64 asm) because the target is little-endian x86_64 with sse2. It
  is **not** the portable backend.
- Runtime dispatch, given the features above. This is inferred from rind's dispatch code, not
  instrumented. Big-number and curve arithmetic uses the s2n-bignum `_alt` (no MULX/ADX) variants.
  AES-GCM uses AES-NI + PCLMULQDQ without the AVX/VAES paths. The AVX2 multi-way paths (4x Keccak
  for ML-KEM/ML-DSA, AVX2 ChaCha20, Ed25519 MSM) are unavailable, so their SSSE3/scalar fallbacks
  run. SHA-2 uses the non-SHA-NI, non-AVX code. A real modern x86_64 CPU would take faster paths in
  all of these cases.

## Verify (`cpt verify --backend rind`, in the amd64 container)

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 53 | 0 | 37 |
| sig | 74 | 0 | 12 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 13 | 0 | 15 |
| **total** | **214** | **0** | **96** |

All 96 skips are N/A that `cpt list` declares. Of the passes, 15 skipped some sub-checks: the ML-DSA
`sign-det` checks, because rind has no deterministic ML-DSA signing API. Counts are identical to
`cpt-native:arm64` (aarch64-linux).

## N/A (not measured)

- X448 (kem), Ed448 (sig): rind has no X448/Ed448.
- MLKEM768-P256, MLKEM768-X25519, MLKEM1024-P384 hybrids: they need SHAKE256 (PRG), which rind does
  not expose. rind's native X-Wing is not used because SPEC.md requires the generic hybrid construction.
- AEGIS-128L/256/128X2/128X4/256X2/256X4: rind has no AEGIS.
- SHAKE128/SHAKE256 (kdf): no public SHAKE/XOF API.
- batch-verify (all sig algs): rind has no batch verification API.

Measured: kem X25519, P-256, P-384, P-521, ML-KEM-768, ML-KEM-1024 (keygen/encap/decap); sig
Ed25519, P-256, P-384, P-521, ML-DSA-44/65/87 (keygen/sign/verify); aead AES-128-GCM, AES-256-GCM,
ChaCha20-Poly1305 (encrypt/decrypt × 64/1024/16384 B); hash SHA-256/384/512, SHA3-256/384/512 (× 3
sizes); kdf HKDF-SHA256/384. **Expected: 77 records.**

## How to run

`runners/amd64-linux-rind/run-bench.sh` runs `scripts/bench-lock.sh docker run --rm --platform linux/amd64
-v results:/work/out cpt-native:amd64 bench --backend rind --target amd64-linux --runtime "docker linux/amd64
(emulated)" --emulated --time-ms 500 --samples 3 --out /work/out/amd64-linux-rind.jsonl` and overwrites
the output file. It builds nothing. Smoke test (`--time-ms 20 --samples 1 --category hash`, output to
/tmp) gave 18 records, and `cpt report` accepted them.

## Caveats

- Emulated. Absolute numbers combine Rosetta's translation overhead with the missing AVX/BMI2/ADX/
  SHA-NI fast paths. Do not compare them with native x86_64 results, or treat them as such.
  Relative ordering within rind, and against other amd64 libraries in the same image, is more
  meaningful, but even that is skewed, because each library loses different fast paths without AVX2/ADX.
- rind's DIT toggling only applies on aarch64. It is irrelevant here.
- AEAD API is in-place only: seal/open copy input into the output buffer first (included in timing).

## Results summary (phase B)

The ratios below are amd64-under-Rosetta ns/op divided by native `aarch64-linux-rind` ns/op, on the
same M4 Pro.

- **Public-key work is about 2-3x slower than native aarch64.** X25519, Ed25519 and P-256: 1.7-2.3x.
  P-384: about 2x. P-521: 2.4-2.8x. On this emulated target rind is still the fastest or tied for
  fastest of the amd64 libraries on every curve op. aws-lc-rs is close (within about 10%) on
  X25519/P-256, and rind is clearly ahead on P-384/P-521 sign and verify. Example: P-256 verify
  47.6 µs, against 55.8 µs for aws-lc-rs, 64.4 µs for OpenSSL 3.5 and 258 µs for RustCrypto.
- **The post-quantum algorithms lose the most: 2.5-4.3x.** This is consistent with the missing AVX2
  (no 4-way Keccak, no AVX2 NTT) under Rosetta. Examples: ML-KEM-768 encap 16.3 µs, decap 17.2 µs;
  ML-DSA-65 sign 177 µs, verify 18.4 µs.
- **SHA-256 is 3.2-6.4x slower than native** (34.7 µs for 16 KiB, about 470 MB/s). There is no
  SHA-NI under Rosetta, while aarch64 uses the SHA-2 instructions. Every amd64 library lands on the
  same number (about 34.7 µs), so the limit is Rosetta and the base ISA, not rind. SHA-384/512:
  about 2.2-2.3x. SHA-3: only 1.07-1.15x, because both sides run scalar Keccak for single-stream
  SHA-3 and Rosetta translates it well.
- **AES-GCM is faster than native aarch64 rind at 64 B (0.67-0.79x) and 1.15-1.9x slower for longer
  messages.** The small-message advantage is not real x86 speed. The aarch64 build toggles DIT on
  every call (about 45-60 ns, see `aarch64-linux-rind.md`), and that cost does not exist on x86_64.
  Throughput at 16 KiB: AES-128-GCM about 5.9 GB/s, AES-256-GCM about 4.6 GB/s, ChaCha20-Poly1305
  about 1.5 GB/s. These are well ahead of aws-lc-rs and OpenSSL in the same container (about
  4.4-4.9 µs against rind's 2.8-3.6 µs for 16 KiB AES-GCM), probably because the libraries pick
  different non-AVX code paths.
- HKDF follows SHA-2: HKDF-SHA256 is 3.4x slower than native, HKDF-SHA384 1.8x.

### Anomalies and like-for-like caveats

- **Cached expanded keys (also on aarch64).** rind's ML-DSA verify and sign, and its ML-KEM-1024
  encap, use cached expansions held in the reused key objects. A `PublicKey`/`VerifyingKey` caches
  ExpandA and t1·2^d in the NTT domain after its second verify. `KeyPair` holds A, s1, s2 and t0
  expanded. The ML-KEM-1024 `EncapsulationKey` caches H(ek) and the decoded matrix form. See
  `results/aarch64-linux-rind.md` for the source analysis and cold/warm probe. Here, that shows up as:
  - ML-DSA verify is about 2.5-4.6x faster than aws-lc-rs/OpenSSL/RustCrypto (ML-DSA-65:
    18.4 µs against 70.7 µs for aws-lc-rs).
  - ML-KEM-1024 encap (14.0 µs) is faster than ML-KEM-768 encap (16.3 µs).
  These are "amortised key-reuse" numbers and are not comparable with libraries that re-expand on
  every call.
- The ML-KEM-1024 encap ratio to aarch64 (4.27x) and the ML-DSA verify ratios (3.7-4.1x) are the
  largest. They are dominated by matrix-free polynomial arithmetic, which loses the most without AVX2.
- ECDH encap = ephemeral keygen + DH, so encap > decap is expected.
- Run-to-run variance was not separately characterised. The records carry the mean of 3 samples. Rosetta's
  translation cache is warm after the 100 ms warm-up.

### Rosetta caveats (repeat)

These numbers measure Rosetta 2 (Rosetta for Linux under OrbStack) translating x86_64 code on an Apple
M4 Pro, with a CPU model that has no AVX/AVX2/AVX-512/BMI2/ADX/SHA-NI/VAES. They are not a
proxy for any real x86_64 CPU. On real hardware rind would take its MULX/ADX bignum, AVX2 Keccak/NTT,
SHA-NI and VAES/AVX GCM paths, and both the absolute numbers and the ranking between libraries could
change. Use them for "how fast is rind's x86_64 build under Rosetta on Apple silicon" and, cautiously,
to compare amd64 libraries running in the same emulated container.
