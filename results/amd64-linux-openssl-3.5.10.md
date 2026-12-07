# amd64-linux / OpenSSL 3.5.10 (EMULATED)

Status: **complete**. The full run took place 2026-12-07 19:14:31Z to 19:17:10Z (UTC, about 2m40s, under `scripts/bench-lock.sh`, no lock wait). It wrote 96 records to `results/amd64-linux-openssl-3.5.10.jsonl`.

## Build

- Image `cpt-openssl:3.5.10-amd64` (id `sha256:c96c1c8dabe6…`, created 2026-12-07T10:12:54-08:00,
  arch amd64), built from `docker/openssl/Dockerfile` (unmodified) with `--platform linux/amd64
  --build-arg OPENSSL_VERSION=3.5.10
  --build-arg OPENSSL_SHA256=809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03`.
  The whole build (OpenSSL + cargo) ran inside the emulated amd64 container, so the result is a
  genuine x86_64 libcrypto and a genuine x86_64 `cpt`. There is no cross-compilation.
- OpenSSL 3.5.10 (1 Dec 2026) built from the official tarball (sha256 checked) with upstream
  defaults (asm on): `./Configure --prefix=/opt/openssl --libdir=lib shared no-tests no-docs`,
  gcc -O3 -m64 (Debian bookworm), platform `linux-x86_64`, `bn(64,64)`. `ldd cpt` shows
  `/opt/openssl/lib/libcrypto.so.3` (rpath).
- `cpt` built `--no-default-features --features openssl`, release profile, rustc 1.98.1 (48a229cea
  2026-09-01), cargo 1.98.1, target `x86_64-unknown-linux-gnu`. RUSTFLAGS: only
  `-C link-arg=-Wl,-rpath,/opt/openssl/lib`. There is no target-cpu tuning; OpenSSL does runtime
  CPU dispatch.
- Crates: openssl 0.10.82, openssl-sys 0.9.118 (+ direct EVP FFI).
- Runtime image: debian:bookworm-slim (amd64).

## Runtime and emulation

- Host: Apple M4 Pro, macOS. The Docker engine is **OrbStack 2.2.5** (`docker info`: Operating
  System OrbStack, arch aarch64), with `rosetta: true` in its config. The `--platform linux/amd64`
  container runs x86_64 code through **Rosetta 2, not QEMU**. Inside the container, `uname -m` reports
  `x86_64` and `/proc/cpuinfo` reports the model name `VirtualApple @ 2.50GHz`.
- Records are labelled `emulated: true` with the runtime `docker linux/amd64 (emulated)` and target
  `amd64-linux`.
- CPU flags that Rosetta exposes (`/proc/cpuinfo`): sse sse2 ssse3 sse4_1 sse4_2 pni pclmulqdq aes
  popcnt movbe fma f16c rdrand bmi1 bmi2 cx16 lahf_lm. There is **no AVX, AVX2, AVX-512, SHA-NI,
  VAES, VPCLMULQDQ or ADX**.
- `cpt info` CPU features: `aes pclmulqdq`.
- OpenSSL `openssl version -a`:
  `OPENSSL_ia32cap=0x6ed8320f4f8b8f15:0x0000000000000108:0:0:0`. CPUID.1:ECX = 0x6ed8320f, which
  includes AES-NI, PCLMULQDQ, SSSE3, SSE4.1/4.2, MOVBE, FMA, OSXSAVE and RDRAND, but not AVX (bit 28).
  CPUID.7:EBX = 0x108, which is BMI1 and BMI2 only (no AVX2, ADX or SHA).
- Consequences for the OpenSSL code paths:
  - AES-GCM uses AES-NI with PCLMULQDQ GHASH. The AVX-stitched `aesni_gcm` and VAES paths are not
    used.
  - ChaCha20 and Poly1305 use the SSSE3/scalar code, not AVX2.
  - SHA-2 uses the SSSE3/scalar code, not SHA-NI or AVX2.
  - The bignum/EC code has no ADX/MULX-ADX path.

  On top of the Rosetta translation cost, all of this makes the numbers unrepresentative of real
  x86_64 hardware.

## Verify

`cpt verify --backend openssl` (in the amd64 container): **283 pass, 0 fail, 32 skip** (0 passes
skipped sub-checks).

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 94 | 0 | 0 |
| sig | 87 | 0 | 0 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 28 | 0 | 0 |

All 32 skips are AEGIS vectors (N/A: OpenSSL has no AEGIS implementation), as declared by `cpt list`.

## N/A

- AEGIS-128L, AEGIS-256, AEGIS-128X2, AEGIS-128X4, AEGIS-256X2, AEGIS-256X4 (encrypt/decrypt):
  OpenSSL has no AEGIS implementation.
- batch-verify for all signature algorithms: OpenSSL has no batch signature verification API.

The support matrix is identical to the aarch64 OpenSSL 3.5.10 build, so about 96 records are
expected.

## How to run

`runners/amd64-linux-openssl-3.5.10/run-bench.sh` runs `docker run --rm --platform linux/amd64` of
the prebuilt image under `scripts/bench-lock.sh` on the host. Inside the container it runs
`cpt bench --backend openssl --time-ms 500 --samples 3 --target amd64-linux
--runtime "docker linux/amd64 (emulated)" --emulated`. Output goes to
`results/amd64-linux-openssl-3.5.10.jsonl` (overwritten). The env vars `OUT`, `TIME_MS` and
`SAMPLES` override these settings; extra arguments are passed to `cpt bench`. The script builds
nothing.

The smoke test (`OUT=/tmp/amd64-linux-openssl-3.5.10/smoke.jsonl TIME_MS=20 SAMPLES=1 ...
--category hash --warmup-ms 10`) wrote 18 records, and `cpt report` accepted them.

## Caveats

- **Emulated**: x86_64 machine code is translated by Rosetta 2 on an Apple M4 Pro. Absolute numbers
  say nothing about real x86_64 CPUs. They are only useful for showing the cost of running an amd64
  image on Apple silicon, and even then they are distorted by the reduced instruction set
  described above.
- Hybrid KEMs (MLKEM768-P256, MLKEM768-X25519, MLKEM1024-P384) are the generic construction in
  `tool/src/hybrid.rs`, built on OpenSSL's ML-KEM/ECDH/SHA3/SHAKE. They are not an OpenSSL-native
  hybrid.
- ECDSA and ML-DSA signing use the library defaults (random k / hedged).

## Results summary (full run, `--time-ms 500 --samples 3`)

Sanity check: 96 records (kem 30, sig 24, aead 18, hash 18, kdf 6), the count the support matrix
predicts. Every record has `emulated: true`, runtime `docker linux/amd64 (emulated)`, target
`amd64-linux` and library_version 3.5.10. All `ns_per_op` and `iters` values are positive, and none
are absurd.

Compared with the same OpenSSL 3.5.10 running natively in `docker linux/arm64` on the same M4 Pro,
the Rosetta-emulated amd64 build is slower on every row:

- **SHA-256 is the outlier, at about 6.5 to 7.3x slower** (471 MB/s vs 3057 MB/s at 16 KiB). The
  arm64 build uses the ARMv8 SHA-2 instructions. Rosetta exposes no SHA-NI and no AVX/AVX2, so the
  x86 build falls back to OpenSSL's SSSE3 SHA-256 code, and Rosetta then translates that code
  instruction by instruction.
- HKDF-SHA256 is about 2.8x slower, because it is dominated by SHA-256/HMAC.
- AES-GCM is about 2.0 to 2.5x slower (3.7 GB/s for AES-128-GCM at 16 KiB, vs 7.9 GB/s). AES-NI and
  PCLMULQDQ are translated to the ARM crypto instructions. The AVX `aesni_gcm` stitched path is not
  available.
- ChaCha20-Poly1305 is about 2.0x slower, running the SSSE3 code path.
- SHA-384/512 are about 2.1x slower. SHA-3, SHAKE, ML-KEM and ML-DSA (Keccak-heavy) are about 1.3
  to 2.0x slower.
- The public-key code (generic bignum: P-384, P-521, X448, Ed448 sign) is the least affected, at
  1.2 to 1.4x. P-256 is about 1.85x, since both sides use dedicated asm (`ecp_nistz256`), but the
  x86 build has no ADX/MULX path here.
- Ed448 verify is about 1.9x while Ed448 sign is about 1.2x. This is unusual. Only the median is
  recorded, so it has not been confirmed as more than noise. It may be the translated cost of a
  different code mix.

## Anomalies

None in the data itself. The SHA-256 slowdown is explained by the missing SHA extensions under
Rosetta, not by a measurement error.

## Rosetta caveats

- These numbers measure **OpenSSL's x86_64 code as translated by Rosetta 2 on an M4 Pro**. They
  measure no x86 CPU. Do not compare them with real amd64 hardware results.
- Rosetta advertises only up to SSE4.2/AES-NI/PCLMUL/BMI2. OpenSSL's AVX2, AVX-512, VAES and SHA-NI
  paths, which a modern x86 CPU would use, never run here.
- Rosetta's AOT/JIT translation happens before and during warmup. The 100 ms warmup should absorb most
  of the translation cost, but it may not absorb all of it. Only medians are recorded.
- The runtime is the OrbStack Linux VM, not Docker Desktop (the engine reports
  `Operating System: OrbStack`). The arm64 comparison column ran on the same engine.
