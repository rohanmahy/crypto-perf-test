# aarch64-linux / OpenSSL 3.5.10

Status: complete. Full run 2026-12-07T18:27:33Z – 18:30:11Z (UTC), ~2.6 min, exit 0, sole benchmark running (bench-lock held), `--time-ms 500 --samples 3`.

## Build

- Image `cpt-openssl:3.5.10-arm64` (id `sha256:a6dc3613df0b…`, created 2026-12-07T09:54:42-08:00, arch arm64),
  built from `docker/openssl/Dockerfile` with `--platform linux/arm64 --build-arg OPENSSL_VERSION=3.5.10
  --build-arg OPENSSL_SHA256=809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03`.
- OpenSSL 3.5.10 (1 Dec 2026) built from the official tarball (sha256 checked), upstream defaults
  (asm on): `./Configure --prefix=/opt/openssl --libdir=lib shared no-tests no-docs`, gcc -O3
  (Debian bookworm), platform `linux-aarch64`, `bn(64,64)`. Shared libcrypto.so.3 linked via rpath.
- `cpt` built `--no-default-features --features openssl`, release profile, rustc 1.98.1 (48a229cea
  2026-09-01), cargo 1.98.1, target `aarch64-unknown-linux-gnu`. RUSTFLAGS: only
  `-C link-arg=-Wl,-rpath,/opt/openssl/lib` (no target-cpu tuning; OpenSSL does runtime CPU dispatch).
- Crates: openssl 0.10.82, openssl-sys 0.9.118 (+ direct EVP FFI).
- Runtime image: debian:bookworm-slim.

## Runtime

- Host: Apple M4 Pro, macOS, Docker Desktop; container `--platform linux/arm64` — **native, not
  emulated** (`emulated: false`). Runtime label `docker linux/arm64`.
- CPU features detected by `cpt info`: `neon aes pmull sha2 sha3 dit`.
- OpenSSL `OPENSSL_armcap=0x8fd` (as reported by `openssl version -a`).

## Verify

`cpt verify --backend openssl`: **283 pass, 0 fail, 32 skip** (0 passes skipped sub-checks).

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

Everything else is measured: 96 records expected (kem 30, sig 24, aead 18, hash 18, kdf 6).

## How to run

`runners/aarch64-linux-openssl-3.5.10/run-bench.sh` — `docker run` of the prebuilt image under
`scripts/bench-lock.sh` on the host; `cpt bench --backend openssl --time-ms 500 --samples 3
--target aarch64-linux --runtime "docker linux/arm64"`; output `results/aarch64-linux-openssl-3.5.10.jsonl`
(overwritten). Smoke test (`--time-ms 20 --samples 1 --category hash`) produced 18 records and
`cpt report` accepted them.

## Caveats

- Hybrid KEMs (MLKEM768-P256, MLKEM768-X25519, MLKEM1024-P384) are the generic construction in
  `tool/src/hybrid.rs` on top of OpenSSL's ML-KEM/ECDH/SHA3/SHAKE, not an OpenSSL-native hybrid.
- ECDSA and ML-DSA signing use the library defaults (random k / hedged).
- Docker Desktop runs a Linux VM; timings include no virtualisation of the instruction stream, but
  scheduling noise from the VM is possible. Compare relatively.

## Results summary

96/96 expected records, all `emulated: false`; ns/op ranges from 42 ns (SHA-256 64 B) to 1.91 ms
(P-521 ECDH encap); min iteration count per sample 795, so no sample is timer-limited.

- Symmetric is fast, using ARMv8 crypto extensions: AES-GCM ~7.9 GB/s at 16 KiB (128 and 256 almost the same),
  ChaCha20-Poly1305 ~2.1 GB/s, SHA-256 ~3.0 GB/s (SHA2 instructions), SHA-512/384 ~1.7 GB/s,
  SHA3-256 ~1.06 GB/s.
- P-256 is fast (sign 11.9 µs, verify 34 µs, ECDH decap 32.8 µs; dedicated `ecp_nistz256` asm).
  P-384 and P-521 are **30–60x slower** (P-384 sign 421 µs, P-521 sign 999 µs, P-521 encap 1.91 ms):
  OpenSSL 3.5 has no optimised aarch64 implementation for these curves and falls back to the
  generic BIGNUM EC code. This is a real library characteristic, not a harness artefact. It also
  dominates MLKEM1024-P384 (encap 813 µs vs 10 µs for ML-KEM-1024 alone).
- X25519: keygen 13 µs, decap 18.5 µs, encap 31 µs (= ephemeral keygen + DH). X448/Ed448 ~6–8x X25519/Ed25519.
- ML-KEM-768: keygen 17.1 / encap 7.8 / decap 12.6 µs; ML-KEM-1024: 25.7 / 10.1 / 16.4 µs.
  Hybrids MLKEM768-X25519 39 µs encap / 32 µs decap; MLKEM768-P256 49 / 46 µs.
- ML-DSA-44/65/87 sign 305 / 512 / 605 µs (hedged, so rejection-sampling iterations vary), verify
  59 / 91 / 141 µs. ML-DSA signing is relatively slow compared with its verify (~5x) and with Ed25519/P-256.
- HKDF derive is ~1 µs (HKDF-SHA256) to 1.4 µs (HKDF-SHA384) for 32 bytes of output. That is high compared with a raw hash
  (~42 ns per SHA-256 block) because of the EVP_KDF derive-call setup overhead in OpenSSL's provider path.
  SHAKE derive with 32 B output takes ~155 ns.

## Anomalies

None that indicate a problem. Ones worth noting when comparing:
- SHA-384/SHA-512 at 64 B (81 ns) are about twice as slow as SHA-256 (42 ns), although the M4 has SHA-512
  instructions (`sha3` feature). Throughput at 16 KiB is 1.7 GB/s vs 3.06 GB/s for SHA-256.
- SHA3-256/384/512 at 64 B are identical (~150 ns), as expected, because each is a single Keccak permutation.
- The P-384/P-521 slowness above should be expected to differ sharply from libraries with dedicated
  P-384 code (aws-lc-rs, possibly rind).
