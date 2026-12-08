# wasm32-wasi-ed448-rs

Library **ed448-rs 0.1.0** (https://github.com/rohanmahy/ed448-rs, git rev `63c5fe6fe70a8cb43c18901a2f5ee4b8a3881afe`, `library_version` = `0.1.0 (63c5fe6)`), features `hazmat` (not `force-portable`), on target **wasm32-wasi**, runtime `wasmtime 51.0.1 (wasm32-wasip1)`, not emulated.

Status: **prepared (phase A), full benchmark not yet run.** `runners/wasm32-wasi-ed448-rs/run-bench.sh` (SPEC defaults `--time-ms 500 --samples 3`, writes `results/wasm32-wasi-ed448-rs.jsonl`, wrapped in `scripts/bench-lock.sh`, builds nothing). Expected **6 records**: KEM `X448` (keygen/encap/decap), sig `Ed448` pure, empty context (keygen/sign/verify).

## Build

From `tool/`:
```sh
RUSTFLAGS="-C target-feature=+simd128" CARGO_TARGET_DIR=target/wasm32-wasi-ed448-rs \
  cargo build --release --locked --target wasm32-wasip1 --no-default-features --features ed448-rs
```
Module `tool/target/wasm32-wasi-ed448-rs/wasm32-wasip1/release/cpt.wasm` (sha256 `fbd662b6d38ed0e1661918b618007c1940ccab7cb6d65500233c140b608a2a4d`).
rustc 1.98.1 (48a229cea 2026-09-01), cargo 1.98.1; release profile opt-level=3, thin LTO,
codegen-units=1. Target `wasm32-wasip1` (same as the other wasm32-wasi combos).

Field backend: `wasm32-simd128` (the crate's SIMD128 field code; requires the `+simd128` RUSTFLAGS).

`cpt info`: target `wasm32-wasip1`; rustflags `-C target-feature=+simd128`; cpu features: simd128.

## Run

`wasmtime run --dir <outdir>::/out cpt.wasm bench --backend ed448-rs --time-ms 500 --samples 3 --target wasm32-wasi --runtime "wasmtime 51.0.1 (wasm32-wasip1)"` under `scripts/bench-lock.sh`; wasmtime 51.0.1 defaults (Cranelift, opt-level 2, SIMD enabled) on the macOS 26.7.3 host (Apple M4 Pro). Not emulated.

Smoke test 2026-12-08 (`OUT=/tmp/cpt-small/smoke/wasm32-wasi-ed448-rs.jsonl TIME_MS=20 SAMPLES=1`, through the lock): 6 records, accepted by `cpt report`.

## Verify

`cpt verify --backend ed448-rs` on this target (2026-12-08): **pass 21, fail 0, skip 278**. Every skip is an explicit N/A declaration for an algorithm this library does not implement (0 other skips).

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 8 | 0 | 77 |
| sig | 13 | 0 | 67 |
| aead | 0 | 0 | 63 |
| hash | 0 | 0 | 43 |
| kdf | 0 | 0 | 28 |
| **total** | **21** | **0** | **278** |

X448: RFC 7748 alice/bob + 5 Wycheproof vectors (sk->pk, decap, import-pk) + round trip; Ed448: 8 RFC 8032 vectors (verify, sk->pk, deterministic sign == vector, sign->verify) + 4 Wycheproof vectors (verify) + round trip.

## Semantics (like-for-like with the other libraries)

- KEM `X448` = raw-DH nominal-group KEM (SPEC.md). keygen = 56 getrandom bytes as the private key +
  `hazmat::x448_base` (fixed-base comb on edwards448 mapped through the 4-isogeny, faster than a
  ladder); encap = ephemeral keygen + `hazmat::x448(esk, pk)`; decap = `hazmat::x448(sk, ct)`
  (constant-time Montgomery ladder). ct/ss = 56 bytes. An all-zero shared secret is rejected (RFC
  7748 §6.2 check, a 56-byte OR; the crate's DHKEM does the same, raw `hazmat::x448` does not).
  The crate's RFC 9180 DHKEM (`x448_kem::*`, adds HKDF-SHA512) is not used.
- Ed448 keygen = 57 getrandom bytes + `ed448::SigningKey::from_bytes` (SHAKE256 expansion + base-point
  multiplication; identical to the work in `ed448::keygen`). sign = cached `SigningKey::sign`
  (deterministic, RFC 8032), verify = cached `VerifyingKey::verify` (decoded point; cofactored
  check, rejects S >= L and non-canonical encodings).
- Randomness: getrandom (OS) inside every timed keygen / encap (Ed448 sign needs none).

**Caching.** ed448-rs's `VerifyingKey` holds only the decompressed point (comparable with other
libraries' parsed public keys); one-shot `ed448::verify(&pk_bytes, ..)` costs ~1.1x (one extra
decompression). `SigningKey` caches the expanded secret (SHAKE256 output) *and the public key*: the
one-shot `ed448::sign(&sk_bytes, ..)` re-derives both (an extra base-point multiplication) and is
~1.9x slower. The benchmarked sign uses the cached key, which matches how the other backends hold an
expanded Ed448 signing key (e.g. RustCrypto `SigningKey`, OpenSSL `EVP_PKEY`).

## N/A

- Everything except X448 / Ed448: "ed448-rs implements only Ed448 and X448".
- Hybrids: no ML-KEM in ed448-rs; SPEC.md forbids mixing libraries.
- Ed448 batch-verify: no batch API.
- AEAD / hash / KDF: Ed448/X448-only library (SHAKE256 / SHA-512 / HKDF-SHA512 are internal, exposed under `hazmat` for testing; out of scope).

## Caveats

- Secret-dependent operations constant time per the crate docs on 64-bit targets and wasm32 (constant-time ladder / comb, masked lookups); verify is variable time (public data).
- SIMD128 field backend only with `+simd128` (set here, as for the other wasm32 combos). Constant-time on wasm32 relies on engines compiling `i64.mul` / SIMD multiplies to constant-time instructions (crate docs).
- Randomness is drawn with getrandom inside the timed region (keygen, encap); on Linux this is the `getrandom` syscall, on WASI `random_get`, in the browser `crypto.getRandomValues`.

## One-shot vs cached keys (extra, not in the JSONL)

`examples/oneshot.wasm` (`tool/examples/oneshot.rs`, same harness as `cpt bench`), `--time-ms 300 --samples 3`, 2026-12-08, **measured on a loaded machine** (load average ~8, other apps busy): indicative only.

| operation | time |
|---|---:|
| SigningKey::from_bytes (= keygen work) | 38.9 µs |
| VerifyingKey::from_bytes (setup) | 11.6 µs |
| sign one-shot ed448::sign(&sk_bytes) | 80.8 µs |
| sign cached SigningKey::sign [benchmarked] | 41.4 µs |
| verify one-shot ed448::verify(&pk_bytes) | 130.1 µs |
| verify cached VerifyingKey::verify [benchmarked] | 118.3 µs |
| sign one-shot / cached | 1.95x |
| verify one-shot / cached | 1.10x |
