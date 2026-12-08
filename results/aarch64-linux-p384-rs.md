# aarch64-linux-p384-rs

Library **p384-rs 0.1.0** (https://github.com/rohanmahy/p384-rs, git rev `eca0be429d59900c79ce9fb17e6b4ffa6ba857b4`, `library_version` = `0.1.0 (eca0be4)`), features `hazmat`, `std` (not `portable`), on target **aarch64-linux**, runtime `docker linux/arm64`, not emulated.

Status: **prepared (phase A), full benchmark not yet run.** `runners/aarch64-linux-p384-rs/run-bench.sh` (SPEC defaults `--time-ms 500 --samples 3`, writes `results/aarch64-linux-p384-rs.jsonl`, wrapped in `scripts/bench-lock.sh`, builds nothing). Expected **6 records**: KEM `P-384` (keygen/encap/decap), sig `P-384` ECDSA-SHA384 (keygen/sign/verify).

## Build

```sh
docker build --platform linux/arm64 -f docker/small/Dockerfile -t cpt-small:arm64 .
```
Image `cpt-small:arm64` (sha256:d88eba5bbf71..., built 2026-12-08) from `docker/small/Dockerfile`:
`rust:1.98.1-bookworm`, `cargo build --release --locked --no-default-features --features
p384-rs,ed448-rs` (one binary with both backends; `--backend` selects), release profile opt-level=3,
thin LTO, codegen-units=1, RUSTFLAGS empty. Runtime image `debian:bookworm-slim`.

Field backend: `aarch64-asm` (inline assembly).

`cpt info`: target `aarch64-unknown-linux-gnu`; cpu features: neon aes pmull sha2 sha3 dit.

## Run

`docker run --rm --platform linux/arm64 -v <outdir>:/work/out cpt-small:arm64 bench --backend p384-rs --time-ms 500 --samples 3 --target aarch64-linux --runtime "docker linux/arm64"` under `scripts/bench-lock.sh` on the host. Not emulated (OrbStack, native arm64 VM on Apple M4 Pro).

Smoke test 2026-12-08 (`OUT=/tmp/cpt-small/smoke/aarch64-linux-p384-rs.jsonl TIME_MS=20 SAMPLES=1`, through the lock): 6 records, accepted by `cpt report`.

## Verify

`cpt verify --backend p384-rs` on this target (2026-12-08): **pass 16, fail 0, skip 283**. Every skip is an explicit N/A declaration for an algorithm this library does not implement (0 other skips).

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 7 | 0 | 78 |
| sig | 9 | 0 | 71 |
| aead | 0 | 0 | 63 |
| hash | 0 | 0 | 43 |
| kdf | 0 | 0 | 28 |
| **total** | **16** | **0** | **283** |

P-384 ECDH: 6 Wycheproof vectors (sk->pk, decap, import-pk) + round trip; ECDSA P-384: 8 Wycheproof vectors (verify, valid and invalid) + round trip (verify, wrong message, tampered signature).

## Semantics (like-for-like with the other libraries)

- KEM `P-384` = raw-DH nominal-group KEM (SPEC.md). keygen = 48 bytes from getrandom as the scalar
  (rejected and redrawn if 0 or >= n, probability ~2^-190) + `hazmat::mul_base`; encap = ephemeral
  keygen + `hazmat::ecdh(esk, pk)`; decap = `hazmat::ecdh(sk, ct)`. ct = 97-byte SEC1 uncompressed
  point, ss = 48-byte x-coordinate. The crate's RFC 9180 DHKEM (`kem::*`, adds HKDF) is not used.
- The crate has no parsed-point type for ECDH: `public()` validates the peer key once (outside the
  timed loop), but `hazmat::ecdh` decodes and validates the 97-byte point again on every encap /
  decap (cheap next to the scalar multiplication; other backends also parse ct in decap).
- ECDSA keygen = `ecdsa::keygen` with 64 getrandom bytes (FIPS 186-5 "extra random bits" reduction
  + one base-point multiplication). sign = cached `ecdsa::SigningKey::sign` with 64 fresh getrandom
  bytes for the nonce (no RFC 6979; RustCrypto uses RFC 6979 + extra entropy, rind a random
  nonce). verify = cached `ecdsa::VerifyingKey::verify`. Signatures are r||s natively.
- The `SigningKey` is built lazily on the first `sign` (the untimed setup call), because
  `SigningKey::from_bytes` re-derives Q *and* precomputes the verification tables (~95 µs on
  M4 Pro), which would triple keygen and is not what `ecdsa::keygen` does.
- Randomness: getrandom (OS) inside every timed keygen / sign / encap, like RustCrypto.

**Caching caveat (same issue as Rind's ML-DSA).** p384-rs's `VerifyingKey` is not just a decoded
point: it precomputes wNAF tables of odd multiples of Q and 2^192·Q (~6 KiB, ~68 µs on M4 Pro), and
verify then uses a 4-term interleaved multi-scalar multiplication. Other backends' parsed public keys
hold only the point. The benchmarked verify (cached) is therefore ~1.7x faster than the one-shot
`ecdsa::verify(&pk_bytes, ..)` (which uses an uncached w=5 Jacobian table for Q). Breakeven for the
precomputation is ~2 verifications per key. Sign is unaffected (one-shot ≈ cached).

## N/A

- Everything except P-384: "p384-rs implements only P-384 (ECDSA-SHA384 and ECDH)".
- Hybrids (incl. MLKEM1024-P384): no ML-KEM in p384-rs; SPEC.md forbids mixing libraries.
- P-384 batch-verify: no batch API.
- AEAD / hash / KDF: P-384-only library (its SHA-384/HMAC/HKDF are internal; `hazmat::sha384` exists but is out of scope).

## Caveats

- Secret-dependent operations constant time per the crate docs (fixed-window recoding, masked table lookups, constant-time field arithmetic on all three backends); verify is variable time (public data).
- Randomness is drawn with getrandom inside the timed region (keygen, sign, encap); on Linux this is the `getrandom` syscall, on WASI `random_get`, in the browser `crypto.getRandomValues`.

## One-shot vs cached keys (extra, not in the JSONL)

`cpt-oneshot` (`tool/examples/oneshot.rs`, same harness as `cpt bench`), `--time-ms 300 --samples 3`, 2026-12-08, **measured on a loaded machine** (load average ~8, other apps busy): indicative only.

| operation | time |
|---|---:|
| ecdsa::keygen (+getrandom 64 B) | 27.9 µs |
| SigningKey::from_bytes (setup) | 97.2 µs |
| VerifyingKey::from_bytes (setup) | 68.0 µs |
| sign one-shot ecdsa::sign(&sk_bytes) (+getrandom) | 32.5 µs |
| sign cached SigningKey::sign (+getrandom) [benchmarked] | 32.0 µs |
| verify one-shot ecdsa::verify(&pk_bytes) | 98.2 µs |
| verify cached VerifyingKey::verify [benchmarked] | 56.8 µs |
| sign one-shot / cached | 1.02x |
| verify one-shot / cached | 1.73x |
