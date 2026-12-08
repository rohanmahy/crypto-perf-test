# crypto-perf-test — results

All 28 target × library combinations (1,964 measurements) were run on 2026-12-08 on one Apple M4 Pro
(macOS, OrbStack Docker engine, AC power), with no other heavy processes running (browser closed).
They ran in two sessions separated by moving the machine; spot checks across the sessions agree to
within 1–2%. The first runs, on 2026-12-07, had a busy browser in the background, were about 4%
slower, and have been replaced. Every benchmark ran alone (global lock, no builds running);
results are the median of 3 samples × ~500 ms each, single-threaded.

**These numbers are for relative comparison only** (library vs library, algorithm vs algorithm, on
the same target). Absolute numbers are not representative of other hardware, and the amd64 column
is *emulated* (see caveats).

- Raw data: `results/<target>-<library>.jsonl` (schema in `SPEC.md`).
- Per-run notes (exact versions, flags, CPU features, verify counts, anomalies):
  `results/<target>-<library>.md`.
- `RESULTS-ALG.md` has the same data pivoted (rows = libraries, columns = operation × algorithm).
- Tables below are generated with `python3 -I scripts/results_tables.py results/*.jsonl`.
  `tool/target/release/cpt report results/*.jsonl` prints a single wide all-columns table instead.

## What was compared

| Library | Version | Notes |
|---|---|---|
| RustCrypto | aes-gcm, chacha20poly1305, sha2, sha3/shake, hkdf, p256/p384/p521, ml-kem, ml-dsa, ed448-goldilocks / x448 (0.14 pre-releases), x25519-dalek 3 / ed25519-dalek, `aegis` crate | AEGIS uses the `aegis` crate: its bundled **libaegis C** code natively and its pure-Rust code on wasm. Exact crate versions are in `tool/Cargo.lock` and `cpt info`. |
| aws-lc-rs | 1.19.0 (AWS-LC 5.12.0) | native `aws_lc_rs::` API |
| OpenSSL | 3.5.10 and 4.1.1 | built from the official tarballs (sha256-checked); `cpt` links to libcrypto through EVP |
| Rind | 0.5.0 | `rind::` native API; pre-1.0, AI-written, not externally audited (per its README) |
| p384-rs | 0.1.0 @ `eca0be4` (github.com/rohanmahy/p384-rs) | P-384 only: ECDSA-SHA384 and ECDH via the `hazmat` raw functions (not its RFC 9180 DHKEM, which adds HKDF). Field arithmetic: aarch64 asm, x86-64 asm, wasm simd128. |
| ed448-rs | 0.1.0 @ `63c5fe6` (github.com/rohanmahy/ed448-rs) | Ed448 (pure) and X448 via the `hazmat` raw X448 (not its DHKEM). Same backends as p384-rs. |

| Target | How it was run |
|---|---|
| aarch64-linux | native arm64 Linux container (OrbStack VM) on the M4 Pro; NEON/AES/PMULL/SHA2/SHA3 available |
| amd64-linux | **emulated**: x86-64 container under **Rosetta 2**, which exposes AES-NI, PCLMULQDQ and SSE4.x but **no AVX, AVX2, AVX-512, SHA-NI, ADX or VAES** |
| wasm32-wasi | `wasm32-wasip1` module under wasmtime 51.0.1 (Cranelift); simd128 on for Rust and C; C libraries compiled with wasi-sdk 34 as portable C (no asm) |
| wasm32-browser | headless Chromium 159 (V8) driven by Playwright, inside a Web Worker on a cross-origin-isolated page (5 µs timer); RustCrypto/Rind through wasm-bindgen, aws-lc-rs/OpenSSL through emscripten 7.0.3; simd128 on |

All 20 combinations were built and passed `cpt verify` against the 297 published test vectors in
`vectors/` (0 failures; skips are only for algorithms the library lacks). The aws-lc-rs and OpenSSL
wasm builds were stretch goals and all of them worked; OpenSSL 3.5.10 on WASI needed a small
entropy patch (`runners/wasm32-wasi-openssl-3.5.10/wasi-getentropy.patch`).

### Not available (N/A)

| | RustCrypto | aws-lc-rs | OpenSSL | Rind |
|---|---|---|---|---|
| X448, Ed448 | yes | no | yes | no |
| AEGIS (all 6 variants) | yes | no | no | no |
| SHAKE128/256 | yes | no public API (AWS-LC has it via aws-lc-sys FFI only) | yes | no public API |
| MLKEM768-P256, MLKEM768-X25519, MLKEM1024-P384 | yes | no (no ML-KEM seed import, no SHAKE) | yes | no (no SHAKE) |
| batch verify | Ed25519 only (ed25519-dalek) | no | no | no |

p384-rs implements only P-384 (ECDH + ECDSA) and ed448-rs only X448 + Ed448; every other
cell is N/A for them, including the hybrids (no ML-KEM, and libraries are never mixed).

The hybrid KEMs follow draft-irtf-cfrg-concrete-hybrid-kems-04. They are built by one generic
implementation (`tool/src/hybrid.rs`) on top of each library's own ML-KEM, ECDH and SHA3/SHAKE, and
are verified against the draft's vectors. Rind's native X-Wing was not used.

## Key findings

### Native aarch64
- **Rind is the fastest library on most rows**: every ECDH and ECDSA curve, Ed25519, ML-KEM
  encap/decap, ML-DSA sign, AES-GCM (~10 GB/s) and ChaCha20-Poly1305 (~2.9 GB/s). Its ML-DSA
  *verify* and ML-KEM-1024 *encap* leads are inflated by key caching (see caveats).
  Without the cache its ML-DSA-65 verify is ~17.5 µs, about the same as aws-lc-rs (19.5 µs).
- **aws-lc-rs** is consistently a close second (often 1.1–1.5× Rind). It wins ML-KEM and ML-DSA
  *keygen*. It is the most balanced of the C-backed libraries.
- **OpenSSL has fast aarch64 code only for P-256.** P-384 and P-521 are 5–30× slower than
  Rind/aws-lc-rs (P-521 ECDH encap 1.7–1.8 ms vs 145 µs). The MLKEM1024-P384 hybrid inherits this.
  OpenSSL is the fastest X448/Ed448 implementation, about 2–6× faster than RustCrypto.
- **OpenSSL 4.1.1 vs 3.5.10:** they are identical everywhere except **ML-DSA, where 4.1.1 is
  ~2–2.5× faster** (ML-DSA-65 sign 192 vs 498 µs, verify 43 vs 88 µs). HKDF is also ~30% faster.
- **RustCrypto** is the slowest public-key implementation natively: P-curves 4–10×, ML-KEM 4–11×
  and ML-DSA 6–12× the best. It is competitive on hashes and wins HKDF and SHAKE (lowest per-call
  overhead). Its batch Ed25519 verify (10.1 µs/sig) beats every single verify except Rind's.
- **SHA-2 is a tie.** All five libraries use the SHA-2 instructions: SHA-256 runs at 3.4–3.5 GB/s (RustCrypto 3.1).
  Rind's SHA-3 is ~1.5× slower than the others.
- **AEGIS (RustCrypto/libaegis only)** reaches ~17–18 GB/s for AEGIS-128L, 1.7× AES-128-GCM's best.
  The X2/X4 variants are *slower* than 128L on this 128-bit-NEON core, as expected.
- **Hybrids:** on NIST curves the classical half dominates the cost (MLKEM768-P256 with RustCrypto
  ~206 µs vs ~43 µs with OpenSSL, almost all of it in P-256). MLKEM768-X25519 costs about
  ML-KEM + X25519 in every library.

### P-384, X448 and Ed448 (p384-rs, ed448-rs; added 2026-12-08)
- **ed448-rs is the fastest X448/Ed448 implementation on every target**. Natively it is ~5× faster
  than OpenSSL for keygen and sign (Ed448 sign 20 µs vs 105 µs), and 1.5–2.5× faster for verify and
  X448 encap/decap. RustCrypto is 4–12× slower. On wasm the lead over OpenSSL is 2.6–6.3×.
- **p384-rs is the fastest P-384 library on both wasm targets**, about 2× faster than Rind (the next
  best) for keygen and ECDH, and 2.3–3.6× for sign and verify. Its simd128 field arithmetic pays off.
  It is 4–22× faster than aws-lc-rs and OpenSSL on wasm. Even its one-shot verify (~221 µs on WASI)
  beats Rind's 429 µs there.
- **Natively, Rind beats p384-rs on P-384** (keygen, sign and ECDH by 1.2–2×), except for verify,
  where p384-rs's cached `VerifyingKey` (53 µs) beats Rind (73 µs). Its one-shot verify from raw key
  bytes is ~98 µs, which would rank behind Rind (see caveat 10). Both are far ahead of aws-lc-rs,
  OpenSSL and RustCrypto for P-384.
- Both crates were verified against the same test vectors (0 failures on all targets).

### wasm32 (WASI and browser)
- **No AES hardware on wasm.** AES-GCM drops to 72–254 MB/s, and ChaCha20-Poly1305 (625–796 MB/s)
  becomes 2.5–8× faster than AES-GCM in every library. RustCrypto has the fastest software AES on
  wasm; aws-lc-rs's portable AES is the slowest (~95–105 MB/s).
- **Rind's ML-KEM barely slows down on wasm** (ML-KEM-768 encap 5.4 µs on WASI vs 4.6 µs native).
  On both wasm targets, Rind is the fastest library for ML-KEM, ML-DSA sign/verify, P-256 and P-384,
  even with its portable 32-bit-limb backend (see the wide-arithmetic caveat).
  aws-lc-rs wins ML-DSA keygen and most P-521 operations. X25519/Ed25519 are close to a tie between
  Rind, RustCrypto and OpenSSL.
- **OpenSSL on wasm (no asm) loses its P-256 assembly** and falls back to generic bignum code. P-256
  becomes 14–55× slower than native and slower than RustCrypto, aws-lc-rs and Rind on wasm. Its
  ML-KEM and X448/Ed448 stay competitive.
- **The browser is ~10% faster than wasmtime** on identical code: the median browser/WASI time ratio
  is 0.89 (RustCrypto), 0.91 (aws-lc-rs and both OpenSSLs) and 0.94 (Rind). The exceptions are SHA-3/Keccak, 20–30%
  faster in V8, and some prime-field EC (P-256, X448/Ed448), 10–20% slower in V8.
- Typical wasm slowdown vs native: 1–4× for X25519, ML-KEM and SHA-3; 2–9× for P-curves in the
  Rust libraries; ~6× for SHA-256; 20–100× for AES-GCM.

### amd64 (emulated, Rosetta 2) — use with care
- Library ordering mostly matches aarch64: Rind ≥ aws-lc-rs > OpenSSL > RustCrypto for public-key
  operations, except that OpenSSL's P-384/P-521 are again the slowest.
- **SHA-256 is capped at ~510–530 MB/s** (RustCrypto 365 MB/s) because Rosetta has no SHA-NI, so it
  ends up slower than SHA-512.
- **AES is penalised unevenly.** RustCrypto AES-GCM falls to ~570 MB/s (7–11× slower than the others),
  while aws-lc-rs/OpenSSL reach ~4.0–4.2 GB/s and Rind ~6.3 GB/s. libaegis AEGIS is 45–73× slower than
  native. Do not use the amd64 column to rank AES-based AEADs.
- aws-lc-rs ML-KEM/ML-DSA lose their AVX2 code paths (3–4× slower than native).

## Caveats (read before quoting a number)
1. **Rind caches expanded keys.** ML-DSA `VerifyingKey` caches A and t1 in NTT form from its second
   verify on, and the `KeyPair` caches its expanded secret at keygen. Rind's ML-KEM-1024 encapsulation
   key caches its decoded form and H(ek); its ML-KEM-768 path does not. `cpt` creates keys once, outside the
   timed loop, so Rind's ML-DSA verify (3.8/4.5/6.0 µs) and ML-KEM-1024 encap are "warm key"
   numbers. Measured cold (key import + verify): ML-DSA-44/65/87 = 12.2 / 19.7 / 33.4 µs
   (see `results/aarch64-linux-rind.md`).
2. **Rind DIT overhead on aarch64.** Rind turns on Data-Independent Timing around every
   secret-handling call, costing ~45–60 ns per call on Apple cores. This dominates small inputs:
   64-byte AES-GCM is faster for Rind under emulated x86, where no DIT is set, than natively. The other
   libraries never set DIT, so the comparison favours them for tiny inputs. A `Dit::hold()` variant
   was not measured.
3. **AEGIS is libaegis C natively, pure Rust on wasm**, and only RustCrypto has it at all.
4. **amd64 is Rosetta-on-M4**, not an x86 CPU, with no AVX/AVX2/SHA-NI/ADX/VAES. It is useful only
   for comparing libraries on the same emulated target, and even then not for AES.
5. **Rind on wasm uses 32-bit limbs.** Its 64-bit-limb wasm path (`wide-arithmetic`) passed the test
   vectors but produced broken benchmark timings and intermittent panics under wasmtime 51 (a
   suspected compiler/runtime bug). It was excluded, so Rind's wasm public-key numbers are
   pessimistic.
6. **aws-lc-rs uses its native Rust API.** SHAKE and the three hybrids show N/A for aws-lc-rs even
   though AWS-LC has the primitives; enabling them would need direct aws-lc-sys FFI.
7. **Per-call overhead differs by API.** OpenSSL re-initialises its EVP context per sign/verify/HKDF
   call, and creates a new derive context per ECDH encap. Rind and AEGIS encrypt in place, so the
   harness copies the input first. RustCrypto draws OS randomness per call, while aws-lc-rs and OpenSSL
   use internal DRBGs. These all show mostly at small sizes.
8. **Randomized operations:** ECDSA and ML-DSA signing are hedged/randomized. ML-DSA sign time varies
   with rejection sampling, so expect more spread there.
9. **Noise:** a full re-run of aarch64-linux/RustCrypto gave a median run-to-run ratio of 1.013.
   Only 3 of 133 rows moved by more than 10% (worst 19%, P-384 encap). Treat differences under ~15% as
   ties. Docker runs inside OrbStack's Linux VM with no core pinning. One systematic oddity
   reproduced in both runs: RustCrypto P-521 keygen measures ~330 µs in the kem category but
   ~380 µs in the sig category, although both call the same code (probably inlining).
10. **p384-rs / ed448-rs key caching and randomness.** Their cached key objects are what is timed, as
    for the other libraries. The cost differs:
    - p384-rs `VerifyingKey` precomputes ~6 KiB of tables (~68 µs to build). Its one-shot verify is
      ~1.75× slower than cached on every target: 98 vs 57 µs on arm64.
    - ed448-rs `SigningKey` caches the expanded key, so one-shot sign is ~1.8–1.95× slower than
      cached: 42 vs 23.5 µs on arm64. Its verify cache is only the decoded point, ~1.1×.

    These one-shot figures were taken on a loaded machine; details are in
    `results/*-p384-rs.md` / `results/*-ed448-rs.md`. Both crates take caller-supplied randomness,
    drawn from getrandom inside the timed call. Under Rosetta, p384-rs cannot use its MULX/ADX path.
11. **Re-run history.** Each of the 28 files is a single complete, locked run, all from 2026-12-08. Two
    re-run files (aarch64 RustCrypto and OpenSSL 4.1.1) contained transient outliers: Ed25519 verify
    1.7× and 64-byte SHA-256 2× slower than every other run. Targeted re-checks did not reproduce
    them, so those two combos were run again in full. The amd64 OpenSSL 3.5.10 file is also from a
    later full run. The OpenSSL 3.5.10 runner scripts use their own option names (`CPT_OUT` on
    aarch64), so check a runner's header before passing filters.
12. RustCrypto's `library_version` field in the JSONL shows only the first crate (x25519-dalek); see
    `tool/Cargo.lock` for the full set.

## Reproducing

See `tool/README.md`, `docker/README.md` and `runners/<combo>/README.md`. Each combo has
`runners/<combo>/run-bench.sh`, which builds nothing and runs the benchmark under
`scripts/bench-lock.sh`. Run `cpt verify` first.

## Results by target

Each table puts the libraries side by side for one target. **Bold** marks the best value in a row,
and other cells show how many times slower they are. "—" means not available. Time is per operation; throughput is MB/s (10⁶ bytes/s) at 16 KiB.
ECDH rows use the KEM semantics from SPEC.md: encap = ephemeral keygen + DH, decap = DH.

### aarch64-linux (native arm64, Docker/OrbStack on M4 Pro)

#### Key exchange / KEMs (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| X25519 | keygen | - | 8.3 µs (2.2×) | 5.1 µs (1.3×) | 12.6 µs (3.3×) | 12.4 µs (3.2×) | **3.8 µs** | — | — |
| X25519 | encap | - | 29.3 µs (1.8×) | 20.0 µs (1.2×) | 30.0 µs (1.9×) | 29.8 µs (1.8×) | **16.1 µs** | — | — |
| X25519 | decap | - | 23.9 µs (2.0×) | 15.3 µs (1.3×) | 19.1 µs (1.6×) | 17.7 µs (1.4×) | **12.2 µs** | — | — |
| P-256 | keygen | - | 31.1 µs (6.4×) | 5.2 µs (1.1×) | 10.4 µs (2.2×) | 10.1 µs (2.1×) | **4.8 µs** | — | — |
| P-256 | encap | - | 180.4 µs (7.2×) | 33.8 µs (1.3×) | 37.6 µs (1.5×) | 34.7 µs (1.4×) | **25.1 µs** | — | — |
| P-256 | decap | - | 149.7 µs (7.4×) | 28.7 µs (1.4×) | 31.0 µs (1.5×) | 28.2 µs (1.4×) | **20.1 µs** | — | — |
| P-384 | keygen | - | 92.7 µs (7.1×) | 33.4 µs (2.6×) | 391.4 µs (29.9×) | 388.3 µs (29.6×) | **13.1 µs** | 25.6 µs (2.0×) | — |
| P-384 | encap | - | 510.3 µs (6.1×) | 125.3 µs (1.5×) | 780.3 µs (9.3×) | 777.0 µs (9.3×) | **83.9 µs** | 105.3 µs (1.3×) | — |
| P-384 | decap | - | 388.0 µs (5.5×) | 90.6 µs (1.3×) | 399.9 µs (5.7×) | 395.8 µs (5.6×) | **70.3 µs** | 79.1 µs (1.1×) | — |
| P-521 | keygen | - | 314.6 µs (9.8×) | 61.0 µs (1.9×) | 916.5 µs (28.6×) | 867.3 µs (27.1×) | **32.0 µs** | — | — |
| P-521 | encap | - | 669.1 µs (4.6×) | 239.2 µs (1.6×) | 1.82 ms (12.5×) | 1.73 ms (11.9×) | **145.3 µs** | — | — |
| P-521 | decap | - | 310.6 µs (3.1×) | 177.0 µs (1.8×) | 913.3 µs (9.2×) | 874.8 µs (8.8×) | **99.0 µs** | — | — |
| ML-KEM-768 | keygen | - | 24.5 µs (4.1×) | **5.9 µs** | 16.5 µs (2.8×) | 15.9 µs (2.7×) | 8.2 µs (1.4×) | — | — |
| ML-KEM-768 | encap | - | 24.1 µs (5.2×) | 5.9 µs (1.3×) | 7.4 µs (1.6×) | 7.2 µs (1.6×) | **4.6 µs** | — | — |
| ML-KEM-768 | decap | - | 32.7 µs (6.4×) | 7.2 µs (1.4×) | 12.1 µs (2.4×) | 11.8 µs (2.3×) | **5.1 µs** | — | — |
| ML-KEM-1024 | keygen | - | 37.0 µs (4.4×) | **8.3 µs** | 24.9 µs (3.0×) | 24.2 µs (2.9×) | 11.8 µs (1.4×) | — | — |
| ML-KEM-1024 | encap | - | 35.3 µs (11.3×) | 8.6 µs (2.8×) | 9.7 µs (3.1×) | 9.5 µs (3.1×) | **3.1 µs** | — | — |
| ML-KEM-1024 | decap | - | 46.3 µs (7.2×) | 10.3 µs (1.6×) | 15.8 µs (2.5×) | 15.4 µs (2.4×) | **6.4 µs** | — | — |
| X448 | keygen | - | 211.8 µs (10.9×) | — | 102.8 µs (5.3×) | 103.0 µs (5.3×) | — | — | **19.4 µs** |
| X448 | encap | - | 422.4 µs (5.8×) | — | 179.7 µs (2.5×) | 179.2 µs (2.5×) | — | — | **72.5 µs** |
| X448 | decap | - | 212.0 µs (4.0×) | — | 77.6 µs (1.5×) | 76.7 µs (1.5×) | — | — | **52.5 µs** |
| MLKEM768-P256 | keygen | - | 57.0 µs (1.2×) | — | 55.3 µs (1.1×) | **49.1 µs** | — | — | — |
| MLKEM768-P256 | encap | - | 205.7 µs (4.8×) | — | 45.9 µs (1.1×) | **43.1 µs** | — | — | — |
| MLKEM768-P256 | decap | - | 184.5 µs (4.5×) | — | 43.8 µs (1.1×) | **41.2 µs** | — | — | — |
| MLKEM768-X25519 | keygen | - | **32.3 µs** | — | 50.0 µs (1.5×) | 52.6 µs (1.6×) | — | — | — |
| MLKEM768-X25519 | encap | - | 53.0 µs (1.4×) | — | 38.0 µs (1.0×) | **37.6 µs** | — | — | — |
| MLKEM768-X25519 | decap | - | 53.7 µs (1.8×) | — | 30.4 µs (1.0×) | **30.1 µs** | — | — | — |
| MLKEM1024-P384 | keygen | - | **130.6 µs** | — | 473.4 µs (3.6×) | 454.5 µs (3.5×) | — | — | — |
| MLKEM1024-P384 | encap | - | **514.2 µs** | — | 830.8 µs (1.6×) | 787.6 µs (1.5×) | — | — | — |
| MLKEM1024-P384 | decap | - | 430.9 µs (1.0×) | — | 419.5 µs (1.0×) | **412.0 µs** | — | — | — |

#### Signatures (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Ed25519 | keygen | - | 7.7 µs (2.0×) | 5.2 µs (1.3×) | 12.7 µs (3.3×) | 12.6 µs (3.2×) | **3.9 µs** | — | — |
| Ed25519 | sign | - | 8.0 µs (2.1×) | 5.5 µs (1.4×) | 12.5 µs (3.3×) | 12.3 µs (3.2×) | **3.8 µs** | — | — |
| Ed25519 | verify | - | 19.2 µs (1.4×) | 27.2 µs (2.0×) | 36.3 µs (2.7×) | 36.2 µs (2.7×) | **13.4 µs** | — | — |
| P-256 | keygen | - | 31.1 µs (5.9×) | **5.3 µs** | 10.2 µs (1.9×) | 9.9 µs (1.9×) | 5.3 µs (1.0×) | — | — |
| P-256 | sign | - | 35.9 µs (5.5×) | 9.2 µs (1.4×) | 11.2 µs (1.7×) | 10.8 µs (1.7×) | **6.5 µs** | — | — |
| P-256 | verify | - | 163.0 µs (7.9×) | 25.6 µs (1.2×) | 32.5 µs (1.6×) | 32.0 µs (1.6×) | **20.6 µs** | — | — |
| P-384 | keygen | - | 93.2 µs (6.8×) | 33.9 µs (2.5×) | 391.3 µs (28.7×) | 388.5 µs (28.5×) | **13.6 µs** | 25.8 µs (1.9×) | — |
| P-384 | sign | - | 131.4 µs (7.8×) | 53.7 µs (3.2×) | 412.4 µs (24.5×) | 412.1 µs (24.4×) | **16.9 µs** | 29.9 µs (1.8×) | — |
| P-384 | verify | - | 419.1 µs (8.0×) | 131.7 µs (2.5×) | 351.2 µs (6.7×) | 348.4 µs (6.6×) | 72.9 µs (1.4×) | **52.6 µs** | — |
| P-521 | keygen | - | 357.8 µs (11.6×) | 65.3 µs (2.1×) | 920.2 µs (29.9×) | 867.3 µs (28.2×) | **30.8 µs** | — | — |
| P-521 | sign | - | 326.5 µs (8.8×) | 105.8 µs (2.9×) | 964.5 µs (26.0×) | 920.0 µs (24.8×) | **37.1 µs** | — | — |
| P-521 | verify | - | 336.3 µs (3.0×) | 266.0 µs (2.4×) | 733.3 µs (6.6×) | 729.4 µs (6.6×) | **110.3 µs** | — | — |
| ML-DSA-44 | keygen | - | 77.1 µs (6.1×) | **12.7 µs** | 50.0 µs (3.9×) | 29.5 µs (2.3×) | 16.7 µs (1.3×) | — | — |
| ML-DSA-44 | sign | - | 267.2 µs (9.1×) | 39.0 µs (1.3×) | 301.4 µs (10.3×) | 118.4 µs (4.1×) | **29.2 µs** | — | — |
| ML-DSA-44 | verify | - | 34.3 µs (9.2×) | 11.6 µs (3.1×) | 57.0 µs (15.2×) | 27.0 µs (7.2×) | **3.7 µs** | — | — |
| ML-DSA-65 | keygen | - | 130.3 µs (6.1×) | **21.5 µs** | 90.9 µs (4.2×) | 59.3 µs (2.8×) | 29.1 µs (1.4×) | — | — |
| ML-DSA-65 | sign | - | 442.3 µs (9.9×) | 59.9 µs (1.3×) | 497.7 µs (11.1×) | 191.9 µs (4.3×) | **44.7 µs** | — | — |
| ML-DSA-65 | verify | - | 49.3 µs (11.0×) | 19.5 µs (4.4×) | 87.7 µs (19.6×) | 43.1 µs (9.6×) | **4.5 µs** | — | — |
| ML-DSA-87 | keygen | - | 180.5 µs (5.3×) | **34.3 µs** | 124.7 µs (3.6×) | 75.7 µs (2.2×) | 47.6 µs (1.4×) | — | — |
| ML-DSA-87 | sign | - | 513.8 µs (10.0×) | 78.9 µs (1.5×) | 557.7 µs (10.9×) | 230.7 µs (4.5×) | **51.2 µs** | — | — |
| ML-DSA-87 | verify | - | 72.9 µs (12.2×) | 32.0 µs (5.4×) | 136.7 µs (23.0×) | 70.4 µs (11.8×) | **5.9 µs** | — | — |
| Ed448 | keygen | - | 220.5 µs (11.2×) | — | 103.0 µs (5.2×) | 103.0 µs (5.2×) | — | — | **19.7 µs** |
| Ed448 | sign | - | 230.4 µs (11.3×) | — | 104.7 µs (5.1×) | 103.8 µs (5.1×) | — | — | **20.4 µs** |
| Ed448 | verify | - | 507.6 µs (8.8×) | — | 84.8 µs (1.5×) | 83.4 µs (1.4×) | — | — | **57.6 µs** |
| Ed25519 | batch-verify (per sig, n=64) | - | 10.1 µs | — | — | — | — | — | — |

#### AEAD and hash throughput at 16 KiB (higher is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 16384 | 5,898 MB/s (1.8×) | 8,854 MB/s (1.2×) | 8,330 MB/s (1.2×) | 8,401 MB/s (1.2×) | **10,329 MB/s** | — | — |
| AES-128-GCM | decrypt | 16384 | 5,856 MB/s (1.8×) | 8,378 MB/s (1.3×) | 8,277 MB/s (1.3×) | 8,442 MB/s (1.2×) | **10,532 MB/s** | — | — |
| AES-256-GCM | encrypt | 16384 | 5,408 MB/s (1.6×) | 8,224 MB/s (1.1×) | 8,264 MB/s (1.1×) | 8,227 MB/s (1.1×) | **8,871 MB/s** | — | — |
| AES-256-GCM | decrypt | 16384 | 5,366 MB/s (1.7×) | 8,081 MB/s (1.1×) | 8,076 MB/s (1.1×) | 8,175 MB/s (1.1×) | **9,045 MB/s** | — | — |
| ChaCha20-Poly1305 | encrypt | 16384 | 1,174 MB/s (2.5×) | 2,236 MB/s (1.3×) | 2,249 MB/s (1.3×) | 2,277 MB/s (1.3×) | **2,921 MB/s** | — | — |
| ChaCha20-Poly1305 | decrypt | 16384 | 1,178 MB/s (2.5×) | 2,221 MB/s (1.3×) | 2,256 MB/s (1.3×) | 2,276 MB/s (1.3×) | **2,983 MB/s** | — | — |
| SHA-256 | hash | 16384 | 3,124 MB/s (1.1×) | **3,451 MB/s** | 3,423 MB/s (1.0×) | 3,448 MB/s (1.0×) | 3,419 MB/s (1.0×) | — | — |
| SHA-384 | hash | 16384 | 1,917 MB/s (1.1×) | 1,924 MB/s (1.1×) | 1,919 MB/s (1.1×) | 1,928 MB/s (1.1×) | **2,123 MB/s** | — | — |
| SHA-512 | hash | 16384 | 1,917 MB/s (1.1×) | 1,925 MB/s (1.1×) | 1,900 MB/s (1.1×) | 1,929 MB/s (1.1×) | **2,128 MB/s** | — | — |
| SHA3-256 | hash | 16384 | **1,109 MB/s** | 1,062 MB/s (1.0×) | 1,088 MB/s (1.0×) | 1,090 MB/s (1.0×) | 733 MB/s (1.5×) | — | — |
| SHA3-384 | hash | 16384 | **854 MB/s** | 812 MB/s (1.1×) | 832 MB/s (1.0×) | 837 MB/s (1.0×) | 565 MB/s (1.5×) | — | — |
| SHA3-512 | hash | 16384 | **587 MB/s** | 558 MB/s (1.1×) | 585 MB/s (1.0×) | 586 MB/s (1.0×) | 392 MB/s (1.5×) | — | — |
| AEGIS-128L | encrypt | 16384 | 17,825 MB/s | — | — | — | — | — | — |
| AEGIS-128L | decrypt | 16384 | 16,921 MB/s | — | — | — | — | — | — |
| AEGIS-256 | encrypt | 16384 | 10,472 MB/s | — | — | — | — | — | — |
| AEGIS-256 | decrypt | 16384 | 8,286 MB/s | — | — | — | — | — | — |
| AEGIS-128X2 | encrypt | 16384 | 15,899 MB/s | — | — | — | — | — | — |
| AEGIS-128X2 | decrypt | 16384 | 15,817 MB/s | — | — | — | — | — | — |
| AEGIS-128X4 | encrypt | 16384 | 14,516 MB/s | — | — | — | — | — | — |
| AEGIS-128X4 | decrypt | 16384 | 14,818 MB/s | — | — | — | — | — | — |
| AEGIS-256X2 | encrypt | 16384 | 12,355 MB/s | — | — | — | — | — | — |
| AEGIS-256X2 | decrypt | 16384 | 11,583 MB/s | — | — | — | — | — | — |
| AEGIS-256X4 | encrypt | 16384 | 11,266 MB/s | — | — | — | — | — | — |
| AEGIS-256X4 | decrypt | 16384 | 10,902 MB/s | — | — | — | — | — | — |

#### AEAD and hash latency at 64 bytes (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 64 | **37 ns** | 53 ns (1.4×) | 51 ns (1.4×) | 54 ns (1.5×) | 65 ns (1.7×) | — | — |
| AES-128-GCM | decrypt | 64 | **39 ns** | 57 ns (1.5×) | 45 ns (1.2×) | 48 ns (1.2×) | 54 ns (1.4×) | — | — |
| AES-256-GCM | encrypt | 64 | **39 ns** | 54 ns (1.4×) | 54 ns (1.4×) | 57 ns (1.4×) | 69 ns (1.7×) | — | — |
| AES-256-GCM | decrypt | 64 | **40 ns** | 58 ns (1.4×) | 47 ns (1.2×) | 49 ns (1.2×) | 55 ns (1.4×) | — | — |
| ChaCha20-Poly1305 | encrypt | 64 | 333 ns (2.1×) | **159 ns** | 191 ns (1.2×) | 186 ns (1.2×) | 194 ns (1.2×) | — | — |
| ChaCha20-Poly1305 | decrypt | 64 | 261 ns (1.7×) | **153 ns** | 199 ns (1.3×) | 189 ns (1.2×) | 188 ns (1.2×) | — | — |
| SHA-256 | hash | 64 | **34 ns** | 37 ns (1.1×) | 41 ns (1.2×) | 38 ns (1.1×) | 84 ns (2.4×) | — | — |
| SHA-384 | hash | 64 | 77 ns (1.0×) | 78 ns (1.0×) | **75 ns** | 87 ns (1.2×) | 102 ns (1.4×) | — | — |
| SHA-512 | hash | 64 | 77 ns (1.0×) | 78 ns (1.0×) | **75 ns** | 76 ns (1.0×) | 102 ns (1.4×) | — | — |
| SHA3-256 | hash | 64 | **127 ns** | 163 ns (1.3×) | 147 ns (1.2×) | 142 ns (1.1×) | 231 ns (1.8×) | — | — |
| SHA3-384 | hash | 64 | **128 ns** | 163 ns (1.3×) | 147 ns (1.1×) | 142 ns (1.1×) | 231 ns (1.8×) | — | — |
| SHA3-512 | hash | 64 | **128 ns** | 163 ns (1.3×) | 147 ns (1.1×) | 141 ns (1.1×) | 230 ns (1.8×) | — | — |
| AEGIS-128L | encrypt | 64 | 33 ns | — | — | — | — | — | — |
| AEGIS-128L | decrypt | 64 | 34 ns | — | — | — | — | — | — |
| AEGIS-256 | encrypt | 64 | 39 ns | — | — | — | — | — | — |
| AEGIS-256 | decrypt | 64 | 41 ns | — | — | — | — | — | — |
| AEGIS-128X2 | encrypt | 64 | 56 ns | — | — | — | — | — | — |
| AEGIS-128X2 | decrypt | 64 | 58 ns | — | — | — | — | — | — |
| AEGIS-128X4 | encrypt | 64 | 155 ns | — | — | — | — | — | — |
| AEGIS-128X4 | decrypt | 64 | 159 ns | — | — | — | — | — | — |
| AEGIS-256X2 | encrypt | 64 | 54 ns | — | — | — | — | — | — |
| AEGIS-256X2 | decrypt | 64 | 58 ns | — | — | — | — | — | — |
| AEGIS-256X4 | encrypt | 64 | 109 ns | — | — | — | — | — | — |
| AEGIS-256X4 | decrypt | 64 | 110 ns | — | — | — | — | — | — |

#### KDF (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| HKDF-SHA256 | derive | 32 | **214 ns** | 348 ns (1.6×) | 912 ns (4.3×) | 650 ns (3.0×) | 347 ns (1.6×) | — | — |
| HKDF-SHA384 | derive | 32 | **587 ns** | 694 ns (1.2×) | 1.3 µs (2.3×) | 1.1 µs (1.8×) | 686 ns (1.2×) | — | — |
| SHAKE128 | derive | 32 | **129 ns** | — | 155 ns (1.2×) | 150 ns (1.2×) | — | — | — |
| SHAKE128 | derive | 1024 | **850 ns** | — | 917 ns (1.1×) | 897 ns (1.1×) | — | — | — |
| SHAKE256 | derive | 32 | **129 ns** | — | 151 ns (1.2×) | 145 ns (1.1×) | — | — | — |
| SHAKE256 | derive | 1024 | **975 ns** | — | 1.0 µs (1.1×) | 1.0 µs (1.0×) | — | — | — |

### amd64-linux (EMULATED: Rosetta 2, no AVX/AVX2/SHA-NI/ADX/VAES)

#### Key exchange / KEMs (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| X25519 | keygen | - | 12.6 µs (1.8×) | 8.3 µs (1.2×) | 19.1 µs (2.7×) | 18.1 µs (2.6×) | **6.9 µs** | — | — |
| X25519 | encap | - | 47.8 µs (1.4×) | 36.2 µs (1.1×) | 42.7 µs (1.3×) | 40.9 µs (1.2×) | **33.8 µs** | — | — |
| X25519 | decap | - | 35.1 µs (1.5×) | 28.1 µs (1.2×) | 24.7 µs (1.0×) | **24.0 µs** | 26.8 µs (1.1×) | — | — |
| P-256 | keygen | - | 51.5 µs (6.1×) | 9.7 µs (1.1×) | 19.3 µs (2.3×) | 17.6 µs (2.1×) | **8.5 µs** | — | — |
| P-256 | encap | - | 261.1 µs (5.1×) | 55.8 µs (1.1×) | 69.7 µs (1.4×) | 63.2 µs (1.2×) | **51.5 µs** | — | — |
| P-256 | decap | - | 209.9 µs (4.9×) | 46.6 µs (1.1×) | 60.4 µs (1.4×) | 50.9 µs (1.2×) | **43.1 µs** | — | — |
| P-384 | keygen | - | 143.0 µs (5.6×) | 47.5 µs (1.9×) | 526.7 µs (20.6×) | 516.1 µs (20.2×) | **25.6 µs** | 52.2 µs (2.0×) | — |
| P-384 | encap | - | 736.0 µs (4.8×) | 183.4 µs (1.2×) | 1.05 ms (6.8×) | 1.03 ms (6.6×) | **154.9 µs** | 234.6 µs (1.5×) | — |
| P-384 | decap | - | 590.8 µs (4.6×) | 136.5 µs (1.1×) | 534.5 µs (4.1×) | 524.8 µs (4.1×) | **129.2 µs** | 185.3 µs (1.4×) | — |
| P-521 | keygen | - | 451.2 µs (6.5×) | 86.9 µs (1.2×) | 1.25 ms (17.9×) | 1.22 ms (17.5×) | **69.9 µs** | — | — |
| P-521 | encap | - | 963.6 µs (3.0×) | 357.3 µs (1.1×) | 2.50 ms (7.6×) | 2.45 ms (7.5×) | **326.5 µs** | — | — |
| P-521 | decap | - | 451.7 µs (1.8×) | 269.8 µs (1.1×) | 1.26 ms (4.9×) | 1.24 ms (4.8×) | **256.6 µs** | — | — |
| ML-KEM-768 | keygen | - | 47.9 µs (2.2×) | 22.7 µs (1.1×) | 26.3 µs (1.2×) | 26.2 µs (1.2×) | **21.3 µs** | — | — |
| ML-KEM-768 | encap | - | 45.7 µs (3.3×) | 22.3 µs (1.6×) | **14.0 µs** | 15.8 µs (1.1×) | 15.4 µs (1.1×) | — | — |
| ML-KEM-768 | decap | - | 62.5 µs (4.0×) | 25.2 µs (1.6×) | 21.6 µs (1.4×) | 23.6 µs (1.5×) | **15.6 µs** | — | — |
| ML-KEM-1024 | keygen | - | 72.1 µs (2.2×) | 34.8 µs (1.0×) | 39.2 µs (1.2×) | 39.3 µs (1.2×) | **33.5 µs** | — | — |
| ML-KEM-1024 | encap | - | 68.0 µs (5.4×) | 32.0 µs (2.5×) | 18.6 µs (1.5×) | 20.9 µs (1.7×) | **12.6 µs** | — | — |
| ML-KEM-1024 | decap | - | 90.1 µs (4.4×) | 35.9 µs (1.8×) | 28.6 µs (1.4×) | 31.1 µs (1.5×) | **20.5 µs** | — | — |
| X448 | keygen | - | 380.6 µs (10.4×) | — | 122.7 µs (3.3×) | 116.1 µs (3.2×) | — | — | **36.6 µs** |
| X448 | encap | - | 760.2 µs (5.6×) | — | 239.1 µs (1.8×) | 223.9 µs (1.6×) | — | — | **135.9 µs** |
| X448 | decap | - | 380.2 µs (3.8×) | — | 117.6 µs (1.2×) | 111.0 µs (1.1×) | — | — | **99.5 µs** |
| MLKEM768-P256 | keygen | - | 100.0 µs (1.1×) | — | 93.3 µs (1.1×) | **88.3 µs** | — | — | — |
| MLKEM768-P256 | encap | - | 308.1 µs (3.8×) | — | 85.8 µs (1.0×) | **82.0 µs** | — | — | — |
| MLKEM768-P256 | decap | - | 273.5 µs (3.6×) | — | 80.1 µs (1.0×) | **77.0 µs** | — | — | — |
| MLKEM768-X25519 | keygen | - | **61.9 µs** | — | 81.9 µs (1.3×) | 85.2 µs (1.4×) | — | — | — |
| MLKEM768-X25519 | encap | - | 94.4 µs (1.6×) | — | **57.6 µs** | 58.2 µs (1.0×) | — | — | — |
| MLKEM768-X25519 | decap | - | 99.0 µs (2.1×) | — | **47.0 µs** | 48.3 µs (1.0×) | — | — | — |
| MLKEM1024-P384 | keygen | - | **215.8 µs** | — | 636.2 µs (2.9×) | 631.6 µs (2.9×) | — | — | — |
| MLKEM1024-P384 | encap | - | **800.2 µs** | — | 1.07 ms (1.3×) | 1.06 ms (1.3×) | — | — | — |
| MLKEM1024-P384 | decap | - | 681.5 µs (1.2×) | — | 565.0 µs (1.0×) | **564.5 µs** | — | — | — |

#### Signatures (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Ed25519 | keygen | - | 12.9 µs (1.8×) | 8.3 µs (1.2×) | 19.2 µs (2.7×) | 18.6 µs (2.6×) | **7.1 µs** | — | — |
| Ed25519 | sign | - | 13.4 µs (1.9×) | 7.8 µs (1.1×) | 18.1 µs (2.5×) | 17.5 µs (2.5×) | **7.1 µs** | — | — |
| Ed25519 | verify | - | 31.3 µs (1.2×) | 40.8 µs (1.5×) | 52.2 µs (1.9×) | 50.5 µs (1.9×) | **27.2 µs** | — | — |
| P-256 | keygen | - | 50.6 µs (5.6×) | 9.7 µs (1.1×) | 19.0 µs (2.1×) | 17.9 µs (2.0×) | **9.0 µs** | — | — |
| P-256 | sign | - | 62.2 µs (4.3×) | 16.1 µs (1.1×) | 19.9 µs (1.4×) | 18.9 µs (1.3×) | **14.5 µs** | — | — |
| P-256 | verify | - | 232.6 µs (5.4×) | 54.0 µs (1.2×) | 61.0 µs (1.4×) | 60.0 µs (1.4×) | **43.3 µs** | — | — |
| P-384 | keygen | - | 142.7 µs (5.4×) | 45.7 µs (1.7×) | 524.5 µs (19.9×) | 521.0 µs (19.8×) | **26.4 µs** | 52.3 µs (2.0×) | — |
| P-384 | sign | - | 156.7 µs (4.7×) | 70.8 µs (2.1×) | 548.2 µs (16.3×) | 544.3 µs (16.2×) | **33.6 µs** | 55.9 µs (1.7×) | — |
| P-384 | verify | - | 641.9 µs (5.6×) | 187.2 µs (1.6×) | 463.8 µs (4.0×) | 466.8 µs (4.0×) | 134.0 µs (1.2×) | **115.6 µs** | — |
| P-521 | keygen | - | 506.5 µs (7.1×) | 86.9 µs (1.2×) | 1.25 ms (17.7×) | 1.24 ms (17.5×) | **70.9 µs** | — | — |
| P-521 | sign | - | 474.2 µs (5.7×) | 148.9 µs (1.8×) | 1.33 ms (16.0×) | 1.31 ms (15.9×) | **82.7 µs** | — | — |
| P-521 | verify | - | 487.9 µs (1.7×) | 376.5 µs (1.3×) | 1.05 ms (3.7×) | 1.04 ms (3.7×) | **282.3 µs** | — | — |
| ML-DSA-44 | keygen | - | 105.9 µs (2.6×) | **41.2 µs** | 71.9 µs (1.7×) | 52.1 µs (1.3×) | 45.1 µs (1.1×) | — | — |
| ML-DSA-44 | sign | - | 328.8 µs (3.0×) | 162.6 µs (1.5×) | 420.2 µs (3.9×) | 222.2 µs (2.1×) | **108.3 µs** | — | — |
| ML-DSA-44 | verify | - | 43.1 µs (3.2×) | 42.6 µs (3.2×) | 80.5 µs (6.0×) | 48.2 µs (3.6×) | **13.5 µs** | — | — |
| ML-DSA-65 | keygen | - | 176.4 µs (2.3×) | **78.3 µs** | 128.7 µs (1.6×) | 96.6 µs (1.2×) | 82.3 µs (1.1×) | — | — |
| ML-DSA-65 | sign | - | 566.3 µs (3.4×) | 260.3 µs (1.6×) | 653.9 µs (3.9×) | 350.4 µs (2.1×) | **166.4 µs** | — | — |
| ML-DSA-65 | verify | - | 63.6 µs (3.6×) | 68.5 µs (3.9×) | 120.3 µs (6.9×) | 76.6 µs (4.4×) | **17.5 µs** | — | — |
| ML-DSA-87 | keygen | - | 264.7 µs (2.4×) | **111.8 µs** | 179.4 µs (1.6×) | 132.9 µs (1.2×) | 120.5 µs (1.1×) | — | — |
| ML-DSA-87 | sign | - | 609.6 µs (3.4×) | 313.7 µs (1.7×) | 741.6 µs (4.1×) | 426.2 µs (2.4×) | **179.4 µs** | — | — |
| ML-DSA-87 | verify | - | 86.9 µs (3.6×) | 113.0 µs (4.7×) | 189.6 µs (7.9×) | 125.2 µs (5.2×) | **24.1 µs** | — | — |
| Ed448 | keygen | - | 386.7 µs (10.2×) | — | 124.6 µs (3.3×) | 121.0 µs (3.2×) | — | — | **37.8 µs** |
| Ed448 | sign | - | 397.3 µs (10.2×) | — | 125.9 µs (3.2×) | 122.5 µs (3.2×) | — | — | **38.9 µs** |
| Ed448 | verify | - | 880.5 µs (8.6×) | — | 155.4 µs (1.5×) | 146.1 µs (1.4×) | — | — | **102.3 µs** |
| Ed25519 | batch-verify (per sig, n=64) | - | 15.7 µs | — | — | — | — | — | — |

#### AEAD and hash throughput at 16 KiB (higher is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 16384 | 573 MB/s (10.9×) | 4,042 MB/s (1.6×) | 4,097 MB/s (1.5×) | 4,231 MB/s (1.5×) | **6,269 MB/s** | — | — |
| AES-128-GCM | decrypt | 16384 | 589 MB/s (11.2×) | 4,048 MB/s (1.6×) | 4,075 MB/s (1.6×) | 4,229 MB/s (1.6×) | **6,575 MB/s** | — | — |
| AES-256-GCM | encrypt | 16384 | 545 MB/s (8.9×) | 3,643 MB/s (1.3×) | 3,683 MB/s (1.3×) | 3,796 MB/s (1.3×) | **4,861 MB/s** | — | — |
| AES-256-GCM | decrypt | 16384 | 546 MB/s (9.7×) | 3,661 MB/s (1.4×) | 3,662 MB/s (1.4×) | 3,801 MB/s (1.4×) | **5,270 MB/s** | — | — |
| ChaCha20-Poly1305 | encrypt | 16384 | 806 MB/s (2.0×) | 1,594 MB/s (1.0×) | 1,236 MB/s (1.3×) | 1,247 MB/s (1.3×) | **1,617 MB/s** | — | — |
| ChaCha20-Poly1305 | decrypt | 16384 | 807 MB/s (2.0×) | 1,623 MB/s (1.0×) | 1,234 MB/s (1.3×) | 1,247 MB/s (1.3×) | **1,632 MB/s** | — | — |
| SHA-256 | hash | 16384 | 365 MB/s (1.4×) | 512 MB/s (1.0×) | 514 MB/s (1.0×) | **528 MB/s** | 521 MB/s (1.0×) | — | — |
| SHA-384 | hash | 16384 | 727 MB/s (1.2×) | 853 MB/s (1.0×) | 855 MB/s (1.0×) | **866 MB/s** | 855 MB/s (1.0×) | — | — |
| SHA-512 | hash | 16384 | 728 MB/s (1.2×) | 855 MB/s (1.0×) | 855 MB/s (1.0×) | **864 MB/s** | 849 MB/s (1.0×) | — | — |
| SHA3-256 | hash | 16384 | 563 MB/s (1.2×) | 643 MB/s (1.0×) | 662 MB/s (1.0×) | **667 MB/s** | 641 MB/s (1.0×) | — | — |
| SHA3-384 | hash | 16384 | 433 MB/s (1.2×) | 492 MB/s (1.0×) | 513 MB/s (1.0×) | **515 MB/s** | 491 MB/s (1.0×) | — | — |
| SHA3-512 | hash | 16384 | 302 MB/s (1.2×) | 343 MB/s (1.0×) | 353 MB/s (1.0×) | **353 MB/s** | 343 MB/s (1.0×) | — | — |
| AEGIS-128L | encrypt | 16384 | 335 MB/s | — | — | — | — | — | — |
| AEGIS-128L | decrypt | 16384 | 336 MB/s | — | — | — | — | — | — |
| AEGIS-256 | encrypt | 16384 | 172 MB/s | — | — | — | — | — | — |
| AEGIS-256 | decrypt | 16384 | 172 MB/s | — | — | — | — | — | — |
| AEGIS-128X2 | encrypt | 16384 | 324 MB/s | — | — | — | — | — | — |
| AEGIS-128X2 | decrypt | 16384 | 342 MB/s | — | — | — | — | — | — |
| AEGIS-128X4 | encrypt | 16384 | 318 MB/s | — | — | — | — | — | — |
| AEGIS-128X4 | decrypt | 16384 | 315 MB/s | — | — | — | — | — | — |
| AEGIS-256X2 | encrypt | 16384 | 180 MB/s | — | — | — | — | — | — |
| AEGIS-256X2 | decrypt | 16384 | 180 MB/s | — | — | — | — | — | — |
| AEGIS-256X4 | encrypt | 16384 | 169 MB/s | — | — | — | — | — | — |
| AEGIS-256X4 | decrypt | 16384 | 168 MB/s | — | — | — | — | — | — |

#### AEAD and hash latency at 64 bytes (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 64 | 215 ns (4.1×) | 91 ns (1.7×) | 111 ns (2.1×) | 116 ns (2.2×) | **53 ns** | — | — |
| AES-128-GCM | decrypt | 64 | 222 ns (6.0×) | 76 ns (2.1×) | 106 ns (2.8×) | 108 ns (2.9×) | **37 ns** | — | — |
| AES-256-GCM | encrypt | 64 | 217 ns (3.7×) | 99 ns (1.7×) | 120 ns (2.1×) | 123 ns (2.1×) | **58 ns** | — | — |
| AES-256-GCM | decrypt | 64 | 236 ns (5.5×) | 86 ns (2.0×) | 113 ns (2.6×) | 114 ns (2.7×) | **43 ns** | — | — |
| ChaCha20-Poly1305 | encrypt | 64 | 447 ns (2.2×) | 200 ns (1.0×) | 411 ns (2.1×) | 391 ns (2.0×) | **200 ns** | — | — |
| ChaCha20-Poly1305 | decrypt | 64 | 427 ns (2.4×) | 200 ns (1.1×) | 400 ns (2.2×) | 385 ns (2.2×) | **179 ns** | — | — |
| SHA-256 | hash | 64 | 372 ns (1.4×) | 277 ns (1.1×) | 300 ns (1.1×) | 280 ns (1.1×) | **262 ns** | — | — |
| SHA-384 | hash | 64 | 191 ns (1.2×) | 165 ns (1.0×) | 184 ns (1.1×) | 168 ns (1.0×) | **164 ns** | — | — |
| SHA-512 | hash | 64 | 186 ns (1.1×) | **165 ns** | 184 ns (1.1×) | 169 ns (1.0×) | 166 ns (1.0×) | — | — |
| SHA3-256 | hash | 64 | 247 ns (1.0×) | 286 ns (1.2×) | 255 ns (1.1×) | 245 ns (1.0×) | **239 ns** | — | — |
| SHA3-384 | hash | 64 | 248 ns (1.0×) | 289 ns (1.2×) | 253 ns (1.1×) | 244 ns (1.0×) | **240 ns** | — | — |
| SHA3-512 | hash | 64 | 248 ns (1.0×) | 291 ns (1.2×) | 253 ns (1.1×) | 243 ns (1.0×) | **240 ns** | — | — |
| AEGIS-128L | encrypt | 64 | 1.9 µs | — | — | — | — | — | — |
| AEGIS-128L | decrypt | 64 | 1.9 µs | — | — | — | — | — | — |
| AEGIS-256 | encrypt | 64 | 2.6 µs | — | — | — | — | — | — |
| AEGIS-256 | decrypt | 64 | 2.6 µs | — | — | — | — | — | — |
| AEGIS-128X2 | encrypt | 64 | 3.6 µs | — | — | — | — | — | — |
| AEGIS-128X2 | decrypt | 64 | 3.6 µs | — | — | — | — | — | — |
| AEGIS-128X4 | encrypt | 64 | 6.7 µs | — | — | — | — | — | — |
| AEGIS-128X4 | decrypt | 64 | 7.0 µs | — | — | — | — | — | — |
| AEGIS-256X2 | encrypt | 64 | 4.5 µs | — | — | — | — | — | — |
| AEGIS-256X2 | decrypt | 64 | 4.5 µs | — | — | — | — | — | — |
| AEGIS-256X4 | encrypt | 64 | 8.5 µs | — | — | — | — | — | — |
| AEGIS-256X4 | decrypt | 64 | 8.6 µs | — | — | — | — | — | — |

#### KDF (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| HKDF-SHA256 | derive | 32 | 1.5 µs (1.3×) | 1.4 µs (1.2×) | 2.5 µs (2.2×) | 2.5 µs (2.2×) | **1.1 µs** | — | — |
| HKDF-SHA384 | derive | 32 | 1.5 µs (1.1×) | 1.6 µs (1.2×) | 2.7 µs (2.0×) | 2.7 µs (2.0×) | **1.3 µs** | — | — |
| SHAKE128 | derive | 32 | **250 ns** | — | 266 ns (1.1×) | 506 ns (2.0×) | — | — | — |
| SHAKE128 | derive | 1024 | 1.7 µs (1.1×) | — | **1.5 µs** | 1.8 µs (1.2×) | — | — | — |
| SHAKE256 | derive | 32 | **252 ns** | — | 265 ns (1.1×) | 502 ns (2.0×) | — | — | — |
| SHAKE256 | derive | 1024 | 1.9 µs (1.1×) | — | **1.7 µs** | 1.9 µs (1.1×) | — | — | — |

### wasm32-wasi (wasmtime 51.0.1, wasip1, simd128)

#### Key exchange / KEMs (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| X25519 | keygen | - | **14.8 µs** | 24.2 µs (1.6×) | 17.3 µs (1.2×) | 17.2 µs (1.2×) | 14.9 µs (1.0×) | — | — |
| X25519 | encap | - | 61.9 µs (1.1×) | 80.7 µs (1.4×) | 56.8 µs (1.0×) | **56.5 µs** | 62.3 µs (1.1×) | — | — |
| X25519 | decap | - | 47.2 µs (1.2×) | 56.6 µs (1.4×) | 40.2 µs (1.0×) | **39.9 µs** | 47.3 µs (1.2×) | — | — |
| P-256 | keygen | - | 63.4 µs (2.7×) | 71.4 µs (3.0×) | 570.4 µs (24.4×) | 571.6 µs (24.4×) | **23.4 µs** | — | — |
| P-256 | encap | - | 321.3 µs (2.1×) | 307.4 µs (2.0×) | 1.14 ms (7.4×) | 1.15 ms (7.5×) | **153.5 µs** | — | — |
| P-256 | decap | - | 257.1 µs (2.0×) | 237.3 µs (1.8×) | 576.7 µs (4.4×) | 580.1 µs (4.5×) | **130.0 µs** | — | — |
| P-384 | keygen | - | 276.8 µs (5.4×) | 247.7 µs (4.9×) | 1.16 ms (22.7×) | 1.17 ms (23.0×) | 90.5 µs (1.8×) | **50.9 µs** | — |
| P-384 | encap | - | 1.48 ms (6.1×) | 1.14 ms (4.7×) | 2.31 ms (9.5×) | 2.33 ms (9.6×) | 502.0 µs (2.1×) | **242.0 µs** | — |
| P-384 | decap | - | 1.21 ms (6.3×) | 891.4 µs (4.6×) | 1.16 ms (6.1×) | 1.17 ms (6.1×) | 407.2 µs (2.1×) | **191.9 µs** | — |
| P-521 | keygen | - | 1.31 ms (10.2×) | **128.3 µs** | 3.70 ms (28.8×) | 3.68 ms (28.7×) | 185.4 µs (1.4×) | — | — |
| P-521 | encap | - | 2.68 ms (4.7×) | **566.9 µs** | 7.39 ms (13.0×) | 7.36 ms (13.0×) | 577.1 µs (1.0×) | — | — |
| P-521 | decap | - | 1.31 ms (3.3×) | 442.6 µs (1.1×) | 3.70 ms (9.4×) | 3.69 ms (9.4×) | **393.1 µs** | — | — |
| ML-KEM-768 | keygen | - | 52.9 µs (2.8×) | 23.1 µs (1.2×) | 32.1 µs (1.7×) | 31.6 µs (1.7×) | **18.9 µs** | — | — |
| ML-KEM-768 | encap | - | 52.0 µs (9.7×) | 21.9 µs (4.1×) | 14.4 µs (2.7×) | 14.4 µs (2.7×) | **5.4 µs** | — | — |
| ML-KEM-768 | decap | - | 69.9 µs (7.6×) | 20.4 µs (2.2×) | 22.5 µs (2.4×) | 22.4 µs (2.4×) | **9.2 µs** | — | — |
| ML-KEM-1024 | keygen | - | 81.3 µs (2.7×) | 33.3 µs (1.1×) | 48.9 µs (1.6×) | 48.4 µs (1.6×) | **30.3 µs** | — | — |
| ML-KEM-1024 | encap | - | 77.6 µs (11.1×) | 31.2 µs (4.5×) | 19.4 µs (2.8×) | 19.3 µs (2.8×) | **7.0 µs** | — | — |
| ML-KEM-1024 | decap | - | 101.4 µs (8.5×) | 30.4 µs (2.6×) | 30.0 µs (2.5×) | 30.0 µs (2.5×) | **11.9 µs** | — | — |
| X448 | keygen | - | 765.2 µs (20.5×) | — | 207.9 µs (5.6×) | 208.1 µs (5.6×) | — | — | **37.3 µs** |
| X448 | encap | - | 1.53 ms (9.9×) | — | 590.9 µs (3.8×) | 587.4 µs (3.8×) | — | — | **155.4 µs** |
| X448 | decap | - | 765.3 µs (6.5×) | — | 381.1 µs (3.2×) | 381.2 µs (3.2×) | — | — | **117.9 µs** |
| MLKEM768-P256 | keygen | - | **117.7 µs** | — | 655.2 µs (5.6×) | 653.9 µs (5.6×) | — | — | — |
| MLKEM768-P256 | encap | - | **374.3 µs** | — | 1.16 ms (3.1×) | 1.16 ms (3.1×) | — | — | — |
| MLKEM768-P256 | decap | - | **328.8 µs** | — | 600.4 µs (1.8×) | 603.6 µs (1.8×) | — | — | — |
| MLKEM768-X25519 | keygen | - | **68.5 µs** | — | 87.0 µs (1.3×) | 85.7 µs (1.3×) | — | — | — |
| MLKEM768-X25519 | encap | - | 114.7 µs (1.6×) | — | 72.1 µs (1.0×) | **71.8 µs** | — | — | — |
| MLKEM768-X25519 | decap | - | 117.7 µs (1.9×) | — | 63.4 µs (1.0×) | **63.0 µs** | — | — | — |
| MLKEM1024-P384 | keygen | - | **359.6 µs** | — | 1.26 ms (3.5×) | 1.28 ms (3.6×) | — | — | — |
| MLKEM1024-P384 | encap | - | **1.56 ms** | — | 2.33 ms (1.5×) | 2.36 ms (1.5×) | — | — | — |
| MLKEM1024-P384 | decap | - | 1.31 ms (1.1×) | — | **1.19 ms** | 1.21 ms (1.0×) | — | — | — |

#### Signatures (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Ed25519 | keygen | - | **15.0 µs** | 24.3 µs (1.6×) | 17.3 µs (1.2×) | 17.3 µs (1.1×) | 15.2 µs (1.0×) | — | — |
| Ed25519 | sign | - | 15.6 µs (1.0×) | 21.1 µs (1.4×) | 16.9 µs (1.1×) | 16.6 µs (1.1×) | **15.5 µs** | — | — |
| Ed25519 | verify | - | **43.2 µs** | 67.6 µs (1.6×) | 47.2 µs (1.1×) | 47.0 µs (1.1×) | 43.2 µs (1.0×) | — | — |
| P-256 | keygen | - | 63.2 µs (2.6×) | 71.0 µs (2.9×) | 576.8 µs (23.7×) | 574.2 µs (23.6×) | **24.3 µs** | — | — |
| P-256 | sign | - | 72.2 µs (1.6×) | 102.0 µs (2.3×) | 612.3 µs (13.9×) | 611.2 µs (13.9×) | **43.9 µs** | — | — |
| P-256 | verify | - | 284.2 µs (2.1×) | 256.8 µs (1.9×) | 460.4 µs (3.4×) | 464.8 µs (3.4×) | **136.3 µs** | — | — |
| P-384 | keygen | - | 275.2 µs (5.4×) | 247.5 µs (4.8×) | 1.15 ms (22.5×) | 1.16 ms (22.7×) | 92.2 µs (1.8×) | **51.1 µs** | — |
| P-384 | sign | - | 290.8 µs (5.0×) | 319.0 µs (5.5×) | 1.24 ms (21.3×) | 1.24 ms (21.2×) | 145.9 µs (2.5×) | **58.2 µs** | — |
| P-384 | verify | - | 1.30 ms (10.8×) | 942.4 µs (7.8×) | 874.0 µs (7.3×) | 879.8 µs (7.3×) | 429.3 µs (3.6×) | **120.4 µs** | — |
| P-521 | keygen | - | 1.38 ms (10.7×) | **128.3 µs** | 3.71 ms (28.9×) | 3.71 ms (28.9×) | 187.2 µs (1.5×) | — | — |
| P-521 | sign | - | 1.33 ms (4.8×) | **277.9 µs** | 3.93 ms (14.1×) | 3.91 ms (14.1×) | 332.0 µs (1.2×) | — | — |
| P-521 | verify | - | 1.40 ms (2.7×) | 603.8 µs (1.2×) | 2.49 ms (4.8×) | 2.50 ms (4.8×) | **520.7 µs** | — | — |
| ML-DSA-44 | keygen | - | 261.9 µs (6.3×) | **41.7 µs** | 74.4 µs (1.8×) | 65.8 µs (1.6×) | 47.9 µs (1.1×) | — | — |
| ML-DSA-44 | sign | - | 916.1 µs (8.4×) | 149.7 µs (1.4×) | 319.1 µs (2.9×) | 253.0 µs (2.3×) | **108.8 µs** | — | — |
| ML-DSA-44 | verify | - | 110.1 µs (7.8×) | 40.0 µs (2.9×) | 73.6 µs (5.2×) | 60.1 µs (4.3×) | **14.0 µs** | — | — |
| ML-DSA-65 | keygen | - | 417.2 µs (5.3×) | **78.4 µs** | 134.2 µs (1.7×) | 119.9 µs (1.5×) | 87.5 µs (1.1×) | — | — |
| ML-DSA-65 | sign | - | 1.48 ms (8.5×) | 231.5 µs (1.3×) | 531.4 µs (3.1×) | 406.9 µs (2.3×) | **173.6 µs** | — | — |
| ML-DSA-65 | verify | - | 160.0 µs (8.9×) | 64.0 µs (3.6×) | 118.6 µs (6.6×) | 98.9 µs (5.5×) | **17.9 µs** | — | — |
| ML-DSA-87 | keygen | - | 620.2 µs (5.7×) | **107.9 µs** | 200.2 µs (1.9×) | 178.9 µs (1.7×) | 126.9 µs (1.2×) | — | — |
| ML-DSA-87 | sign | - | 1.71 ms (9.3×) | 287.3 µs (1.6×) | 627.9 µs (3.4×) | 487.2 µs (2.6×) | **184.4 µs** | — | — |
| ML-DSA-87 | verify | - | 234.5 µs (9.8×) | 105.0 µs (4.4×) | 195.9 µs (8.2×) | 166.7 µs (7.0×) | **23.9 µs** | — | — |
| Ed448 | keygen | - | 723.8 µs (19.2×) | — | 209.1 µs (5.5×) | 209.3 µs (5.5×) | — | — | **37.7 µs** |
| Ed448 | sign | - | 737.6 µs (18.6×) | — | 211.3 µs (5.3×) | 211.1 µs (5.3×) | — | — | **39.7 µs** |
| Ed448 | verify | - | 1.68 ms (14.7×) | — | 418.4 µs (3.7×) | 417.6 µs (3.7×) | — | — | **114.2 µs** |
| Ed25519 | batch-verify (per sig, n=64) | - | 19.2 µs | — | — | — | — | — | — |

#### AEAD and hash throughput at 16 KiB (higher is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 16384 | **254 MB/s** | 94 MB/s (2.7×) | 182 MB/s (1.4×) | 175 MB/s (1.4×) | 146 MB/s (1.7×) | — | — |
| AES-128-GCM | decrypt | 16384 | **254 MB/s** | 94 MB/s (2.7×) | 184 MB/s (1.4×) | 176 MB/s (1.4×) | 145 MB/s (1.7×) | — | — |
| AES-256-GCM | encrypt | 16384 | **213 MB/s** | 72 MB/s (2.9×) | 157 MB/s (1.4×) | 151 MB/s (1.4×) | 112 MB/s (1.9×) | — | — |
| AES-256-GCM | decrypt | 16384 | **213 MB/s** | 72 MB/s (2.9×) | 158 MB/s (1.3×) | 151 MB/s (1.4×) | 112 MB/s (1.9×) | — | — |
| ChaCha20-Poly1305 | encrypt | 16384 | 625 MB/s (1.2×) | **753 MB/s** | 714 MB/s (1.1×) | 715 MB/s (1.1×) | 731 MB/s (1.0×) | — | — |
| ChaCha20-Poly1305 | decrypt | 16384 | 626 MB/s (1.2×) | **752 MB/s** | 716 MB/s (1.1×) | 715 MB/s (1.1×) | 732 MB/s (1.0×) | — | — |
| SHA-256 | hash | 16384 | **594 MB/s** | 515 MB/s (1.2×) | 514 MB/s (1.2×) | 513 MB/s (1.2×) | 547 MB/s (1.1×) | — | — |
| SHA-384 | hash | 16384 | 888 MB/s (1.0×) | **909 MB/s** | 883 MB/s (1.0×) | 889 MB/s (1.0×) | 902 MB/s (1.0×) | — | — |
| SHA-512 | hash | 16384 | 887 MB/s (1.0×) | **910 MB/s** | 888 MB/s (1.0×) | 885 MB/s (1.0×) | 901 MB/s (1.0×) | — | — |
| SHA3-256 | hash | 16384 | 249 MB/s (2.7×) | 647 MB/s (1.0×) | 393 MB/s (1.7×) | 389 MB/s (1.7×) | **676 MB/s** | — | — |
| SHA3-384 | hash | 16384 | 189 MB/s (2.8×) | 496 MB/s (1.0×) | 309 MB/s (1.7×) | 306 MB/s (1.7×) | **519 MB/s** | — | — |
| SHA3-512 | hash | 16384 | 132 MB/s (2.7×) | 344 MB/s (1.1×) | 220 MB/s (1.6×) | 219 MB/s (1.7×) | **362 MB/s** | — | — |
| AEGIS-128L | encrypt | 16384 | 325 MB/s | — | — | — | — | — | — |
| AEGIS-128L | decrypt | 16384 | 331 MB/s | — | — | — | — | — | — |
| AEGIS-256 | encrypt | 16384 | 224 MB/s | — | — | — | — | — | — |
| AEGIS-256 | decrypt | 16384 | 222 MB/s | — | — | — | — | — | — |
| AEGIS-128X2 | encrypt | 16384 | 307 MB/s | — | — | — | — | — | — |
| AEGIS-128X2 | decrypt | 16384 | 306 MB/s | — | — | — | — | — | — |
| AEGIS-128X4 | encrypt | 16384 | 291 MB/s | — | — | — | — | — | — |
| AEGIS-128X4 | decrypt | 16384 | 292 MB/s | — | — | — | — | — | — |
| AEGIS-256X2 | encrypt | 16384 | 213 MB/s | — | — | — | — | — | — |
| AEGIS-256X2 | decrypt | 16384 | 213 MB/s | — | — | — | — | — | — |
| AEGIS-256X4 | encrypt | 16384 | 201 MB/s | — | — | — | — | — | — |
| AEGIS-256X4 | decrypt | 16384 | 202 MB/s | — | — | — | — | — | — |

#### AEAD and hash latency at 64 bytes (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 64 | 658 ns (1.1×) | 1.1 µs (1.9×) | **589 ns** | 607 ns (1.0×) | 698 ns (1.2×) | — | — |
| AES-128-GCM | decrypt | 64 | 657 ns (1.1×) | 1.1 µs (1.8×) | **596 ns** | 614 ns (1.0×) | 699 ns (1.2×) | — | — |
| AES-256-GCM | encrypt | 64 | 821 ns (1.2×) | 1.4 µs (2.1×) | **660 ns** | 681 ns (1.0×) | 894 ns (1.4×) | — | — |
| AES-256-GCM | decrypt | 64 | 818 ns (1.2×) | 1.4 µs (2.1×) | **666 ns** | 689 ns (1.0×) | 895 ns (1.3×) | — | — |
| ChaCha20-Poly1305 | encrypt | 64 | **231 ns** | 248 ns (1.1×) | 336 ns (1.5×) | 332 ns (1.4×) | 275 ns (1.2×) | — | — |
| ChaCha20-Poly1305 | decrypt | 64 | **236 ns** | 246 ns (1.0×) | 341 ns (1.4×) | 333 ns (1.4×) | 279 ns (1.2×) | — | — |
| SHA-256 | hash | 64 | **232 ns** | 279 ns (1.2×) | 310 ns (1.3×) | 298 ns (1.3×) | 255 ns (1.1×) | — | — |
| SHA-384 | hash | 64 | 172 ns (1.0×) | **164 ns** | 193 ns (1.2×) | 186 ns (1.1×) | 165 ns (1.0×) | — | — |
| SHA-512 | hash | 64 | 169 ns (1.0×) | **165 ns** | 193 ns (1.2×) | 186 ns (1.1×) | 166 ns (1.0×) | — | — |
| SHA3-256 | hash | 64 | 556 ns (2.3×) | 294 ns (1.2×) | 408 ns (1.7×) | 404 ns (1.7×) | **241 ns** | — | — |
| SHA3-384 | hash | 64 | 554 ns (2.3×) | 295 ns (1.2×) | 398 ns (1.7×) | 395 ns (1.6×) | **240 ns** | — | — |
| SHA3-512 | hash | 64 | 553 ns (2.3×) | 290 ns (1.2×) | 390 ns (1.6×) | 385 ns (1.6×) | **238 ns** | — | — |
| AEGIS-128L | encrypt | 64 | 1.9 µs | — | — | — | — | — | — |
| AEGIS-128L | decrypt | 64 | 1.9 µs | — | — | — | — | — | — |
| AEGIS-256 | encrypt | 64 | 2.0 µs | — | — | — | — | — | — |
| AEGIS-256 | decrypt | 64 | 2.0 µs | — | — | — | — | — | — |
| AEGIS-128X2 | encrypt | 64 | 3.6 µs | — | — | — | — | — | — |
| AEGIS-128X2 | decrypt | 64 | 3.6 µs | — | — | — | — | — | — |
| AEGIS-128X4 | encrypt | 64 | 7.1 µs | — | — | — | — | — | — |
| AEGIS-128X4 | decrypt | 64 | 7.1 µs | — | — | — | — | — | — |
| AEGIS-256X2 | encrypt | 64 | 3.7 µs | — | — | — | — | — | — |
| AEGIS-256X2 | decrypt | 64 | 3.7 µs | — | — | — | — | — | — |
| AEGIS-256X4 | encrypt | 64 | 7.2 µs | — | — | — | — | — | — |
| AEGIS-256X4 | decrypt | 64 | 7.2 µs | — | — | — | — | — | — |

#### KDF (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| HKDF-SHA256 | derive | 32 | **961 ns** | 1.3 µs (1.4×) | 2.3 µs (2.4×) | 2.0 µs (2.1×) | 1.1 µs (1.2×) | — | — |
| HKDF-SHA384 | derive | 32 | **1.3 µs** | 1.5 µs (1.1×) | 2.5 µs (1.9×) | 2.2 µs (1.7×) | 1.4 µs (1.1×) | — | — |
| SHAKE128 | derive | 32 | 569 ns (1.3×) | — | 429 ns (1.0×) | **424 ns** | — | — | — |
| SHAKE128 | derive | 1024 | 3.8 µs (1.5×) | — | 2.5 µs (1.0×) | **2.5 µs** | — | — | — |
| SHAKE256 | derive | 32 | 569 ns (1.4×) | — | 418 ns (1.0×) | **414 ns** | — | — | — |
| SHAKE256 | derive | 1024 | 4.4 µs (1.6×) | — | **2.8 µs** | 2.8 µs (1.0×) | — | — | — |

### wasm32-browser (headless Chromium 159, Web Worker, simd128)

#### Key exchange / KEMs (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| X25519 | keygen | - | 14.6 µs (1.0×) | 19.4 µs (1.3×) | 15.7 µs (1.1×) | 15.6 µs (1.1×) | **14.5 µs** | — | — |
| X25519 | encap | - | 56.1 µs (1.1×) | 58.0 µs (1.1×) | 51.6 µs (1.0×) | **51.4 µs** | 55.9 µs (1.1×) | — | — |
| X25519 | decap | - | 41.2 µs (1.1×) | 39.2 µs (1.1×) | 36.2 µs (1.0×) | **36.0 µs** | 41.1 µs (1.1×) | — | — |
| P-256 | keygen | - | 75.3 µs (3.3×) | 65.1 µs (2.9×) | 498.0 µs (22.0×) | 495.2 µs (21.9×) | **22.6 µs** | — | — |
| P-256 | encap | - | 380.7 µs (2.7×) | 277.5 µs (2.0×) | 991.7 µs (7.0×) | 988.2 µs (7.0×) | **140.9 µs** | — | — |
| P-256 | decap | - | 306.3 µs (2.6×) | 216.3 µs (1.8×) | 503.9 µs (4.2×) | 501.6 µs (4.2×) | **118.7 µs** | — | — |
| P-384 | keygen | - | 293.3 µs (6.0×) | 213.2 µs (4.3×) | 1.04 ms (21.1×) | 1.03 ms (20.9×) | 81.1 µs (1.7×) | **49.0 µs** | — |
| P-384 | encap | - | 1.56 ms (6.7×) | 971.3 µs (4.2×) | 2.07 ms (8.9×) | 2.06 ms (8.8×) | 432.5 µs (1.9×) | **233.1 µs** | — |
| P-384 | decap | - | 1.27 ms (6.9×) | 756.8 µs (4.1×) | 1.04 ms (5.7×) | 1.03 ms (5.7×) | 352.3 µs (1.9×) | **183.0 µs** | — |
| P-521 | keygen | - | 1.29 ms (11.7×) | **110.2 µs** | 3.45 ms (31.3×) | 3.45 ms (31.3×) | 158.4 µs (1.4×) | — | — |
| P-521 | encap | - | 2.67 ms (5.5×) | **487.9 µs** | 6.89 ms (14.1×) | 6.89 ms (14.1×) | 513.6 µs (1.1×) | — | — |
| P-521 | decap | - | 1.29 ms (3.6×) | 378.5 µs (1.1×) | 3.45 ms (9.7×) | 3.44 ms (9.7×) | **356.7 µs** | — | — |
| ML-KEM-768 | keygen | - | 47.0 µs (2.9×) | 21.3 µs (1.3×) | 28.5 µs (1.7×) | 28.1 µs (1.7×) | **16.5 µs** | — | — |
| ML-KEM-768 | encap | - | 45.5 µs (8.9×) | 20.8 µs (4.1×) | 12.9 µs (2.5×) | 13.0 µs (2.5×) | **5.1 µs** | — | — |
| ML-KEM-768 | decap | - | 61.3 µs (7.4×) | 18.4 µs (2.2×) | 20.5 µs (2.5×) | 20.5 µs (2.5×) | **8.2 µs** | — | — |
| ML-KEM-1024 | keygen | - | 71.9 µs (2.7×) | 30.7 µs (1.2×) | 43.5 µs (1.7×) | 43.0 µs (1.6×) | **26.2 µs** | — | — |
| ML-KEM-1024 | encap | - | 67.5 µs (10.2×) | 27.9 µs (4.2×) | 17.1 µs (2.6×) | 17.1 µs (2.6×) | **6.6 µs** | — | — |
| ML-KEM-1024 | decap | - | 87.8 µs (8.2×) | 26.9 µs (2.5×) | 27.0 µs (2.5×) | 27.0 µs (2.5×) | **10.7 µs** | — | — |
| X448 | keygen | - | 859.3 µs (22.5×) | — | 245.1 µs (6.4×) | 244.7 µs (6.4×) | — | — | **38.2 µs** |
| X448 | encap | - | 1.72 ms (10.8×) | — | 561.6 µs (3.5×) | 562.2 µs (3.5×) | — | — | **158.9 µs** |
| X448 | decap | - | 860.3 µs (7.1×) | — | 317.1 µs (2.6×) | 317.8 µs (2.6×) | — | — | **120.7 µs** |
| MLKEM768-P256 | keygen | - | **123.2 µs** | — | 569.1 µs (4.6×) | 567.1 µs (4.6×) | — | — | — |
| MLKEM768-P256 | encap | - | **426.9 µs** | — | 1.00 ms (2.4×) | 1.00 ms (2.3×) | — | — | — |
| MLKEM768-P256 | decap | - | **368.0 µs** | — | 522.5 µs (1.4×) | 522.9 µs (1.4×) | — | — | — |
| MLKEM768-X25519 | keygen | - | **61.9 µs** | — | 78.8 µs (1.3×) | 78.1 µs (1.3×) | — | — | — |
| MLKEM768-X25519 | encap | - | 101.9 µs (1.6×) | — | 65.4 µs (1.0×) | **65.3 µs** | — | — | — |
| MLKEM768-X25519 | decap | - | 103.6 µs (1.8×) | — | 57.6 µs (1.0×) | **57.4 µs** | — | — | — |
| MLKEM1024-P384 | keygen | - | **365.4 µs** | — | 1.13 ms (3.1×) | 1.13 ms (3.1×) | — | — | — |
| MLKEM1024-P384 | encap | - | **1.63 ms** | — | 2.09 ms (1.3×) | 2.15 ms (1.3×) | — | — | — |
| MLKEM1024-P384 | decap | - | 1.36 ms (1.3×) | — | 1.07 ms (1.0×) | **1.06 ms** | — | — | — |

#### Signatures (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Ed25519 | keygen | - | **14.8 µs** | 19.4 µs (1.3×) | 15.8 µs (1.1×) | 15.8 µs (1.1×) | 14.8 µs (1.0×) | — | — |
| Ed25519 | sign | - | 15.2 µs (1.0×) | 16.2 µs (1.1×) | 15.7 µs (1.1×) | 15.5 µs (1.0×) | **14.8 µs** | — | — |
| Ed25519 | verify | - | 36.4 µs (1.0×) | 48.8 µs (1.3×) | 42.7 µs (1.2×) | 42.7 µs (1.2×) | **36.2 µs** | — | — |
| P-256 | keygen | - | 75.2 µs (3.2×) | 65.0 µs (2.8×) | 495.7 µs (21.2×) | 495.1 µs (21.2×) | **23.4 µs** | — | — |
| P-256 | sign | - | 84.6 µs (2.0×) | 94.6 µs (2.2×) | 531.9 µs (12.6×) | 529.9 µs (12.6×) | **42.1 µs** | — | — |
| P-256 | verify | - | 336.5 µs (2.7×) | 234.0 µs (1.9×) | 395.0 µs (3.2×) | 388.6 µs (3.1×) | **124.2 µs** | — | — |
| P-384 | keygen | - | 291.6 µs (6.0×) | 210.9 µs (4.3×) | 1.04 ms (21.2×) | 1.03 ms (20.9×) | 81.9 µs (1.7×) | **49.0 µs** | — |
| P-384 | sign | - | 308.4 µs (5.5×) | 278.0 µs (5.0×) | 1.12 ms (20.0×) | 1.11 ms (19.8×) | 130.9 µs (2.3×) | **56.0 µs** | — |
| P-384 | verify | - | 1.37 ms (11.9×) | 800.2 µs (7.0×) | 791.9 µs (6.9×) | 792.3 µs (6.9×) | 366.9 µs (3.2×) | **114.8 µs** | — |
| P-521 | keygen | - | 1.38 ms (12.6×) | **109.7 µs** | 3.45 ms (31.4×) | 3.44 ms (31.4×) | 159.7 µs (1.5×) | — | — |
| P-521 | sign | - | 1.32 ms (5.2×) | **253.5 µs** | 3.66 ms (14.4×) | 3.66 ms (14.4×) | 286.5 µs (1.1×) | — | — |
| P-521 | verify | - | 1.40 ms (3.0×) | 532.0 µs (1.1×) | 2.30 ms (4.9×) | 2.31 ms (4.9×) | **469.2 µs** | — | — |
| ML-DSA-44 | keygen | - | 263.9 µs (6.8×) | **38.9 µs** | 72.7 µs (1.9×) | 60.9 µs (1.6×) | 42.6 µs (1.1×) | — | — |
| ML-DSA-44 | sign | - | 931.0 µs (8.9×) | 142.7 µs (1.4×) | 348.3 µs (3.3×) | 271.6 µs (2.6×) | **104.9 µs** | — | — |
| ML-DSA-44 | verify | - | 117.0 µs (8.9×) | 37.9 µs (2.9×) | 73.7 µs (5.6×) | 56.8 µs (4.3×) | **13.2 µs** | — | — |
| ML-DSA-65 | keygen | - | 418.1 µs (5.8×) | **72.1 µs** | 134.2 µs (1.9×) | 116.5 µs (1.6×) | 77.6 µs (1.1×) | — | — |
| ML-DSA-65 | sign | - | 1.57 ms (9.8×) | 227.3 µs (1.4×) | 533.0 µs (3.3×) | 429.5 µs (2.7×) | **160.9 µs** | — | — |
| ML-DSA-65 | verify | - | 172.4 µs (10.1×) | 60.1 µs (3.5×) | 116.8 µs (6.8×) | 92.3 µs (5.4×) | **17.2 µs** | — | — |
| ML-DSA-87 | keygen | - | 605.9 µs (6.1×) | **99.2 µs** | 194.1 µs (2.0×) | 165.4 µs (1.7×) | 109.7 µs (1.1×) | — | — |
| ML-DSA-87 | sign | - | 1.84 ms (10.3×) | 279.3 µs (1.6×) | 652.5 µs (3.7×) | 510.7 µs (2.9×) | **178.0 µs** | — | — |
| ML-DSA-87 | verify | - | 251.5 µs (10.9×) | 97.8 µs (4.2×) | 190.9 µs (8.3×) | 154.1 µs (6.7×) | **23.1 µs** | — | — |
| Ed448 | keygen | - | 798.3 µs (20.7×) | — | 247.2 µs (6.4×) | 245.6 µs (6.4×) | — | — | **38.6 µs** |
| Ed448 | sign | - | 813.9 µs (20.5×) | — | 248.3 µs (6.2×) | 247.4 µs (6.2×) | — | — | **39.8 µs** |
| Ed448 | verify | - | 1.87 ms (16.2×) | — | 345.0 µs (3.0×) | 349.2 µs (3.0×) | — | — | **115.5 µs** |
| Ed25519 | batch-verify (per sig, n=64) | - | 16.7 µs | — | — | — | — | — | — |

#### AEAD and hash throughput at 16 KiB (higher is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 16384 | **235 MB/s** | 104 MB/s (2.2×) | 170 MB/s (1.4×) | 170 MB/s (1.4×) | 151 MB/s (1.6×) | — | — |
| AES-128-GCM | decrypt | 16384 | **235 MB/s** | 104 MB/s (2.3×) | 170 MB/s (1.4×) | 170 MB/s (1.4×) | 151 MB/s (1.6×) | — | — |
| AES-256-GCM | encrypt | 16384 | **200 MB/s** | 81 MB/s (2.5×) | 146 MB/s (1.4×) | 146 MB/s (1.4×) | 116 MB/s (1.7×) | — | — |
| AES-256-GCM | decrypt | 16384 | **201 MB/s** | 81 MB/s (2.5×) | 146 MB/s (1.4×) | 146 MB/s (1.4×) | 115 MB/s (1.8×) | — | — |
| ChaCha20-Poly1305 | encrypt | 16384 | 743 MB/s (1.1×) | **796 MB/s** | 708 MB/s (1.1×) | 714 MB/s (1.1×) | 762 MB/s (1.0×) | — | — |
| ChaCha20-Poly1305 | decrypt | 16384 | 743 MB/s (1.1×) | **782 MB/s** | 712 MB/s (1.1×) | 714 MB/s (1.1×) | 762 MB/s (1.0×) | — | — |
| SHA-256 | hash | 16384 | **582 MB/s** | 527 MB/s (1.1×) | 530 MB/s (1.1×) | 529 MB/s (1.1×) | 535 MB/s (1.1×) | — | — |
| SHA-384 | hash | 16384 | 860 MB/s (1.0×) | **898 MB/s** | 862 MB/s (1.0×) | 868 MB/s (1.0×) | 874 MB/s (1.0×) | — | — |
| SHA-512 | hash | 16384 | 858 MB/s (1.0×) | **893 MB/s** | 860 MB/s (1.0×) | 868 MB/s (1.0×) | 873 MB/s (1.0×) | — | — |
| SHA3-256 | hash | 16384 | 318 MB/s (2.6×) | 708 MB/s (1.2×) | 444 MB/s (1.9×) | 442 MB/s (1.9×) | **836 MB/s** | — | — |
| SHA3-384 | hash | 16384 | 245 MB/s (2.6×) | 546 MB/s (1.2×) | 350 MB/s (1.8×) | 350 MB/s (1.8×) | **642 MB/s** | — | — |
| SHA3-512 | hash | 16384 | 170 MB/s (2.6×) | 379 MB/s (1.2×) | 253 MB/s (1.8×) | 252 MB/s (1.8×) | **446 MB/s** | — | — |
| AEGIS-128L | encrypt | 16384 | 387 MB/s | — | — | — | — | — | — |
| AEGIS-128L | decrypt | 16384 | 387 MB/s | — | — | — | — | — | — |
| AEGIS-256 | encrypt | 16384 | 263 MB/s | — | — | — | — | — | — |
| AEGIS-256 | decrypt | 16384 | 263 MB/s | — | — | — | — | — | — |
| AEGIS-128X2 | encrypt | 16384 | 368 MB/s | — | — | — | — | — | — |
| AEGIS-128X2 | decrypt | 16384 | 368 MB/s | — | — | — | — | — | — |
| AEGIS-128X4 | encrypt | 16384 | 344 MB/s | — | — | — | — | — | — |
| AEGIS-128X4 | decrypt | 16384 | 349 MB/s | — | — | — | — | — | — |
| AEGIS-256X2 | encrypt | 16384 | 250 MB/s | — | — | — | — | — | — |
| AEGIS-256X2 | decrypt | 16384 | 253 MB/s | — | — | — | — | — | — |
| AEGIS-256X4 | encrypt | 16384 | 243 MB/s | — | — | — | — | — | — |
| AEGIS-256X4 | decrypt | 16384 | 243 MB/s | — | — | — | — | — | — |

#### AEAD and hash latency at 64 bytes (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 64 | 667 ns (1.2×) | 987 ns (1.8×) | **548 ns** | 559 ns (1.0×) | 682 ns (1.2×) | — | — |
| AES-128-GCM | decrypt | 64 | 675 ns (1.2×) | 993 ns (1.7×) | **570 ns** | 576 ns (1.0×) | 681 ns (1.2×) | — | — |
| AES-256-GCM | encrypt | 64 | 832 ns (1.3×) | 1.3 µs (2.0×) | **631 ns** | 638 ns (1.0×) | 870 ns (1.4×) | — | — |
| AES-256-GCM | decrypt | 64 | 836 ns (1.3×) | 1.3 µs (2.0×) | **648 ns** | 652 ns (1.0×) | 866 ns (1.3×) | — | — |
| ChaCha20-Poly1305 | encrypt | 64 | **198 ns** | 210 ns (1.1×) | 283 ns (1.4×) | 275 ns (1.4×) | 233 ns (1.2×) | — | — |
| ChaCha20-Poly1305 | decrypt | 64 | **205 ns** | 212 ns (1.0×) | 288 ns (1.4×) | 282 ns (1.4×) | 235 ns (1.2×) | — | — |
| SHA-256 | hash | 64 | **230 ns** | 261 ns (1.1×) | 270 ns (1.2×) | 268 ns (1.2×) | 257 ns (1.1×) | — | — |
| SHA-384 | hash | 64 | 175 ns (1.0×) | **168 ns** | 176 ns (1.1×) | 175 ns (1.0×) | 169 ns (1.0×) | — | — |
| SHA-512 | hash | 64 | 170 ns (1.0×) | **163 ns** | 178 ns (1.1×) | 177 ns (1.1×) | 169 ns (1.0×) | — | — |
| SHA3-256 | hash | 64 | 437 ns (2.3×) | 268 ns (1.4×) | 347 ns (1.8×) | 348 ns (1.8×) | **194 ns** | — | — |
| SHA3-384 | hash | 64 | 433 ns (2.2×) | 266 ns (1.4×) | 339 ns (1.7×) | 341 ns (1.8×) | **195 ns** | — | — |
| SHA3-512 | hash | 64 | 437 ns (2.3×) | 266 ns (1.4×) | 333 ns (1.8×) | 333 ns (1.8×) | **188 ns** | — | — |
| AEGIS-128L | encrypt | 64 | 1.6 µs | — | — | — | — | — | — |
| AEGIS-128L | decrypt | 64 | 1.6 µs | — | — | — | — | — | — |
| AEGIS-256 | encrypt | 64 | 1.7 µs | — | — | — | — | — | — |
| AEGIS-256 | decrypt | 64 | 1.7 µs | — | — | — | — | — | — |
| AEGIS-128X2 | encrypt | 64 | 3.0 µs | — | — | — | — | — | — |
| AEGIS-128X2 | decrypt | 64 | 3.0 µs | — | — | — | — | — | — |
| AEGIS-128X4 | encrypt | 64 | 6.0 µs | — | — | — | — | — | — |
| AEGIS-128X4 | decrypt | 64 | 6.0 µs | — | — | — | — | — | — |
| AEGIS-256X2 | encrypt | 64 | 3.1 µs | — | — | — | — | — | — |
| AEGIS-256X2 | decrypt | 64 | 3.1 µs | — | — | — | — | — | — |
| AEGIS-256X4 | encrypt | 64 | 5.9 µs | — | — | — | — | — | — |
| AEGIS-256X4 | decrypt | 64 | 5.9 µs | — | — | — | — | — | — |

#### KDF (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind | p384-rs | ed448-rs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| HKDF-SHA256 | derive | 32 | **980 ns** | 1.2 µs (1.2×) | 1.9 µs (1.9×) | 1.7 µs (1.7×) | 1.1 µs (1.1×) | — | — |
| HKDF-SHA384 | derive | 32 | **1.3 µs** | 1.4 µs (1.1×) | 2.1 µs (1.6×) | 1.9 µs (1.5×) | 1.4 µs (1.1×) | — | — |
| SHAKE128 | derive | 32 | 443 ns (1.2×) | — | 362 ns (1.0×) | **361 ns** | — | — | — |
| SHAKE128 | derive | 1024 | 3.0 µs (1.4×) | — | 2.2 µs (1.0×) | **2.2 µs** | — | — | — |
| SHAKE256 | derive | 32 | 444 ns (1.3×) | — | 352 ns (1.0×) | **351 ns** | — | — | — |
| SHAKE256 | derive | 1024 | 3.4 µs (1.4×) | — | **2.4 µs** | 2.4 µs (1.0×) | — | — | — |

