# wasm32-browser-p384-rs

Library **p384-rs 0.1.0** (https://github.com/rohanmahy/p384-rs, git rev `eca0be429d59900c79ce9fb17e6b4ffa6ba857b4`, `library_version` = `0.1.0 (eca0be4)`), features `hazmat`, `std` (not `portable`), on target **wasm32-browser**, runtime `chromium 159.0.8154.6 headless`, not emulated.

Status: **prepared (phase A), full benchmark not yet run.** `runners/wasm32-browser-p384-rs/run-bench.sh` (SPEC defaults `--time-ms 500 --samples 3`, writes `results/wasm32-browser-p384-rs.jsonl`, wrapped in `scripts/bench-lock.sh`, builds nothing). Expected **6 records**: KEM `P-384` (keygen/encap/decap), sig `P-384` ECDSA-SHA384 (keygen/sign/verify).

## Build

`runners/wasm32-browser-p384-rs/build.sh` (a copy of the wasm32-browser-rustcrypto harness with
the backend swapped): wasm-bindgen wrapper crate `runners/wasm32-browser-p384-rs/wasm` (path
dependency on `tool/` with `default-features = false, features = ["p384-rs"]`, own Cargo.lock whose
shared crates have the same versions as tool/Cargo.lock), built with
`RUSTFLAGS="-C target-feature=+simd128"`, `CARGO_TARGET_DIR=tool/target/wasm32-browser-p384-rs`,
`cargo build --release --locked --target wasm32-unknown-unknown`, then wasm-bindgen-cli 0.2.130
(`--target web`) into `web/pkg/`. rustc 1.98.1; release profile opt-level=3, thin LTO,
codegen-units=1. `web/pkg/cpt_browser_p384_rs_bg.wasm` sha256 `cb939d9941fec1f5810557e5c6943d87dd29019fcf5b4c97b9873d1417b6db13`. getrandom uses its `wasm_js`
backend (`crypto.getRandomValues`), clock is `performance.now()` (web-time).
Uses the existing wasm-bindgen CLI (`/tmp/wasm32-browser-rustcrypto/wbg`) and Playwright Chromium
(`/tmp/wasm32-browser-rustcrypto/ms-playwright`) read-only; override with `WASM_BINDGEN` /
`PLAYWRIGHT_BROWSERS_PATH`. `node_modules` (playwright 1.65.2) copied from the rustcrypto runner.

Field backend: `wasm32-simd128`.

`cpt info`: wasm32-unknown-unknown, simd128 (compile-time) true; Chromium 159.0.8154.6 headless shell via Playwright 1.65.2; dedicated module Web Worker; crossOriginIsolated true (COOP/COEP).

## Run

`node run.mjs bench --backend p384-rs --time-ms 500 --samples 3 --target wasm32-browser` under `scripts/bench-lock.sh` (serves web/ + vectors/ with COOP/COEP, runs in a Web Worker in headless Chromium). Runtime label `chromium <version> headless`. Not emulated.

Smoke test 2026-12-08 (`OUT=/tmp/cpt-small/smoke/wasm32-browser-p384-rs.jsonl TIME_MS=20 SAMPLES=1`, through the lock): 6 records, accepted by `cpt report`.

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
- SIMD128 field backend only with `+simd128` (set here, as for the other wasm32 combos). Constant-time on wasm32 relies on engines compiling `i64.mul` / SIMD multiplies to constant-time instructions (crate docs).
- Randomness is drawn with getrandom inside the timed region (keygen, sign, encap); on Linux this is the `getrandom` syscall, on WASI `random_get`, in the browser `crypto.getRandomValues`.

## One-shot vs cached keys (extra, not in the JSONL)

Not measured in the browser; see results/wasm32-wasi-p384-rs.md (same wasm code, same ratios expected: verify one-shot/cached ~1.75x, sign ~1.0x).
