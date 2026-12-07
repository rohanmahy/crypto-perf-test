# aarch64-linux / OpenSSL 4.1.1

Combo `aarch64-linux-openssl-4.1.1`: `cpt --backend openssl` linked against OpenSSL 4.1.1, run as a
native linux/arm64 container on the Apple M4 Pro host. **Not emulated** (`emulated: false`).

## Build

- Image `cpt-openssl:4.1.1-arm64` (id `sha256:c62186dde541...`, built 2026-12-07) from
  `docker/openssl/Dockerfile`, `--platform linux/arm64`, `OPENSSL_VERSION=4.1.1`,
  `OPENSSL_SHA256=cb6a1080edd2f71fd0cf785d57df479fe67998aa166151f407cb50e50db8fc62`
  (verified against the published `.sha256`), no extra `OPENSSL_CONFIG_OPTS` (upstream defaults, asm on).
- OpenSSL: `./Configure --prefix=/opt/openssl --libdir=lib shared no-tests no-docs`, gcc (Debian
  bookworm) `-O3`; `openssl version -a`: platform `linux-aarch64`, `bn(64,64)`,
  `OPENSSL_armcap=0x8fd`.
- cpt: `cargo build --release --locked --no-default-features --features openssl`,
  `OPENSSL_DIR=/opt/openssl`, target `aarch64-unknown-linux-gnu`.
- Toolchain: rustc 1.98.1 (48a229cea 2026-09-01), cargo 1.98.1 (base `rust:1.98.1-bookworm`);
  runtime image `debian:bookworm-slim`.
- Crates: openssl 0.10.82, openssl-sys 0.9.118 (+ direct EVP FFI). No openssl-sys patch needed for 4.x.
- RUSTFLAGS: `-C link-arg=-Wl,-rpath,/opt/openssl/lib` only (no `target-cpu`; generic aarch64).
- CPU features detected by `cpt info`: `neon aes pmull sha2 sha3 dit`.
- Runtime: Docker 29.8.2 (OrbStack, Linux 7.2.12-orbstack aarch64 VM, 12 vCPUs), `docker run
  --platform linux/arm64`. Runtime label `docker linux/arm64`.

## Verify

`cpt verify --backend openssl`: **pass 283, fail 0, skip 32** (kem 94/0/0, sig 87/0/0,
aead 31/0/32, hash 43/0/0, kdf 28/0/0). All 32 skips are AEGIS vectors ("OpenSSL has no AEGIS
implementation"), as declared by `cpt list`; no vector skipped sub-checks.

## N/A

- AEGIS-128L/256/128X2/128X4/256X2/256X4 (encrypt, decrypt): OpenSSL has no AEGIS implementation.
- sig batch-verify (all algorithms): OpenSSL has no batch signature verification API.

Expected records: kem 30 + sig 24 + aead 18 + hash 18 + kdf 6 = **96**.

## How to run

`runners/aarch64-linux-openssl-4.1.1/run-bench.sh` (SPEC defaults `--time-ms 500 --samples 3`,
`--target aarch64-linux --runtime "docker linux/arm64"`, wrapped in `scripts/bench-lock.sh`,
writes `results/aarch64-linux-openssl-4.1.1.jsonl`).

## Caveats

- Docker runs in a Linux VM (OrbStack) on macOS: native arm64 execution but with VM scheduling;
  performance cores vs efficiency cores are not pinned.
- Generic aarch64 build; OpenSSL selects its asm paths at runtime from `OPENSSL_armcap`.

## Run

- 2026-12-07 18:30:41Z to 18:33:19Z (about 2.6 min), via `run-bench.sh` under `scripts/bench-lock.sh`,
  `--time-ms 500 --samples 3`. This was the only benchmark running.
- **96 records** written (kem 30, sig 24, aead 18, hash 18, kdf 6), as expected. All have
  `emulated: false`, and no value is zero, negative or absurd.

## Notable results

- **P-384 and P-521 are about 40x / 85x slower than P-256.** P-384 ECDH decap took 411 µs and sign took 426 µs. P-521 decap took 910 µs and sign took 959 µs. P-256 took 30 µs for decap and 11.8 µs for sign. This is consistent across keygen, encap, decap, sign and verify. It matches OpenSSL's design: P-256 has a dedicated `ecp_nistz256` aarch64 assembly path, while P-384 and P-521 fall back to generic BIGNUM code on aarch64. It also makes the MLKEM1024-P384 hybrid slow (encap 821 µs, dominated by P-384).
- ML-KEM-768: keygen 16.7 µs, encap 7.7 µs, decap 12.5 µs. ML-KEM-1024: 25.3, 10.1 and 16.3 µs.
- ML-DSA-44/65/87 sign: 124, 205 and 240 µs; verify: 28, 45 and 72 µs.
- Ed25519: sign 12.7 µs, verify 37.4 µs. Ed448 is about 8x slower for sign and 2.3x slower for verify. X25519 decap took 18.4 µs.
- AES-GCM (ARMv8 AES+PMULL) reaches about 7.9 GB/s at 16 KiB for both AES-128 and AES-256. ChaCha20-Poly1305 reaches about 2.1 GB/s.
- SHA-256 (SHA2 extensions) reaches 3.06 GB/s at 16 KiB, and SHA-384/512 about 1.69 GB/s. SHA3-256 reaches about 1.05 GB/s.
- HKDF-SHA256 took 0.69 µs and HKDF-SHA384 took 1.17 µs. SHAKE128/256 to 32 B took about 0.15 µs.

## Anomalies

- No measurement anomalies. The slow P-384 and P-521 results are a property of the library, not a measurement error.
- The `encap` timings for X25519, P-* and the hybrids include ephemeral keygen plus the shared-secret computation, so encap ≈ keygen + decap, as the numbers show.
