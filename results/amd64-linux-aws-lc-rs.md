# amd64-linux / aws-lc-rs (EMULATED)

Status: complete. Full benchmark run 2026-12-07 19:12:13Z to 19:14:21Z (UTC), SPEC defaults
(`--time-ms 500 --samples 3`, warmup 100 ms), under `scripts/bench-lock.sh`, exit 0, 77 records.

## Build

- Image `cpt-native:amd64`, built from `docker/native/Dockerfile` unchanged, with
  `docker build --platform linux/amd64 -f docker/native/Dockerfile -t cpt-native:amd64 .`
  (default `FEATURES=rustcrypto,aws-lc-rs,rind`; the same image serves the amd64 rustcrypto and rind combos).
  Compiled inside the amd64 container (i.e. under emulation), no cross-compilation.
- Binary: genuine x86_64 ELF (`e_machine = 0x3e`), `cpt info` target `x86_64-unknown-linux-gnu`, profile release.
- Toolchain: rustc 1.98.1 (48a229cea 2026-09-01), image `rust:1.98.1-bookworm`; runtime `debian:bookworm-slim`
  (Debian 12.15, glibc 2.36).
- RUSTFLAGS: empty (no `target-cpu`), so the baseline x86-64 target; AWS-LC selects its asm paths at runtime
  from CPUID.
- Crates: aws-lc-rs 1.19.0, aws-lc-sys 0.47.0 (AWS-LC 5.12.0, built by aws-lc-sys with cmake + clang, non-FIPS).
- Backend used: `--backend aws-lc-rs` (native aws-lc-rs API; RNG: AWS-LC internal DRBG; ECDSA random nonce;
  ML-DSA hedged).

## Runtime / emulation

- Host: Apple M4 Pro, macOS 26.7.3. Docker engine: OrbStack 2.2.5 (Docker 29.8.2).
- `docker run --platform linux/amd64`, labelled runtime `docker linux/amd64 (emulated)`, `emulated: true`.
- Emulator: **Rosetta** (OrbStack's Rosetta for Linux). Evidence: `/proc/cpuinfo` in the container
  reports `model name: VirtualApple @ 2.50GHz` (QEMU would report a QEMU CPU model); the OrbStack VM has
  `rosetta` binfmt_misc handlers enabled (a `qemu-x86_64` handler is also registered, but the CPU
  model shows Rosetta is what executes the binary).
- CPU features visible to x86 code (`/proc/cpuinfo` flags): sse sse2 sse3(pni) ssse3 sse4_1 sse4_2 popcnt
  aes pclmulqdq movbe fma f16c rdrand bmi1 bmi2 cx16 lahf_lm. **Not available**: AVX, AVX2, AVX-512, SHA-NI,
  ADX, VAES, VPCLMULQDQ. `cpt info` (std feature detection) reports: `aes pclmulqdq`.
  So AWS-LC runs its AES-NI + PCLMULQDQ (non-AVX) AES-GCM, SSSE3 ChaCha20/Poly1305/SHA-2 paths, and no
  AVX2/ADX-accelerated bignum/P-256 or ML-KEM/ML-DSA code paths.
- 12 vCPUs visible; the benchmark is single-threaded.

## Verify (`cpt verify --backend aws-lc-rs`, in the amd64 container)

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 53 | 0 | 37 |
| sig | 74 | 0 | 12 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 13 | 0 | 15 |
| **total** | **214** | **0** | **96** |

37 of the passes skipped some sub-checks (aws-lc-rs vector-import limits: ML-KEM has no seed import and no
deterministic encapsulation; ML-DSA has no deterministic signing — round-trips and checkable values are
still verified). Every skip is one of the N/A reasons declared by `cpt list` (below).

## N/A (not measured)

- X448 (kem), Ed448 (sig): aws-lc-rs has no X448 / Ed448.
- MLKEM768-P256, MLKEM768-X25519, MLKEM1024-P384 (hybrid kem): aws-lc-rs has no ML-KEM DeriveKeyPair(seed)
  import and no SHAKE256 API, both needed by the draft's seed expansion.
- batch-verify (all sig algs): aws-lc-rs has no batch verification API.
- AEGIS-128L/256/128X2/128X4/256X2/256X4: aws-lc-rs has no AEGIS.
- SHAKE128/SHAKE256 (kdf): aws-lc-rs exposes no SHAKE/XOF API (only via aws-lc-sys FFI).

Expected measurements: 77 (kem 18, sig 21, aead 18, hash 18, kdf 2), confirmed by a short smoke run.

## How to run

`runners/amd64-linux-aws-lc-rs/run-bench.sh` (builds nothing; needs image `cpt-native:amd64`) runs, under
`scripts/bench-lock.sh` on the host:

```sh
docker run --rm --platform linux/amd64 -v "$PWD/results:/out" cpt-native:amd64 bench \
    --backend aws-lc-rs --target amd64-linux --runtime "docker linux/amd64 (emulated)" --emulated \
    --time-ms 500 --samples 3 --out /out/amd64-linux-aws-lc-rs.jsonl
```

## Caveats

- **Emulated**: numbers measure Rosetta-translated x86_64 code on an Apple M4 Pro, not a real x86 CPU. They
  are not representative of any real amd64 machine, and the missing AVX/AVX2/AVX-512/SHA-NI/ADX features mean
  AWS-LC takes slower fallback paths than it would on a modern x86 CPU. Use only for rough comparison
  among the emulated amd64 combos.
- Smoke-run sanity (hash, 20 ms, 1 sample; not results): SHA-256 at 16 KiB ~480 MB/s, SHA-512 ~830 MB/s,
  i.e. far below native arm64 SHA-2 (no SHA-NI under Rosetta).

## Results summary (run 2026-12-07 19:12-19:14 UTC)

Sanity check: 77 records (kem 18, sig 21, aead 18, hash 18, kdf 2), as expected. All have `emulated: true`,
`target: amd64-linux`, `runtime: docker linux/amd64 (emulated)` and `library_version: 1.19.0 (AWS-LC 5.12.0)`.
All `ns_per_op` and `iters` values are positive, and the minimum `iters` is 3372 (P-521 verify). There are no absurd values.

Selected numbers (median ns/op):

| op | amd64 (Rosetta) | vs aarch64-linux aws-lc-rs (native, same machine) |
|---|---:|---:|
| X25519 keygen / decap | 8.6 µs / 29.2 µs | 1.6x / 1.8x slower |
| P-256 ECDSA sign / verify | 16.9 µs / 55.8 µs | 1.7x / 2.0x |
| Ed25519 sign / verify | 8.2 µs / 43.1 µs | 1.4x / 1.5x |
| ML-KEM-768 keygen / encap / decap | 23.5 / 22.8 / 25.9 µs | 3.3-3.6x |
| ML-DSA-65 sign / verify | 264 µs / 71 µs | 4.1x / 3.4x |
| AES-128-GCM enc 16 KiB | 3.74 GB/s | 2.3x |
| ChaCha20-Poly1305 enc 16 KiB | 1.50 GB/s | 1.4x |
| SHA-256 16 KiB | 473 MB/s | 6.4x |
| SHA-512 16 KiB | 824 MB/s | 2.0x |
| SHA3-256 16 KiB | 619 MB/s | 1.6x |
| HKDF-SHA256 (L=32) | 1.48 µs | 4.1x |

Overall, classical ECC, ChaCha20 and SHA-3 run 1.2x to 2x slower than native arm64 aws-lc-rs on the same
M4 Pro. Rosetta translates this scalar or SSSE3 code fairly efficiently.

## Anomalies / notable effects (all explained by emulation, not bugs)

- **SHA-256 is 6-7x slower than native**, and slower than SHA-512 (473 vs 824 MB/s). Rosetta exposes no
  SHA-NI and no AVX, so AWS-LC uses its SSSE3 SHA-256 code. Native arm64 uses the ARMv8 SHA-2 instructions.
  HKDF-SHA256 inherits this (4x) and is slower than HKDF-SHA384 relative to native (2.1x).
- **ML-KEM and ML-DSA are 3-4x slower than native.** On x86_64 the AVX2 backends in AWS-LC
  (mlkem-native/mldsa-native) cannot be used without AVX2, so the portable C code runs. On aarch64 the
  NEON-optimised code runs. On a real AVX2 x86 CPU these would be much faster relative to ECC.
- **AES-GCM is about 2x slower than native at large sizes** (3.7 GB/s). It uses the AES-NI + PCLMULQDQ path
  without AVX: no stitched AVX/VAES GCM kernel. Rosetta maps AES-NI onto the ARM AES instructions.
- P-256 verify (2.0x) degrades more than P-384/P-521 (1.3-1.5x). P-256 has a dedicated nistz256 asm
  implementation on both arches. On x86 without ADX/BMI2-MULX use that is a slower path, while P-384/P-521 are
  generic C on both.

## Rosetta caveats

- These are Rosetta-translated numbers on an Apple M4 Pro. They describe no real x86 CPU: clock, IPC,
  cache and vector behaviour all belong to the M4, and translation overhead varies with each instruction mix.
- The visible feature set (SSE4.2, AES-NI, PCLMULQDQ, BMI1/2, no AVX/AVX2/AVX-512/SHA-NI/ADX) sends AWS-LC
  down fallback paths that a modern x86 server (AVX2/AVX-512, SHA-NI, VAES) would not take. Do not use
  these numbers to compare x86 against arm, or to compare against real x86 numbers. They are only
  meaningful next to the other emulated amd64 combos on this machine, and even there with care: libraries that
  rely more on AVX2 asm lose more under Rosetta.
- The single run (3 samples x 500 ms) happened while other agents were idle or waiting on the bench lock.
  Background activity on the host (OrbStack VM, other agents' non-benchmark work) may add noise.
