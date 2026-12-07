# amd64-linux / OpenSSL 4.1.1 (EMULATED)

Combo `amd64-linux-openssl-4.1.1`: `cpt --backend openssl` linked against OpenSSL 4.1.1, both
built for x86_64 and run in a `linux/amd64` container on the Apple M4 Pro host. **Emulated**
(`emulated: true`): OrbStack runs x86_64 containers through **Rosetta 2** (not QEMU). Runtime label
`docker linux/amd64 (emulated)`. These numbers measure Rosetta-translated x86_64 code on an Apple
CPU. They are not representative of any real x86_64 machine.

## Build

- Image `cpt-openssl:4.1.1-amd64` (id `sha256:9fbb258baf0c...`, built 2026-12-07 19:13 CET) from
  `docker/openssl/Dockerfile`, `--platform linux/amd64`, `OPENSSL_VERSION=4.1.1`,
  `OPENSSL_SHA256=cb6a1080edd2f71fd0cf785d57df479fe67998aa166151f407cb50e50db8fc62`. The build log
  shows published = actual = pinned sha256. No extra `OPENSSL_CONFIG_OPTS` (upstream defaults, asm on).
  - I rebuilt the image in phase A. The earlier `cpt-openssl:4.1.1-amd64` (`sha256:e1f65add3b33`, kept
    as tag `cpt-openssl:4.1.1-amd64-prev`) predated the current Dockerfile and was built with
    rustc 1.100.1, not the project toolchain 1.98.1. It also passed verify (283/0/32).
- The whole build ran under emulation (Rosetta), so the build itself was x86_64-native; this is
  not a cross-compile.
- OpenSSL: `./Configure --prefix=/opt/openssl --libdir=lib shared no-tests no-docs`, gcc (Debian
  bookworm) `-O3`. `openssl version -a` reports platform `linux-x86_64` and `bn(64,64)`.
- cpt: `cargo build --release --locked --no-default-features --features openssl`,
  `OPENSSL_DIR=/opt/openssl`, target `x86_64-unknown-linux-gnu`. The ELF header has machine 0x3e
  (x86-64). `ldd` shows `/opt/openssl/lib/libcrypto.so.4` and `libssl.so.4` (x86_64), plus
  `/lib64/ld-linux-x86-64.so.2`.
- Toolchain: rustc 1.98.1 (48a229cea 2026-09-01) and cargo 1.98.1 (base `rust:1.98.1-bookworm`, amd64
  variant). Runtime image `debian:bookworm-slim` (amd64).
- Crates: openssl 0.10.82, openssl-sys 0.9.118 (+ direct EVP FFI).
- RUSTFLAGS: only `-C link-arg=-Wl,-rpath,/opt/openssl/lib`. There is no `target-cpu`, so this is a
  generic x86-64 baseline build. OpenSSL's asm dispatches at runtime on `OPENSSL_ia32cap`.

## Emulation / CPU features

- Docker 29.8.2 via OrbStack 2.2.5, Linux 7.2.12-orbstack (aarch64 VM, 12 vCPUs), macOS 26.7.3.
- Translator: **Rosetta**. `/proc/self/maps` inside the container shows `/mnt/rv/[rosetta]` mapped,
  and `/proc/cpuinfo` reports `model name: VirtualApple @ 2.50GHz`.
- `/proc/cpuinfo` flags: `sse sse2 pni ssse3 sse4_1 sse4_2 popcnt aes pclmulqdq movbe fma f16c
  rdrand bmi1 bmi2 cx16 lahf_lm`. There is **no AVX, AVX2, AVX-512, ADX, SHA-NI or VAES**.
- `cpt info` reports cpu features `aes pclmulqdq`.
- `OPENSSL_ia32cap=0x6ed8320f4f8b8f15:0x0000000000000108:0:0:0`. Decoded:
  - CPUID.1:ECX has SSSE3, SSE4.1/4.2, MOVBE, POPCNT, AES-NI, PCLMULQDQ, but AVX (bit 28) and OSXSAVE are clear.
  - CPUID.7:EBX = 0x108, which is BMI1 + BMI2 only. No AVX2, ADX or SHA.
  - Effects on OpenSSL's code paths:
    - AES-GCM uses AES-NI with the SSE/PCLMUL GHASH, not the AVX "stitched" aesni_gcm path.
    - SHA-2 and ChaCha20 use the SSSE3 code.
    - Bignum and EC code has no MULX/ADX paths.
    - ML-KEM and ML-DSA use their non-AVX2 code.

## Verify

`cpt verify --backend openssl` in the amd64 container gave **pass 283, fail 0, skip 32**:

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 94 | 0 | 0 |
| sig | 87 | 0 | 0 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 28 | 0 | 0 |

All 32 skips are AEGIS vectors ("OpenSSL has no AEGIS implementation"), as declared by `cpt list`.
No vector skipped sub-checks. The results are identical to aarch64-linux-openssl-4.1.1.

## N/A

- AEGIS-128L/256/128X2/128X4/256X2/256X4 (encrypt, decrypt): OpenSSL has no AEGIS implementation.
- sig batch-verify (all algorithms): OpenSSL has no batch signature verification API.

Expected records: kem 30 + sig 24 + aead 18 + hash 18 + kdf 6 = **96**.

## How to run

`runners/amd64-linux-openssl-4.1.1/run-bench.sh` uses the SPEC defaults `--time-ms 500 --samples 3`
and the flags `--backend openssl --target amd64-linux --runtime "docker linux/amd64 (emulated)"
--emulated`. It is wrapped in `scripts/bench-lock.sh` on the host and writes
`results/amd64-linux-openssl-4.1.1.jsonl`. It builds nothing and checks that the image is amd64.

The smoke test (`--time-ms 20 --samples 1 --category hash`) produced 18 records in
`/tmp/amd64-linux-openssl-4.1.1/smoke.jsonl`, and `cpt report` accepted the file.

## Caveats

- **Emulated (Rosetta 2).** Translated x86_64 code runs on Apple P/E cores inside a VM. Absolute numbers
  and amd64-vs-aarch64 ratios reflect Rosetta's translation quality, not x86 hardware.
- Rosetta exposes no AVX/AVX2, so OpenSSL takes its SSE-era paths. A real modern x86_64 CPU would use
  AVX2/AVX-512/VAES/ADX paths and be considerably faster on AES-GCM, ChaCha20, SHA, ML-KEM/ML-DSA and
  EC/bignum.
- Cores are not pinned (OrbStack VM scheduling).

<!-- Phase B: timestamp, summary and anomalies to be added after the full run. -->
