# crypto-perf-test — results

Run on 2026-12-07 on one Apple M4 Pro (macOS, OrbStack Docker engine). 20 target × library
combinations, 1,916 measurements. Every benchmark ran alone (global lock, no builds running);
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

The hybrid KEMs follow draft-irtf-cfrg-concrete-hybrid-kems-04. They are built by one generic
implementation (`tool/src/hybrid.rs`) on top of each library's own ML-KEM, ECDH and SHA3/SHAKE, and
are verified against the draft's vectors. Rind's native X-Wing was not used.

## Key findings

### Native aarch64
- **Rind is the fastest library on most rows**: every ECDH and ECDSA curve, Ed25519, ML-KEM
  encap/decap, ML-DSA sign, AES-GCM (~10 GB/s) and ChaCha20-Poly1305 (~2.9 GB/s). Its ML-DSA
  *verify* and ML-KEM-1024 *encap* leads are inflated by key caching (see caveats).
  Without the cache its ML-DSA-65 verify is ~17.5 µs, about the same as aws-lc-rs (20.8 µs).
- **aws-lc-rs** is consistently a close second (often 1.1–1.5× Rind). It wins ML-KEM and ML-DSA
  *keygen*. It is the most balanced of the C-backed libraries.
- **OpenSSL has fast aarch64 code only for P-256.** P-384 and P-521 are 5–30× slower than
  Rind/aws-lc-rs (P-521 ECDH encap 1.8–1.9 ms vs 140 µs). The MLKEM1024-P384 hybrid inherits this.
  OpenSSL is the fastest X448/Ed448 implementation, about 2–6× faster than RustCrypto.
- **OpenSSL 4.1.1 vs 3.5.10:** they are identical everywhere except **ML-DSA, where 4.1.1 is
  ~2–2.5× faster** (ML-DSA-65 sign 205 vs 512 µs, verify 45 vs 91 µs). HKDF is also ~30% faster.
- **RustCrypto** is the slowest public-key implementation natively: P-curves 4–10×, ML-KEM 4–11×
  and ML-DSA 6–12× the best. It is competitive on hashes and wins HKDF and SHAKE (lowest per-call
  overhead). Its batch Ed25519 verify (9.5 µs/sig) beats every single verify except Rind's.
- **SHA-2 is a tie.** All five libraries use the SHA-2 instructions and get ~3.0 GB/s for SHA-256.
  Rind's SHA-3 is ~1.5× slower than the others.
- **AEGIS (RustCrypto/libaegis only)** reaches ~16–17 GB/s for AEGIS-128L, 1.7× AES-128-GCM's best.
  The X2/X4 variants are *slower* than 128L on this 128-bit-NEON core, as expected.
- **Hybrids:** on NIST curves the classical half dominates the cost (MLKEM768-P256 with RustCrypto
  ~230 µs vs ~47 µs with OpenSSL, almost all of it in P-256). MLKEM768-X25519 costs about
  ML-KEM + X25519 in every library.

### wasm32 (WASI and browser)
- **No AES hardware on wasm.** AES-GCM drops to 65–240 MB/s, and ChaCha20-Poly1305 (590–735 MB/s)
  becomes 2.4–10× faster than AES-GCM in every library. RustCrypto has the fastest software AES on
  wasm; aws-lc-rs's portable AES is the slowest (~90 MB/s).
- **Rind's ML-KEM barely slows down on wasm** (ML-KEM-768 encap 5.6 µs on WASI vs 4.8 µs native).
  On both wasm targets, Rind is the fastest library for ML-KEM, ML-DSA sign/verify, P-256 and P-384,
  even with its portable 32-bit-limb backend (see the wide-arithmetic caveat).
  aws-lc-rs wins ML-DSA keygen and most P-521 operations. X25519/Ed25519 are close to a tie between
  Rind, RustCrypto and OpenSSL.
- **OpenSSL on wasm (no asm) loses its P-256 assembly** and falls back to generic bignum code. P-256
  becomes 14–55× slower than native and slower than RustCrypto, aws-lc-rs and Rind on wasm. Its
  ML-KEM and X448/Ed448 stay competitive.
- **The browser is ~10% faster than wasmtime** on identical code: the median browser/WASI time ratio
  is 0.88 (RustCrypto), 0.90 (aws-lc-rs), 0.91–0.92 (OpenSSL) and 0.95 (Rind). The exceptions are SHA-3/Keccak, 20–30%
  faster in V8, and some prime-field EC (P-256, X448/Ed448), 10–20% slower in V8.
- Typical wasm slowdown vs native: 1–4× for X25519, ML-KEM and SHA-3; 2–9× for P-curves in the
  Rust libraries; ~6× for SHA-256; 20–100× for AES-GCM.

### amd64 (emulated, Rosetta 2) — use with care
- Library ordering mostly matches aarch64: Rind ≥ aws-lc-rs > OpenSSL > RustCrypto for public-key
  operations, except that OpenSSL's P-384/P-521 are again the slowest.
- **SHA-256 is capped at ~470 MB/s for every library** (no SHA-NI under Rosetta), so it ends up
  slower than SHA-512.
- **AES is penalised unevenly.** RustCrypto AES-GCM falls to ~570 MB/s (6–10× slower than the others),
  while aws-lc-rs/OpenSSL reach ~3.7 GB/s and Rind ~5.9 GB/s. libaegis AEGIS is 45–73× slower than
  native. Do not use the amd64 column to rank AES-based AEADs.
- aws-lc-rs ML-KEM/ML-DSA lose their AVX2 code paths (3–4× slower than native).

## Caveats (read before quoting a number)
1. **Rind caches expanded keys.** ML-DSA `VerifyingKey` caches A and t1 in NTT form from its second
   verify on, and the `KeyPair` caches its expanded secret at keygen. Rind's ML-KEM-1024 encapsulation
   key caches its decoded form and H(ek); its ML-KEM-768 path does not. `cpt` creates keys once, outside the
   timed loop, so Rind's ML-DSA verify (3.9/4.7/6.2 µs) and ML-KEM-1024 encap are "warm key"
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
10. RustCrypto's `library_version` field in the JSONL shows only the first crate (x25519-dalek); see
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

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| X25519 | keygen | - | 7.9 µs (2.0×) | 5.3 µs (1.3×) | 13.1 µs (3.3×) | 12.8 µs (3.2×) | **4.0 µs** |
| X25519 | encap | - | 29.7 µs (1.8×) | 21.8 µs (1.3×) | 30.9 µs (1.9×) | 30.8 µs (1.9×) | **16.5 µs** |
| X25519 | decap | - | 21.7 µs (1.7×) | 16.5 µs (1.3×) | 18.5 µs (1.5×) | 18.4 µs (1.5×) | **12.5 µs** |
| P-256 | keygen | - | 36.1 µs (7.3×) | 5.6 µs (1.1×) | 11.1 µs (2.2×) | 10.8 µs (2.2×) | **5.0 µs** |
| P-256 | encap | - | 205.9 µs (7.9×) | 36.1 µs (1.4×) | 39.8 µs (1.5×) | 37.4 µs (1.4×) | **25.9 µs** |
| P-256 | decap | - | 170.5 µs (8.2×) | 30.6 µs (1.5×) | 32.8 µs (1.6×) | 30.2 µs (1.5×) | **20.7 µs** |
| P-384 | keygen | - | 100.4 µs (7.5×) | 36.2 µs (2.7×) | 402.5 µs (29.9×) | 403.2 µs (30.0×) | **13.4 µs** |
| P-384 | encap | - | 522.6 µs (6.0×) | 137.0 µs (1.6×) | 804.8 µs (9.2×) | 804.8 µs (9.2×) | **87.8 µs** |
| P-384 | decap | - | 419.7 µs (5.6×) | 100.4 µs (1.3×) | 410.7 µs (5.5×) | 410.9 µs (5.5×) | **74.6 µs** |
| P-521 | keygen | - | 331.1 µs (10.6×) | 65.9 µs (2.1×) | 955.2 µs (30.5×) | 900.0 µs (28.7×) | **31.4 µs** |
| P-521 | encap | - | 711.2 µs (5.1×) | 257.1 µs (1.8×) | 1.91 ms (13.6×) | 1.79 ms (12.8×) | **140.5 µs** |
| P-521 | decap | - | 367.3 µs (3.6×) | 196.8 µs (2.0×) | 951.0 µs (9.4×) | 909.5 µs (9.0×) | **100.8 µs** |
| ML-KEM-768 | keygen | - | 25.9 µs (4.0×) | **6.6 µs** | 17.1 µs (2.6×) | 16.7 µs (2.5×) | 8.4 µs (1.3×) |
| ML-KEM-768 | encap | - | 25.6 µs (5.3×) | 6.7 µs (1.4×) | 7.8 µs (1.6×) | 7.7 µs (1.6×) | **4.8 µs** |
| ML-KEM-768 | decap | - | 34.5 µs (6.5×) | 7.8 µs (1.5×) | 12.6 µs (2.4×) | 12.5 µs (2.4×) | **5.3 µs** |
| ML-KEM-1024 | keygen | - | 39.5 µs (4.3×) | **9.3 µs** | 25.7 µs (2.8×) | 25.3 µs (2.7×) | 12.4 µs (1.3×) |
| ML-KEM-1024 | encap | - | 37.5 µs (11.5×) | 9.7 µs (3.0×) | 10.1 µs (3.1×) | 10.1 µs (3.1×) | **3.3 µs** |
| ML-KEM-1024 | decap | - | 48.9 µs (7.3×) | 11.4 µs (1.7×) | 16.4 µs (2.5×) | 16.3 µs (2.4×) | **6.7 µs** |
| X448 | keygen | - | 233.0 µs (2.2×) | — | **107.5 µs** | 108.5 µs (1.0×) | — |
| X448 | encap | - | 463.8 µs (2.5×) | — | **186.2 µs** | 187.7 µs (1.0×) | — |
| X448 | decap | - | 232.3 µs (2.9×) | — | 79.8 µs (1.0×) | **79.5 µs** | — |
| MLKEM768-P256 | keygen | - | 62.5 µs (1.2×) | — | 57.9 µs (1.1×) | **52.3 µs** | — |
| MLKEM768-P256 | encap | - | 232.9 µs (5.0×) | — | 48.6 µs (1.0×) | **46.5 µs** | — |
| MLKEM768-P256 | decap | - | 205.6 µs (4.7×) | — | 45.6 µs (1.0×) | **43.5 µs** | — |
| MLKEM768-X25519 | keygen | - | **34.3 µs** | — | 52.2 µs (1.5×) | 51.0 µs (1.5×) | — |
| MLKEM768-X25519 | encap | - | 55.9 µs (1.4×) | — | **39.2 µs** | 39.2 µs (1.0×) | — |
| MLKEM768-X25519 | decap | - | 56.4 µs (1.8×) | — | 31.6 µs (1.0×) | **31.4 µs** | — |
| MLKEM1024-P384 | keygen | - | **141.0 µs** | — | 471.7 µs (3.3×) | 473.1 µs (3.4×) | — |
| MLKEM1024-P384 | encap | - | **558.5 µs** | — | 812.7 µs (1.5×) | 820.9 µs (1.5×) | — |
| MLKEM1024-P384 | decap | - | 467.2 µs (1.1×) | — | **424.2 µs** | 427.1 µs (1.0×) | — |

#### Signatures (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| Ed25519 | keygen | - | 8.1 µs (2.0×) | 5.5 µs (1.4×) | 13.1 µs (3.2×) | 13.0 µs (3.2×) | **4.1 µs** |
| Ed25519 | sign | - | 8.5 µs (2.1×) | 5.7 µs (1.4×) | 12.8 µs (3.2×) | 12.7 µs (3.1×) | **4.0 µs** |
| Ed25519 | verify | - | 19.4 µs (1.4×) | 27.9 µs (2.0×) | 36.8 µs (2.7×) | 37.4 µs (2.7×) | **13.9 µs** |
| P-256 | keygen | - | 35.9 µs (6.5×) | 5.6 µs (1.0×) | 10.8 µs (2.0×) | 10.6 µs (1.9×) | **5.5 µs** |
| P-256 | sign | - | 41.1 µs (6.0×) | 10.0 µs (1.5×) | 11.9 µs (1.7×) | 11.8 µs (1.7×) | **6.8 µs** |
| P-256 | verify | - | 187.1 µs (8.6×) | 27.4 µs (1.3×) | 34.0 µs (1.6×) | 34.3 µs (1.6×) | **21.8 µs** |
| P-384 | keygen | - | 101.5 µs (7.2×) | 36.2 µs (2.6×) | 405.1 µs (28.6×) | 404.0 µs (28.5×) | **14.2 µs** |
| P-384 | sign | - | 111.4 µs (6.4×) | 55.5 µs (3.2×) | 421.1 µs (24.0×) | 425.8 µs (24.3×) | **17.5 µs** |
| P-384 | verify | - | 459.6 µs (6.2×) | 144.4 µs (1.9×) | 359.0 µs (4.8×) | 361.6 µs (4.8×) | **74.7 µs** |
| P-521 | keygen | - | 380.1 µs (12.1×) | 64.5 µs (2.0×) | 945.4 µs (30.0×) | 901.3 µs (28.6×) | **31.5 µs** |
| P-521 | sign | - | 347.5 µs (9.6×) | 109.5 µs (3.0×) | 998.7 µs (27.6×) | 959.2 µs (26.5×) | **36.2 µs** |
| P-521 | verify | - | 384.7 µs (3.4×) | 285.0 µs (2.5×) | 761.6 µs (6.7×) | 786.8 µs (6.9×) | **113.4 µs** |
| ML-DSA-44 | keygen | - | 81.3 µs (5.8×) | **13.9 µs** | 52.0 µs (3.7×) | 30.8 µs (2.2×) | 17.1 µs (1.2×) |
| ML-DSA-44 | sign | - | 274.4 µs (8.9×) | 41.7 µs (1.4×) | 305.3 µs (9.9×) | 124.5 µs (4.0×) | **30.9 µs** |
| ML-DSA-44 | verify | - | 35.9 µs (9.1×) | 12.5 µs (3.2×) | 58.9 µs (15.0×) | 28.2 µs (7.2×) | **3.9 µs** |
| ML-DSA-65 | keygen | - | 137.7 µs (6.0×) | **23.0 µs** | 93.3 µs (4.1×) | 62.1 µs (2.7×) | 30.2 µs (1.3×) |
| ML-DSA-65 | sign | - | 464.3 µs (9.9×) | 63.9 µs (1.4×) | 512.2 µs (10.9×) | 204.9 µs (4.4×) | **46.9 µs** |
| ML-DSA-65 | verify | - | 51.3 µs (10.9×) | 20.8 µs (4.4×) | 90.9 µs (19.3×) | 44.6 µs (9.5×) | **4.7 µs** |
| ML-DSA-87 | keygen | - | 192.2 µs (5.2×) | **37.0 µs** | 129.8 µs (3.5×) | 78.1 µs (2.1×) | 49.6 µs (1.3×) |
| ML-DSA-87 | sign | - | 507.0 µs (9.4×) | 86.0 µs (1.6×) | 605.3 µs (11.2×) | 240.2 µs (4.5×) | **53.9 µs** |
| ML-DSA-87 | verify | - | 74.6 µs (12.0×) | 33.7 µs (5.4×) | 141.3 µs (22.7×) | 72.4 µs (11.7×) | **6.2 µs** |
| Ed448 | keygen | - | 239.0 µs (2.2×) | — | **107.3 µs** | 109.0 µs (1.0×) | — |
| Ed448 | sign | - | 252.8 µs (2.3×) | — | **108.2 µs** | 109.5 µs (1.0×) | — |
| Ed448 | verify | - | 554.3 µs (6.4×) | — | 87.5 µs (1.0×) | **86.6 µs** | — |
| Ed25519 | batch-verify (per sig, n=64) | - | 9.5 µs | — | — | — | — |

#### AEAD and hash throughput at 16 KiB (higher is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 16384 | 5,507 MB/s (1.8×) | 8,411 MB/s (1.2×) | 7,904 MB/s (1.3×) | 7,944 MB/s (1.2×) | **9,911 MB/s** |
| AES-128-GCM | decrypt | 16384 | 5,452 MB/s (1.9×) | 7,854 MB/s (1.3×) | 7,928 MB/s (1.3×) | 7,978 MB/s (1.3×) | **10,160 MB/s** |
| AES-256-GCM | encrypt | 16384 | 5,049 MB/s (1.7×) | 7,773 MB/s (1.1×) | 7,892 MB/s (1.1×) | 7,883 MB/s (1.1×) | **8,476 MB/s** |
| AES-256-GCM | decrypt | 16384 | 5,012 MB/s (1.7×) | 7,734 MB/s (1.1×) | 7,875 MB/s (1.1×) | 7,798 MB/s (1.1×) | **8,732 MB/s** |
| ChaCha20-Poly1305 | encrypt | 16384 | 1,085 MB/s (2.6×) | 2,060 MB/s (1.4×) | 2,140 MB/s (1.3×) | 2,126 MB/s (1.3×) | **2,851 MB/s** |
| ChaCha20-Poly1305 | decrypt | 16384 | 1,075 MB/s (2.7×) | 2,036 MB/s (1.4×) | 2,135 MB/s (1.4×) | 2,123 MB/s (1.4×) | **2,912 MB/s** |
| SHA-256 | hash | 16384 | 2,723 MB/s (1.1×) | 3,009 MB/s (1.0×) | 3,057 MB/s (1.0×) | **3,062 MB/s** | 3,017 MB/s (1.0×) |
| SHA-384 | hash | 16384 | 1,669 MB/s (1.1×) | 1,663 MB/s (1.2×) | 1,703 MB/s (1.1×) | 1,682 MB/s (1.1×) | **1,916 MB/s** |
| SHA-512 | hash | 16384 | 1,665 MB/s (1.1×) | 1,682 MB/s (1.1×) | 1,703 MB/s (1.1×) | 1,691 MB/s (1.1×) | **1,905 MB/s** |
| SHA3-256 | hash | 16384 | 1,024 MB/s (1.0×) | 970 MB/s (1.1×) | **1,063 MB/s** | 1,049 MB/s (1.0×) | 717 MB/s (1.5×) |
| SHA3-384 | hash | 16384 | 786 MB/s (1.0×) | 755 MB/s (1.1×) | **820 MB/s** | 811 MB/s (1.0×) | 551 MB/s (1.5×) |
| SHA3-512 | hash | 16384 | 548 MB/s (1.0×) | 523 MB/s (1.1×) | **574 MB/s** | 567 MB/s (1.0×) | 380 MB/s (1.5×) |
| AEGIS-128L | encrypt | 16384 | 16,887 MB/s | — | — | — | — |
| AEGIS-128L | decrypt | 16384 | 15,878 MB/s | — | — | — | — |
| AEGIS-256 | encrypt | 16384 | 9,828 MB/s | — | — | — | — |
| AEGIS-256 | decrypt | 16384 | 7,603 MB/s | — | — | — | — |
| AEGIS-128X2 | encrypt | 16384 | 14,880 MB/s | — | — | — | — |
| AEGIS-128X2 | decrypt | 16384 | 14,834 MB/s | — | — | — | — |
| AEGIS-128X4 | encrypt | 16384 | 13,694 MB/s | — | — | — | — |
| AEGIS-128X4 | decrypt | 16384 | 13,996 MB/s | — | — | — | — |
| AEGIS-256X2 | encrypt | 16384 | 11,668 MB/s | — | — | — | — |
| AEGIS-256X2 | decrypt | 16384 | 10,880 MB/s | — | — | — | — |
| AEGIS-256X4 | encrypt | 16384 | 10,530 MB/s | — | — | — | — |
| AEGIS-256X4 | decrypt | 16384 | 10,216 MB/s | — | — | — | — |

#### AEAD and hash latency at 64 bytes (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 64 | **40 ns** | 56 ns (1.4×) | 53 ns (1.3×) | 56 ns (1.4×) | 67 ns (1.7×) |
| AES-128-GCM | decrypt | 64 | **42 ns** | 60 ns (1.4×) | 46 ns (1.1×) | 49 ns (1.2×) | 57 ns (1.4×) |
| AES-256-GCM | encrypt | 64 | **42 ns** | 58 ns (1.4×) | 55 ns (1.3×) | 58 ns (1.4×) | 71 ns (1.7×) |
| AES-256-GCM | decrypt | 64 | **42 ns** | 62 ns (1.5×) | 48 ns (1.1×) | 51 ns (1.2×) | 57 ns (1.3×) |
| ChaCha20-Poly1305 | encrypt | 64 | 381 ns (2.1×) | **181 ns** | 200 ns (1.1×) | 196 ns (1.1×) | 213 ns (1.2×) |
| ChaCha20-Poly1305 | decrypt | 64 | 299 ns (1.7×) | **175 ns** | 208 ns (1.2×) | 201 ns (1.2×) | 210 ns (1.2×) |
| SHA-256 | hash | 64 | **38 ns** | 40 ns (1.1×) | 42 ns (1.1×) | 40 ns (1.1×) | 89 ns (2.3×) |
| SHA-384 | hash | 64 | 89 ns (1.1×) | 89 ns (1.1×) | 81 ns (1.0×) | **81 ns** | 109 ns (1.4×) |
| SHA-512 | hash | 64 | 89 ns (1.1×) | 92 ns (1.1×) | **81 ns** | 81 ns (1.0×) | 109 ns (1.3×) |
| SHA3-256 | hash | 64 | **137 ns** | 175 ns (1.3×) | 150 ns (1.1×) | 146 ns (1.1×) | 237 ns (1.7×) |
| SHA3-384 | hash | 64 | **138 ns** | 174 ns (1.3×) | 150 ns (1.1×) | 146 ns (1.1×) | 237 ns (1.7×) |
| SHA3-512 | hash | 64 | **139 ns** | 174 ns (1.3×) | 150 ns (1.1×) | 146 ns (1.1×) | 236 ns (1.7×) |
| AEGIS-128L | encrypt | 64 | 34 ns | — | — | — | — |
| AEGIS-128L | decrypt | 64 | 36 ns | — | — | — | — |
| AEGIS-256 | encrypt | 64 | 42 ns | — | — | — | — |
| AEGIS-256 | decrypt | 64 | 43 ns | — | — | — | — |
| AEGIS-128X2 | encrypt | 64 | 55 ns | — | — | — | — |
| AEGIS-128X2 | decrypt | 64 | 55 ns | — | — | — | — |
| AEGIS-128X4 | encrypt | 64 | 164 ns | — | — | — | — |
| AEGIS-128X4 | decrypt | 64 | 166 ns | — | — | — | — |
| AEGIS-256X2 | encrypt | 64 | 57 ns | — | — | — | — |
| AEGIS-256X2 | decrypt | 64 | 57 ns | — | — | — | — |
| AEGIS-256X4 | encrypt | 64 | 108 ns | — | — | — | — |
| AEGIS-256X4 | decrypt | 64 | 113 ns | — | — | — | — |

#### KDF (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| HKDF-SHA256 | derive | 32 | **230 ns** | 366 ns (1.6×) | 964 ns (4.2×) | 688 ns (3.0×) | 365 ns (1.6×) |
| HKDF-SHA384 | derive | 32 | **675 ns** | 771 ns (1.1×) | 1.4 µs (2.1×) | 1.2 µs (1.7×) | 749 ns (1.1×) |
| SHAKE128 | derive | 32 | **139 ns** | — | 159 ns (1.1×) | 155 ns (1.1×) | — |
| SHAKE128 | derive | 1024 | **915 ns** | — | 941 ns (1.0×) | 931 ns (1.0×) | — |
| SHAKE256 | derive | 32 | **138 ns** | — | 155 ns (1.1×) | 152 ns (1.1×) | — |
| SHAKE256 | derive | 1024 | **1.0 µs** | — | 1.1 µs (1.0×) | 1.1 µs (1.0×) | — |

### amd64-linux (EMULATED: Rosetta 2, no AVX/AVX2/SHA-NI/ADX/VAES)

#### Key exchange / KEMs (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| X25519 | keygen | - | 13.2 µs (1.8×) | 8.6 µs (1.1×) | 20.0 µs (2.6×) | 19.7 µs (2.6×) | **7.6 µs** |
| X25519 | encap | - | 50.1 µs (1.4×) | 38.0 µs (1.0×) | 44.7 µs (1.2×) | 44.4 µs (1.2×) | **36.7 µs** |
| X25519 | decap | - | 36.3 µs (1.4×) | 29.2 µs (1.1×) | 25.7 µs (1.0×) | **25.4 µs** | 29.1 µs (1.1×) |
| P-256 | keygen | - | 56.8 µs (6.3×) | 10.1 µs (1.1×) | 20.6 µs (2.3×) | 19.5 µs (2.1×) | **9.1 µs** |
| P-256 | encap | - | 294.6 µs (5.2×) | 58.8 µs (1.0×) | 73.8 µs (1.3×) | 69.5 µs (1.2×) | **57.0 µs** |
| P-256 | decap | - | 236.0 µs (4.9×) | 49.4 µs (1.0×) | 60.2 µs (1.3×) | 55.5 µs (1.2×) | **48.0 µs** |
| P-384 | keygen | - | 153.3 µs (5.5×) | 49.1 µs (1.8×) | 549.0 µs (19.6×) | 543.8 µs (19.4×) | **28.0 µs** |
| P-384 | encap | - | 796.6 µs (4.6×) | 193.5 µs (1.1×) | 1.10 ms (6.4×) | 1.09 ms (6.3×) | **172.5 µs** |
| P-384 | decap | - | 638.4 µs (4.5×) | 144.9 µs (1.0×) | 563.6 µs (4.0×) | 554.9 µs (3.9×) | **142.5 µs** |
| P-521 | keygen | - | 475.1 µs (6.2×) | 90.6 µs (1.2×) | 1.30 ms (17.1×) | 1.30 ms (17.0×) | **76.2 µs** |
| P-521 | encap | - | 1.01 ms (2.8×) | 374.8 µs (1.1×) | 2.61 ms (7.3×) | 2.60 ms (7.3×) | **356.3 µs** |
| P-521 | decap | - | 484.7 µs (1.7×) | 283.3 µs (1.0×) | 1.32 ms (4.7×) | 1.31 ms (4.7×) | **279.4 µs** |
| ML-KEM-768 | keygen | - | 51.5 µs (2.3×) | 23.5 µs (1.0×) | 28.0 µs (1.2×) | 29.0 µs (1.3×) | **22.8 µs** |
| ML-KEM-768 | encap | - | 48.0 µs (3.2×) | 22.8 µs (1.5×) | **15.2 µs** | 18.0 µs (1.2×) | 16.3 µs (1.1×) |
| ML-KEM-768 | decap | - | 66.6 µs (3.9×) | 25.9 µs (1.5×) | 23.4 µs (1.4×) | 26.7 µs (1.5×) | **17.2 µs** |
| ML-KEM-1024 | keygen | - | 77.2 µs (2.2×) | 36.1 µs (1.0×) | 41.7 µs (1.2×) | 43.4 µs (1.2×) | **35.7 µs** |
| ML-KEM-1024 | encap | - | 71.4 µs (5.1×) | 33.6 µs (2.4×) | 20.2 µs (1.5×) | 23.7 µs (1.7×) | **14.0 µs** |
| ML-KEM-1024 | decap | - | 95.7 µs (4.2×) | 37.6 µs (1.7×) | 30.8 µs (1.4×) | 34.9 µs (1.5×) | **22.6 µs** |
| X448 | keygen | - | 410.3 µs (3.2×) | — | 130.1 µs (1.0×) | **130.0 µs** | — |
| X448 | encap | - | 820.9 µs (3.3×) | — | 252.3 µs (1.0×) | **248.1 µs** | — |
| X448 | decap | - | 410.1 µs (3.5×) | — | 122.3 µs (1.0×) | **118.7 µs** | — |
| MLKEM768-P256 | keygen | - | 109.1 µs (1.1×) | — | 100.0 µs (1.0×) | **99.3 µs** | — |
| MLKEM768-P256 | encap | - | 343.7 µs (3.9×) | — | 90.4 µs (1.0×) | **89.1 µs** | — |
| MLKEM768-P256 | decap | - | 306.5 µs (3.7×) | — | 84.4 µs (1.0×) | **83.7 µs** | — |
| MLKEM768-X25519 | keygen | - | **65.3 µs** | — | 87.9 µs (1.3×) | 94.7 µs (1.5×) | — |
| MLKEM768-X25519 | encap | - | 98.0 µs (1.6×) | — | **60.7 µs** | 63.7 µs (1.0×) | — |
| MLKEM768-X25519 | decap | - | 103.7 µs (2.1×) | — | **49.5 µs** | 53.1 µs (1.1×) | — |
| MLKEM1024-P384 | keygen | - | **233.4 µs** | — | 676.4 µs (2.9×) | 678.2 µs (2.9×) | — |
| MLKEM1024-P384 | encap | - | **863.7 µs** | — | 1.12 ms (1.3×) | 1.13 ms (1.3×) | — |
| MLKEM1024-P384 | decap | - | 734.9 µs (1.2×) | — | 596.1 µs (1.0×) | **596.0 µs** | — |

#### Signatures (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| Ed25519 | keygen | - | 13.5 µs (1.8×) | 9.6 µs (1.2×) | 20.0 µs (2.6×) | 19.9 µs (2.6×) | **7.7 µs** |
| Ed25519 | sign | - | 14.0 µs (1.8×) | 8.2 µs (1.1×) | 18.8 µs (2.4×) | 18.7 µs (2.4×) | **7.7 µs** |
| Ed25519 | verify | - | 32.3 µs (1.1×) | 43.1 µs (1.4×) | 54.5 µs (1.8×) | 53.6 µs (1.8×) | **30.5 µs** |
| P-256 | keygen | - | 56.9 µs (6.0×) | 10.0 µs (1.1×) | 19.9 µs (2.1×) | 19.2 µs (2.0×) | **9.5 µs** |
| P-256 | sign | - | 67.8 µs (4.3×) | 16.9 µs (1.1×) | 21.7 µs (1.4×) | 21.4 µs (1.4×) | **15.7 µs** |
| P-256 | verify | - | 258.1 µs (5.4×) | 55.8 µs (1.2×) | 64.4 µs (1.4×) | 64.5 µs (1.4×) | **47.6 µs** |
| P-384 | keygen | - | 154.6 µs (5.4×) | 47.9 µs (1.7×) | 549.4 µs (19.1×) | 545.8 µs (19.0×) | **28.7 µs** |
| P-384 | sign | - | 169.7 µs (4.6×) | 74.4 µs (2.0×) | 570.3 µs (15.5×) | 570.2 µs (15.4×) | **36.9 µs** |
| P-384 | verify | - | 697.4 µs (4.7×) | 197.0 µs (1.3×) | 483.3 µs (3.3×) | 487.8 µs (3.3×) | **148.4 µs** |
| P-521 | keygen | - | 541.7 µs (7.1×) | 90.2 µs (1.2×) | 1.30 ms (16.9×) | 1.31 ms (17.1×) | **76.8 µs** |
| P-521 | sign | - | 501.3 µs (5.7×) | 156.9 µs (1.8×) | 1.38 ms (15.8×) | 1.38 ms (15.9×) | **87.2 µs** |
| P-521 | verify | - | 522.8 µs (1.7×) | 430.1 µs (1.4×) | 1.09 ms (3.5×) | 1.09 ms (3.5×) | **312.4 µs** |
| ML-DSA-44 | keygen | - | 109.8 µs (2.6×) | **42.7 µs** | 75.6 µs (1.8×) | 55.0 µs (1.3×) | 47.0 µs (1.1×) |
| ML-DSA-44 | sign | - | 352.9 µs (3.1×) | 173.1 µs (1.5×) | 410.2 µs (3.6×) | 239.8 µs (2.1×) | **115.0 µs** |
| ML-DSA-44 | verify | - | 45.2 µs (3.1×) | 44.3 µs (3.1×) | 81.8 µs (5.7×) | 51.5 µs (3.6×) | **14.4 µs** |
| ML-DSA-65 | keygen | - | 182.9 µs (2.2×) | **81.9 µs** | 134.2 µs (1.6×) | 103.8 µs (1.3×) | 86.2 µs (1.1×) |
| ML-DSA-65 | sign | - | 563.2 µs (3.2×) | 263.5 µs (1.5×) | 691.5 µs (3.9×) | 387.5 µs (2.2×) | **176.9 µs** |
| ML-DSA-65 | verify | - | 64.5 µs (3.5×) | 70.7 µs (3.8×) | 124.9 µs (6.8×) | 80.8 µs (4.4×) | **18.4 µs** |
| ML-DSA-87 | keygen | - | 260.3 µs (2.3×) | **115.7 µs** | 185.8 µs (1.6×) | 140.1 µs (1.2×) | 125.0 µs (1.1×) |
| ML-DSA-87 | sign | - | 617.5 µs (3.3×) | 327.1 µs (1.7×) | 779.3 µs (4.1×) | 449.5 µs (2.4×) | **189.9 µs** |
| ML-DSA-87 | verify | - | 88.8 µs (3.5×) | 117.0 µs (4.6×) | 195.5 µs (7.7×) | 131.8 µs (5.2×) | **25.4 µs** |
| Ed448 | keygen | - | 418.4 µs (3.2×) | — | **131.2 µs** | 131.8 µs (1.0×) | — |
| Ed448 | sign | - | 428.9 µs (3.2×) | — | **132.0 µs** | 132.6 µs (1.0×) | — |
| Ed448 | verify | - | 954.4 µs (5.8×) | — | 164.3 µs (1.0×) | **164.2 µs** | — |
| Ed25519 | batch-verify (per sig, n=64) | - | 17.5 µs | — | — | — | — |

#### AEAD and hash throughput at 16 KiB (higher is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 16384 | 568 MB/s (10.3×) | 3,741 MB/s (1.6×) | 3,700 MB/s (1.6×) | 3,675 MB/s (1.6×) | **5,864 MB/s** |
| AES-128-GCM | decrypt | 16384 | 569 MB/s (10.9×) | 3,721 MB/s (1.7×) | 3,686 MB/s (1.7×) | 3,691 MB/s (1.7×) | **6,179 MB/s** |
| AES-256-GCM | encrypt | 16384 | 548 MB/s (8.3×) | 3,344 MB/s (1.4×) | 3,314 MB/s (1.4×) | 3,321 MB/s (1.4×) | **4,554 MB/s** |
| AES-256-GCM | decrypt | 16384 | 553 MB/s (8.9×) | 3,336 MB/s (1.5×) | 3,323 MB/s (1.5×) | 3,312 MB/s (1.5×) | **4,938 MB/s** |
| ChaCha20-Poly1305 | encrypt | 16384 | 825 MB/s (1.8×) | **1,505 MB/s** | 1,081 MB/s (1.4×) | 1,089 MB/s (1.4×) | 1,503 MB/s (1.0×) |
| ChaCha20-Poly1305 | decrypt | 16384 | 827 MB/s (1.8×) | **1,529 MB/s** | 1,077 MB/s (1.4×) | 1,081 MB/s (1.4×) | 1,516 MB/s (1.0×) |
| SHA-256 | hash | 16384 | 353 MB/s (1.3×) | **473 MB/s** | 471 MB/s (1.0×) | 471 MB/s (1.0×) | 472 MB/s (1.0×) |
| SHA-384 | hash | 16384 | 700 MB/s (1.2×) | 818 MB/s (1.0×) | **822 MB/s** | 819 MB/s (1.0×) | 820 MB/s (1.0×) |
| SHA-512 | hash | 16384 | 701 MB/s (1.2×) | 824 MB/s (1.0×) | 824 MB/s (1.0×) | **826 MB/s** | 825 MB/s (1.0×) |
| SHA3-256 | hash | 16384 | 543 MB/s (1.2×) | 619 MB/s (1.0×) | **648 MB/s** | 642 MB/s (1.0×) | 625 MB/s (1.0×) |
| SHA3-384 | hash | 16384 | 418 MB/s (1.2×) | 477 MB/s (1.0×) | 499 MB/s (1.0×) | **500 MB/s** | 478 MB/s (1.0×) |
| SHA3-512 | hash | 16384 | 292 MB/s (1.2×) | 334 MB/s (1.0×) | 342 MB/s (1.0×) | **342 MB/s** | 333 MB/s (1.0×) |
| AEGIS-128L | encrypt | 16384 | 338 MB/s | — | — | — | — |
| AEGIS-128L | decrypt | 16384 | 339 MB/s | — | — | — | — |
| AEGIS-256 | encrypt | 16384 | 174 MB/s | — | — | — | — |
| AEGIS-256 | decrypt | 16384 | 174 MB/s | — | — | — | — |
| AEGIS-128X2 | encrypt | 16384 | 333 MB/s | — | — | — | — |
| AEGIS-128X2 | decrypt | 16384 | 331 MB/s | — | — | — | — |
| AEGIS-128X4 | encrypt | 16384 | 303 MB/s | — | — | — | — |
| AEGIS-128X4 | decrypt | 16384 | 301 MB/s | — | — | — | — |
| AEGIS-256X2 | encrypt | 16384 | 172 MB/s | — | — | — | — |
| AEGIS-256X2 | decrypt | 16384 | 172 MB/s | — | — | — | — |
| AEGIS-256X4 | encrypt | 16384 | 161 MB/s | — | — | — | — |
| AEGIS-256X4 | decrypt | 16384 | 160 MB/s | — | — | — | — |

#### AEAD and hash latency at 64 bytes (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 64 | 229 ns (4.6×) | 86 ns (1.7×) | 118 ns (2.4×) | 116 ns (2.3×) | **50 ns** |
| AES-128-GCM | decrypt | 64 | 231 ns (6.0×) | 81 ns (2.1×) | 112 ns (2.9×) | 111 ns (2.9×) | **38 ns** |
| AES-256-GCM | encrypt | 64 | 238 ns (4.3×) | 96 ns (1.7×) | 129 ns (2.3×) | 124 ns (2.2×) | **55 ns** |
| AES-256-GCM | decrypt | 64 | 243 ns (5.4×) | 91 ns (2.0×) | 120 ns (2.7×) | 117 ns (2.6×) | **45 ns** |
| ChaCha20-Poly1305 | encrypt | 64 | 442 ns (2.1×) | **215 ns** | 470 ns (2.2×) | 454 ns (2.1×) | 225 ns (1.0×) |
| ChaCha20-Poly1305 | decrypt | 64 | 421 ns (2.1×) | 221 ns (1.1×) | 450 ns (2.2×) | 443 ns (2.2×) | **201 ns** |
| SHA-256 | hash | 64 | 379 ns (1.3×) | 295 ns (1.0×) | 310 ns (1.1×) | 300 ns (1.1×) | **284 ns** |
| SHA-384 | hash | 64 | 196 ns (1.2×) | 171 ns (1.0×) | 188 ns (1.1×) | 177 ns (1.1×) | **168 ns** |
| SHA-512 | hash | 64 | 193 ns (1.1×) | 172 ns (1.0×) | 186 ns (1.1×) | 176 ns (1.0×) | **172 ns** |
| SHA3-256 | hash | 64 | 256 ns (1.0×) | 295 ns (1.2×) | 264 ns (1.0×) | 255 ns (1.0×) | **254 ns** |
| SHA3-384 | hash | 64 | 256 ns (1.0×) | 299 ns (1.2×) | 261 ns (1.0×) | **253 ns** | 255 ns (1.0×) |
| SHA3-512 | hash | 64 | 257 ns (1.0×) | 301 ns (1.2×) | 260 ns (1.0×) | **252 ns** | 257 ns (1.0×) |
| AEGIS-128L | encrypt | 64 | 1.8 µs | — | — | — | — |
| AEGIS-128L | decrypt | 64 | 1.9 µs | — | — | — | — |
| AEGIS-256 | encrypt | 64 | 2.6 µs | — | — | — | — |
| AEGIS-256 | decrypt | 64 | 2.5 µs | — | — | — | — |
| AEGIS-128X2 | encrypt | 64 | 3.5 µs | — | — | — | — |
| AEGIS-128X2 | decrypt | 64 | 3.5 µs | — | — | — | — |
| AEGIS-128X4 | encrypt | 64 | 7.0 µs | — | — | — | — |
| AEGIS-128X4 | decrypt | 64 | 7.0 µs | — | — | — | — |
| AEGIS-256X2 | encrypt | 64 | 4.7 µs | — | — | — | — |
| AEGIS-256X2 | decrypt | 64 | 4.8 µs | — | — | — | — |
| AEGIS-256X4 | encrypt | 64 | 9.0 µs | — | — | — | — |
| AEGIS-256X4 | decrypt | 64 | 9.0 µs | — | — | — | — |

#### KDF (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| HKDF-SHA256 | derive | 32 | 1.5 µs (1.2×) | 1.5 µs (1.2×) | 2.7 µs (2.1×) | 2.6 µs (2.1×) | **1.3 µs** |
| HKDF-SHA384 | derive | 32 | 1.6 µs (1.1×) | 1.7 µs (1.2×) | 2.8 µs (2.1×) | 2.8 µs (2.1×) | **1.4 µs** |
| SHAKE128 | derive | 32 | **271 ns** | — | 273 ns (1.0×) | 532 ns (2.0×) | — |
| SHAKE128 | derive | 1024 | 1.7 µs (1.1×) | — | **1.5 µs** | 1.8 µs (1.2×) | — |
| SHAKE256 | derive | 32 | **272 ns** | — | 272 ns (1.0×) | 529 ns (1.9×) | — |
| SHAKE256 | derive | 1024 | 2.0 µs (1.1×) | — | **1.7 µs** | 2.0 µs (1.1×) | — |

### wasm32-wasi (wasmtime 51.0.1, wasip1, simd128)

#### Key exchange / KEMs (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| X25519 | keygen | - | **15.2 µs** | 24.7 µs (1.6×) | 18.0 µs (1.2×) | 18.0 µs (1.2×) | 15.3 µs (1.0×) |
| X25519 | encap | - | 63.8 µs (1.1×) | 82.9 µs (1.4×) | **58.9 µs** | 59.4 µs (1.0×) | 64.4 µs (1.1×) |
| X25519 | decap | - | 48.4 µs (1.2×) | 58.0 µs (1.4×) | 41.3 µs (1.0×) | **41.2 µs** | 48.8 µs (1.2×) |
| P-256 | keygen | - | 64.5 µs (2.7×) | 72.8 µs (3.0×) | 590.2 µs (24.4×) | 592.2 µs (24.5×) | **24.2 µs** |
| P-256 | encap | - | 330.5 µs (2.0×) | 314.9 µs (1.9×) | 1.17 ms (7.2×) | 1.18 ms (7.3×) | **161.8 µs** |
| P-256 | decap | - | 262.5 µs (1.9×) | 244.3 µs (1.8×) | 595.1 µs (4.4×) | 598.8 µs (4.4×) | **136.7 µs** |
| P-384 | keygen | - | 281.9 µs (2.9×) | 255.3 µs (2.7×) | 1.20 ms (12.5×) | 1.19 ms (12.4×) | **95.9 µs** |
| P-384 | encap | - | 1.51 ms (2.9×) | 1.18 ms (2.3×) | 2.36 ms (4.6×) | 2.37 ms (4.6×) | **519.3 µs** |
| P-384 | decap | - | 1.23 ms (2.9×) | 920.9 µs (2.2×) | 1.19 ms (2.8×) | 1.21 ms (2.9×) | **422.6 µs** |
| P-521 | keygen | - | 1.33 ms (10.0×) | **132.5 µs** | 3.82 ms (28.8×) | 3.84 ms (29.0×) | 190.6 µs (1.4×) |
| P-521 | encap | - | 2.74 ms (4.7×) | **582.4 µs** | 7.61 ms (13.1×) | 7.65 ms (13.1×) | 597.4 µs (1.0×) |
| P-521 | decap | - | 1.34 ms (3.3×) | 456.3 µs (1.1×) | 3.82 ms (9.4×) | 3.84 ms (9.5×) | **405.9 µs** |
| ML-KEM-768 | keygen | - | 54.2 µs (2.8×) | 23.9 µs (1.2×) | 33.4 µs (1.7×) | 33.2 µs (1.7×) | **19.5 µs** |
| ML-KEM-768 | encap | - | 53.2 µs (9.5×) | 22.5 µs (4.0×) | 15.2 µs (2.7×) | 15.0 µs (2.7×) | **5.6 µs** |
| ML-KEM-768 | decap | - | 71.7 µs (7.6×) | 20.8 µs (2.2×) | 23.4 µs (2.5×) | 23.4 µs (2.5×) | **9.5 µs** |
| ML-KEM-1024 | keygen | - | 83.2 µs (2.7×) | 34.5 µs (1.1×) | 50.8 µs (1.6×) | 51.3 µs (1.6×) | **31.3 µs** |
| ML-KEM-1024 | encap | - | 79.1 µs (10.9×) | 33.0 µs (4.6×) | 20.2 µs (2.8×) | 20.3 µs (2.8×) | **7.2 µs** |
| ML-KEM-1024 | decap | - | 104.0 µs (8.5×) | 31.5 µs (2.6×) | 31.4 µs (2.6×) | 31.7 µs (2.6×) | **12.3 µs** |
| X448 | keygen | - | 782.8 µs (3.7×) | — | 216.2 µs (1.0×) | **213.7 µs** | — |
| X448 | encap | - | 1.57 ms (2.6×) | — | **609.4 µs** | 612.7 µs (1.0×) | — |
| X448 | decap | - | 782.0 µs (2.0×) | — | 396.7 µs (1.0×) | **391.6 µs** | — |
| MLKEM768-P256 | keygen | - | **120.8 µs** | — | 674.5 µs (5.6×) | 677.3 µs (5.6×) | — |
| MLKEM768-P256 | encap | - | **385.2 µs** | — | 1.20 ms (3.1×) | 1.20 ms (3.1×) | — |
| MLKEM768-P256 | decap | - | **337.8 µs** | — | 621.6 µs (1.8×) | 627.9 µs (1.9×) | — |
| MLKEM768-X25519 | keygen | - | 90.1 µs (1.0×) | — | 90.7 µs (1.0×) | **89.8 µs** | — |
| MLKEM768-X25519 | encap | - | 142.8 µs (1.9×) | — | **74.3 µs** | 75.6 µs (1.0×) | — |
| MLKEM768-X25519 | decap | - | 120.8 µs (1.9×) | — | **65.2 µs** | 66.1 µs (1.0×) | — |
| MLKEM1024-P384 | keygen | - | **365.9 µs** | — | 1.29 ms (3.5×) | 1.34 ms (3.7×) | — |
| MLKEM1024-P384 | encap | - | **1.59 ms** | — | 2.39 ms (1.5×) | 2.42 ms (1.5×) | — |
| MLKEM1024-P384 | decap | - | 1.34 ms (1.1×) | — | **1.22 ms** | 1.24 ms (1.0×) | — |

#### Signatures (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| Ed25519 | keygen | - | **15.6 µs** | 25.2 µs (1.6×) | 17.8 µs (1.1×) | 17.9 µs (1.1×) | 15.6 µs (1.0×) |
| Ed25519 | sign | - | 16.1 µs (1.0×) | 21.7 µs (1.4×) | 17.3 µs (1.1×) | 17.0 µs (1.1×) | **15.9 µs** |
| Ed25519 | verify | - | 44.9 µs (1.0×) | 69.2 µs (1.6×) | 49.0 µs (1.1×) | 56.5 µs (1.3×) | **43.9 µs** |
| P-256 | keygen | - | 65.2 µs (2.6×) | 73.8 µs (2.9×) | 588.3 µs (23.5×) | 589.3 µs (23.5×) | **25.1 µs** |
| P-256 | sign | - | 74.2 µs (1.6×) | 104.2 µs (2.3×) | 625.0 µs (13.5×) | 635.8 µs (13.8×) | **46.2 µs** |
| P-256 | verify | - | 291.7 µs (2.0×) | 266.7 µs (1.8×) | 476.0 µs (3.3×) | 480.6 µs (3.3×) | **144.3 µs** |
| P-384 | keygen | - | 283.4 µs (3.0×) | 256.4 µs (2.7×) | 1.17 ms (12.3×) | 1.19 ms (12.5×) | **95.4 µs** |
| P-384 | sign | - | 298.8 µs (2.0×) | 331.1 µs (2.2×) | 1.27 ms (8.4×) | 1.28 ms (8.4×) | **151.7 µs** |
| P-384 | verify | - | 1.33 ms (3.0×) | 988.2 µs (2.2×) | 916.6 µs (2.0×) | 926.0 µs (2.1×) | **448.9 µs** |
| P-521 | keygen | - | 1.41 ms (10.7×) | **132.0 µs** | 3.81 ms (28.9×) | 3.84 ms (29.1×) | 192.9 µs (1.5×) |
| P-521 | sign | - | 1.35 ms (4.7×) | **287.3 µs** | 4.05 ms (14.1×) | 4.10 ms (14.3×) | 343.5 µs (1.2×) |
| P-521 | verify | - | 1.45 ms (2.6×) | 625.9 µs (1.1×) | 2.58 ms (4.7×) | 2.60 ms (4.7×) | **551.0 µs** |
| ML-DSA-44 | keygen | - | 268.8 µs (6.2×) | **43.5 µs** | 76.6 µs (1.8×) | 68.2 µs (1.6×) | 50.0 µs (1.1×) |
| ML-DSA-44 | sign | - | 938.9 µs (8.1×) | 159.2 µs (1.4×) | 332.6 µs (2.9×) | 265.3 µs (2.3×) | **116.2 µs** |
| ML-DSA-44 | verify | - | 112.4 µs (7.7×) | 41.6 µs (2.8×) | 75.5 µs (5.1×) | 63.0 µs (4.3×) | **14.7 µs** |
| ML-DSA-65 | keygen | - | 429.9 µs (5.2×) | **82.0 µs** | 138.1 µs (1.7×) | 124.6 µs (1.5×) | 91.5 µs (1.1×) |
| ML-DSA-65 | sign | - | 1.49 ms (8.4×) | 246.6 µs (1.4×) | 543.0 µs (3.1×) | 424.9 µs (2.4×) | **177.7 µs** |
| ML-DSA-65 | verify | - | 164.3 µs (8.7×) | 66.0 µs (3.5×) | 121.4 µs (6.4×) | 102.2 µs (5.4×) | **18.9 µs** |
| ML-DSA-87 | keygen | - | 641.2 µs (5.7×) | **112.8 µs** | 205.1 µs (1.8×) | 184.7 µs (1.6×) | 131.0 µs (1.2×) |
| ML-DSA-87 | sign | - | 1.73 ms (9.1×) | 311.7 µs (1.6×) | 663.1 µs (3.5×) | 506.1 µs (2.7×) | **189.9 µs** |
| ML-DSA-87 | verify | - | 242.8 µs (9.8×) | 108.8 µs (4.4×) | 200.6 µs (8.1×) | 171.3 µs (6.9×) | **24.9 µs** |
| Ed448 | keygen | - | 742.9 µs (3.5×) | — | 215.2 µs (1.0×) | **214.7 µs** | — |
| Ed448 | sign | - | 760.2 µs (3.5×) | — | **216.4 µs** | 216.8 µs (1.0×) | — |
| Ed448 | verify | - | 1.72 ms (4.1×) | — | **421.5 µs** | 427.4 µs (1.0×) | — |
| Ed25519 | batch-verify (per sig, n=64) | - | 19.8 µs | — | — | — | — |

#### AEAD and hash throughput at 16 KiB (higher is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 16384 | **242 MB/s** | 88 MB/s (2.7×) | 178 MB/s (1.4×) | 166 MB/s (1.5×) | 142 MB/s (1.7×) |
| AES-128-GCM | decrypt | 16384 | **241 MB/s** | 88 MB/s (2.7×) | 178 MB/s (1.4×) | 167 MB/s (1.4×) | 142 MB/s (1.7×) |
| AES-256-GCM | encrypt | 16384 | **204 MB/s** | 68 MB/s (3.0×) | 153 MB/s (1.3×) | 143 MB/s (1.4×) | 108 MB/s (1.9×) |
| AES-256-GCM | decrypt | 16384 | **204 MB/s** | 68 MB/s (3.0×) | 154 MB/s (1.3×) | 143 MB/s (1.4×) | 109 MB/s (1.9×) |
| ChaCha20-Poly1305 | encrypt | 16384 | 590 MB/s (1.2×) | **705 MB/s** | 657 MB/s (1.1×) | 654 MB/s (1.1×) | 679 MB/s (1.0×) |
| ChaCha20-Poly1305 | decrypt | 16384 | 591 MB/s (1.2×) | **704 MB/s** | 657 MB/s (1.1×) | 653 MB/s (1.1×) | 682 MB/s (1.0×) |
| SHA-256 | hash | 16384 | **559 MB/s** | 499 MB/s (1.1×) | 500 MB/s (1.1×) | 498 MB/s (1.1×) | 525 MB/s (1.1×) |
| SHA-384 | hash | 16384 | 846 MB/s (1.0×) | **877 MB/s** | 858 MB/s (1.0×) | 843 MB/s (1.0×) | 870 MB/s (1.0×) |
| SHA-512 | hash | 16384 | 840 MB/s (1.0×) | **879 MB/s** | 865 MB/s (1.0×) | 860 MB/s (1.0×) | 868 MB/s (1.0×) |
| SHA3-256 | hash | 16384 | 242 MB/s (2.7×) | 628 MB/s (1.0×) | 381 MB/s (1.7×) | 381 MB/s (1.7×) | **656 MB/s** |
| SHA3-384 | hash | 16384 | 182 MB/s (2.8×) | 479 MB/s (1.1×) | 300 MB/s (1.7×) | 299 MB/s (1.7×) | **503 MB/s** |
| SHA3-512 | hash | 16384 | 128 MB/s (2.7×) | 336 MB/s (1.0×) | 213 MB/s (1.7×) | 215 MB/s (1.6×) | **351 MB/s** |
| AEGIS-128L | encrypt | 16384 | 312 MB/s | — | — | — | — |
| AEGIS-128L | decrypt | 16384 | 315 MB/s | — | — | — | — |
| AEGIS-256 | encrypt | 16384 | 214 MB/s | — | — | — | — |
| AEGIS-256 | decrypt | 16384 | 210 MB/s | — | — | — | — |
| AEGIS-128X2 | encrypt | 16384 | 293 MB/s | — | — | — | — |
| AEGIS-128X2 | decrypt | 16384 | 293 MB/s | — | — | — | — |
| AEGIS-128X4 | encrypt | 16384 | 278 MB/s | — | — | — | — |
| AEGIS-128X4 | decrypt | 16384 | 277 MB/s | — | — | — | — |
| AEGIS-256X2 | encrypt | 16384 | 204 MB/s | — | — | — | — |
| AEGIS-256X2 | decrypt | 16384 | 204 MB/s | — | — | — | — |
| AEGIS-256X4 | encrypt | 16384 | 191 MB/s | — | — | — | — |
| AEGIS-256X4 | decrypt | 16384 | 192 MB/s | — | — | — | — |

#### AEAD and hash latency at 64 bytes (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 64 | 701 ns (1.2×) | 1.2 µs (1.9×) | **603 ns** | 643 ns (1.1×) | 723 ns (1.2×) |
| AES-128-GCM | decrypt | 64 | 700 ns (1.1×) | 1.2 µs (1.9×) | **615 ns** | 643 ns (1.0×) | 724 ns (1.2×) |
| AES-256-GCM | encrypt | 64 | 883 ns (1.3×) | 1.5 µs (2.2×) | **674 ns** | 717 ns (1.1×) | 917 ns (1.4×) |
| AES-256-GCM | decrypt | 64 | 872 ns (1.3×) | 1.5 µs (2.2×) | **684 ns** | 722 ns (1.1×) | 920 ns (1.3×) |
| ChaCha20-Poly1305 | encrypt | 64 | **247 ns** | 263 ns (1.1×) | 355 ns (1.4×) | 361 ns (1.5×) | 289 ns (1.2×) |
| ChaCha20-Poly1305 | decrypt | 64 | **249 ns** | 261 ns (1.1×) | 359 ns (1.4×) | 353 ns (1.4×) | 292 ns (1.2×) |
| SHA-256 | hash | 64 | **240 ns** | 290 ns (1.2×) | 314 ns (1.3×) | 315 ns (1.3×) | 264 ns (1.1×) |
| SHA-384 | hash | 64 | 181 ns (1.1×) | 170 ns (1.0×) | 199 ns (1.2×) | 194 ns (1.1×) | **169 ns** |
| SHA-512 | hash | 64 | 176 ns (1.0×) | 171 ns (1.0×) | 200 ns (1.2×) | 194 ns (1.1×) | **171 ns** |
| SHA3-256 | hash | 64 | 578 ns (2.3×) | 308 ns (1.2×) | 419 ns (1.7×) | 415 ns (1.7×) | **248 ns** |
| SHA3-384 | hash | 64 | 567 ns (2.3×) | 308 ns (1.2×) | 410 ns (1.7×) | 403 ns (1.6×) | **246 ns** |
| SHA3-512 | hash | 64 | 573 ns (2.3×) | 303 ns (1.2×) | 405 ns (1.7×) | 391 ns (1.6×) | **245 ns** |
| AEGIS-128L | encrypt | 64 | 2.0 µs | — | — | — | — |
| AEGIS-128L | decrypt | 64 | 2.0 µs | — | — | — | — |
| AEGIS-256 | encrypt | 64 | 2.1 µs | — | — | — | — |
| AEGIS-256 | decrypt | 64 | 2.1 µs | — | — | — | — |
| AEGIS-128X2 | encrypt | 64 | 3.9 µs | — | — | — | — |
| AEGIS-128X2 | decrypt | 64 | 3.8 µs | — | — | — | — |
| AEGIS-128X4 | encrypt | 64 | 7.4 µs | — | — | — | — |
| AEGIS-128X4 | decrypt | 64 | 7.4 µs | — | — | — | — |
| AEGIS-256X2 | encrypt | 64 | 3.9 µs | — | — | — | — |
| AEGIS-256X2 | decrypt | 64 | 3.9 µs | — | — | — | — |
| AEGIS-256X4 | encrypt | 64 | 7.5 µs | — | — | — | — |
| AEGIS-256X4 | decrypt | 64 | 7.5 µs | — | — | — | — |

#### KDF (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| HKDF-SHA256 | derive | 32 | **1.0 µs** | 1.4 µs (1.4×) | 2.4 µs (2.4×) | 2.1 µs (2.1×) | 1.2 µs (1.2×) |
| HKDF-SHA384 | derive | 32 | **1.4 µs** | 1.5 µs (1.1×) | 2.5 µs (1.9×) | 2.3 µs (1.7×) | 1.4 µs (1.0×) |
| SHAKE128 | derive | 32 | 585 ns (1.3×) | — | **440 ns** | 443 ns (1.0×) | — |
| SHAKE128 | derive | 1024 | 4.0 µs (1.5×) | — | **2.6 µs** | 2.6 µs (1.0×) | — |
| SHAKE256 | derive | 32 | 588 ns (1.4×) | — | 429 ns (1.0×) | **427 ns** | — |
| SHAKE256 | derive | 1024 | 4.5 µs (1.6×) | — | **2.9 µs** | 2.9 µs (1.0×) | — |

### wasm32-browser (headless Chromium 159, Web Worker, simd128)

#### Key exchange / KEMs (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| X25519 | keygen | - | **15.0 µs** | 20.0 µs (1.3×) | 16.3 µs (1.1×) | 16.1 µs (1.1×) | 15.0 µs (1.0×) |
| X25519 | encap | - | 57.3 µs (1.1×) | 59.8 µs (1.1×) | 53.0 µs (1.0×) | **52.8 µs** | 57.5 µs (1.1×) |
| X25519 | decap | - | 42.0 µs (1.1×) | 39.7 µs (1.1×) | 37.1 µs (1.0×) | **37.1 µs** | 42.3 µs (1.1×) |
| P-256 | keygen | - | 77.0 µs (3.3×) | 67.4 µs (2.9×) | 515.3 µs (21.9×) | 514.1 µs (21.9×) | **23.5 µs** |
| P-256 | encap | - | 388.7 µs (2.6×) | 286.8 µs (1.9×) | 1.03 ms (6.9×) | 1.02 ms (6.8×) | **149.7 µs** |
| P-256 | decap | - | 314.3 µs (2.5×) | 220.1 µs (1.7×) | 523.5 µs (4.2×) | 518.6 µs (4.1×) | **126.1 µs** |
| P-384 | keygen | - | 301.5 µs (3.6×) | 219.9 µs (2.6×) | 1.06 ms (12.6×) | 1.06 ms (12.6×) | **84.1 µs** |
| P-384 | encap | - | 1.61 ms (3.5×) | 1.00 ms (2.2×) | 2.12 ms (4.7×) | 2.12 ms (4.7×) | **454.3 µs** |
| P-384 | decap | - | 1.30 ms (3.5×) | 785.7 µs (2.1×) | 1.09 ms (2.9×) | 1.07 ms (2.8×) | **375.7 µs** |
| P-521 | keygen | - | 1.33 ms (11.7×) | **113.3 µs** | 3.57 ms (31.5×) | 3.57 ms (31.5×) | 166.1 µs (1.5×) |
| P-521 | encap | - | 2.72 ms (5.4×) | **506.0 µs** | 7.16 ms (14.2×) | 7.10 ms (14.0×) | 533.3 µs (1.1×) |
| P-521 | decap | - | 1.32 ms (3.6×) | 391.6 µs (1.1×) | 3.58 ms (9.6×) | 3.60 ms (9.7×) | **371.0 µs** |
| ML-KEM-768 | keygen | - | 47.9 µs (2.8×) | 22.2 µs (1.3×) | 29.7 µs (1.7×) | 29.5 µs (1.7×) | **17.2 µs** |
| ML-KEM-768 | encap | - | 46.5 µs (8.6×) | 20.7 µs (3.8×) | 13.7 µs (2.5×) | 13.8 µs (2.6×) | **5.4 µs** |
| ML-KEM-768 | decap | - | 62.5 µs (7.3×) | 19.0 µs (2.2×) | 21.6 µs (2.5×) | 21.7 µs (2.6×) | **8.5 µs** |
| ML-KEM-1024 | keygen | - | 73.3 µs (2.7×) | 31.7 µs (1.2×) | 45.5 µs (1.7×) | 45.3 µs (1.6×) | **27.5 µs** |
| ML-KEM-1024 | encap | - | 70.0 µs (10.2×) | 28.9 µs (4.2×) | 18.1 µs (2.6×) | 18.3 µs (2.7×) | **6.9 µs** |
| ML-KEM-1024 | decap | - | 89.3 µs (8.0×) | 27.7 µs (2.5×) | 28.4 µs (2.6×) | 28.5 µs (2.6×) | **11.1 µs** |
| X448 | keygen | - | 886.5 µs (3.5×) | — | **253.0 µs** | 253.6 µs (1.0×) | — |
| X448 | encap | - | 1.77 ms (3.1×) | — | **578.2 µs** | 578.3 µs (1.0×) | — |
| X448 | decap | - | 883.5 µs (2.7×) | — | 326.7 µs (1.0×) | **326.2 µs** | — |
| MLKEM768-P256 | keygen | - | **126.2 µs** | — | 594.8 µs (4.7×) | 595.5 µs (4.7×) | — |
| MLKEM768-P256 | encap | - | **435.9 µs** | — | 1.04 ms (2.4×) | 1.04 ms (2.4×) | — |
| MLKEM768-P256 | decap | - | **376.0 µs** | — | 543.7 µs (1.4×) | 546.3 µs (1.5×) | — |
| MLKEM768-X25519 | keygen | - | **63.8 µs** | — | 82.9 µs (1.3×) | 82.5 µs (1.3×) | — |
| MLKEM768-X25519 | encap | - | 105.6 µs (1.6×) | — | **67.3 µs** | 67.5 µs (1.0×) | — |
| MLKEM768-X25519 | decap | - | 105.4 µs (1.8×) | — | 59.3 µs (1.0×) | **59.2 µs** | — |
| MLKEM1024-P384 | keygen | - | **374.3 µs** | — | 1.16 ms (3.1×) | 1.17 ms (3.1×) | — |
| MLKEM1024-P384 | encap | - | **1.68 ms** | — | 2.13 ms (1.3×) | 2.16 ms (1.3×) | — |
| MLKEM1024-P384 | decap | - | 1.39 ms (1.3×) | — | **1.10 ms** | 1.10 ms (1.0×) | — |

#### Signatures (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| Ed25519 | keygen | - | **15.2 µs** | 20.1 µs (1.3×) | 16.5 µs (1.1×) | 16.4 µs (1.1×) | 15.4 µs (1.0×) |
| Ed25519 | sign | - | 16.0 µs (1.0×) | 16.8 µs (1.1×) | 16.2 µs (1.1×) | 16.0 µs (1.0×) | **15.3 µs** |
| Ed25519 | verify | - | **37.2 µs** | 51.1 µs (1.4×) | 44.4 µs (1.2×) | 43.5 µs (1.2×) | 37.7 µs (1.0×) |
| P-256 | keygen | - | 77.3 µs (3.2×) | 67.3 µs (2.8×) | 515.1 µs (21.1×) | 516.2 µs (21.1×) | **24.4 µs** |
| P-256 | sign | - | 86.8 µs (1.9×) | 98.1 µs (2.2×) | 551.8 µs (12.3×) | 550.7 µs (12.3×) | **44.8 µs** |
| P-256 | verify | - | 345.0 µs (2.6×) | 242.3 µs (1.8×) | 409.7 µs (3.1×) | 411.3 µs (3.1×) | **131.3 µs** |
| P-384 | keygen | - | 299.2 µs (3.5×) | 219.4 µs (2.6×) | 1.06 ms (12.4×) | 1.06 ms (12.4×) | **84.8 µs** |
| P-384 | sign | - | 316.1 µs (2.3×) | 287.5 µs (2.1×) | 1.14 ms (8.5×) | 1.15 ms (8.5×) | **135.3 µs** |
| P-384 | verify | - | 1.42 ms (3.6×) | 833.0 µs (2.1×) | 819.9 µs (2.1×) | 814.2 µs (2.1×) | **392.8 µs** |
| P-521 | keygen | - | 1.41 ms (12.5×) | **113.0 µs** | 3.58 ms (31.7×) | 3.55 ms (31.4×) | 164.6 µs (1.5×) |
| P-521 | sign | - | 1.35 ms (5.2×) | **260.4 µs** | 3.78 ms (14.5×) | 3.78 ms (14.5×) | 295.9 µs (1.1×) |
| P-521 | verify | - | 1.43 ms (3.0×) | 553.7 µs (1.2×) | 2.42 ms (5.0×) | 2.39 ms (5.0×) | **478.7 µs** |
| ML-DSA-44 | keygen | - | 270.3 µs (6.7×) | **40.2 µs** | 75.3 µs (1.9×) | 63.0 µs (1.6×) | 44.2 µs (1.1×) |
| ML-DSA-44 | sign | - | 950.5 µs (8.5×) | 155.7 µs (1.4×) | 347.1 µs (3.1×) | 277.9 µs (2.5×) | **111.5 µs** |
| ML-DSA-44 | verify | - | 119.8 µs (8.7×) | 39.1 µs (2.8×) | 75.9 µs (5.5×) | 59.0 µs (4.3×) | **13.8 µs** |
| ML-DSA-65 | keygen | - | 428.0 µs (5.7×) | **75.3 µs** | 139.0 µs (1.8×) | 121.4 µs (1.6×) | 81.3 µs (1.1×) |
| ML-DSA-65 | sign | - | 1.60 ms (9.3×) | 241.2 µs (1.4×) | 550.0 µs (3.2×) | 444.3 µs (2.6×) | **172.1 µs** |
| ML-DSA-65 | verify | - | 176.2 µs (9.8×) | 62.5 µs (3.5×) | 120.2 µs (6.7×) | 95.4 µs (5.3×) | **18.0 µs** |
| ML-DSA-87 | keygen | - | 624.7 µs (6.1×) | **102.6 µs** | 200.3 µs (2.0×) | 173.7 µs (1.7×) | 114.1 µs (1.1×) |
| ML-DSA-87 | sign | - | 1.74 ms (9.4×) | 292.3 µs (1.6×) | 661.8 µs (3.6×) | 538.6 µs (2.9×) | **185.4 µs** |
| ML-DSA-87 | verify | - | 257.3 µs (10.7×) | 101.1 µs (4.2×) | 196.4 µs (8.2×) | 160.1 µs (6.7×) | **24.1 µs** |
| Ed448 | keygen | - | 825.5 µs (3.3×) | — | 254.3 µs (1.0×) | **253.8 µs** | — |
| Ed448 | sign | - | 834.5 µs (3.3×) | — | 256.4 µs (1.0×) | **255.5 µs** | — |
| Ed448 | verify | - | 1.91 ms (5.4×) | — | **355.8 µs** | 360.9 µs (1.0×) | — |
| Ed25519 | batch-verify (per sig, n=64) | - | 17.1 µs | — | — | — | — |

#### AEAD and hash throughput at 16 KiB (higher is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 16384 | **225 MB/s** | 99 MB/s (2.3×) | 160 MB/s (1.4×) | 160 MB/s (1.4×) | 146 MB/s (1.5×) |
| AES-128-GCM | decrypt | 16384 | **224 MB/s** | 99 MB/s (2.3×) | 160 MB/s (1.4×) | 160 MB/s (1.4×) | 145 MB/s (1.5×) |
| AES-256-GCM | encrypt | 16384 | **191 MB/s** | 77 MB/s (2.5×) | 138 MB/s (1.4×) | 137 MB/s (1.4×) | 111 MB/s (1.7×) |
| AES-256-GCM | decrypt | 16384 | **191 MB/s** | 77 MB/s (2.5×) | 138 MB/s (1.4×) | 138 MB/s (1.4×) | 112 MB/s (1.7×) |
| ChaCha20-Poly1305 | encrypt | 16384 | 697 MB/s (1.1×) | **734 MB/s** | 652 MB/s (1.1×) | 654 MB/s (1.1×) | 707 MB/s (1.0×) |
| ChaCha20-Poly1305 | decrypt | 16384 | 697 MB/s (1.1×) | **746 MB/s** | 653 MB/s (1.1×) | 651 MB/s (1.1×) | 705 MB/s (1.1×) |
| SHA-256 | hash | 16384 | **546 MB/s** | 513 MB/s (1.1×) | 512 MB/s (1.1×) | 509 MB/s (1.1×) | 502 MB/s (1.1×) |
| SHA-384 | hash | 16384 | 826 MB/s (1.0×) | **865 MB/s** | 836 MB/s (1.0×) | 832 MB/s (1.0×) | 837 MB/s (1.0×) |
| SHA-512 | hash | 16384 | 825 MB/s (1.1×) | **870 MB/s** | 835 MB/s (1.0×) | 833 MB/s (1.0×) | 838 MB/s (1.0×) |
| SHA3-256 | hash | 16384 | 310 MB/s (2.6×) | 691 MB/s (1.2×) | 432 MB/s (1.9×) | 432 MB/s (1.9×) | **813 MB/s** |
| SHA3-384 | hash | 16384 | 237 MB/s (2.6×) | 530 MB/s (1.2×) | 340 MB/s (1.8×) | 339 MB/s (1.8×) | **627 MB/s** |
| SHA3-512 | hash | 16384 | 166 MB/s (2.6×) | 366 MB/s (1.2×) | 247 MB/s (1.7×) | 245 MB/s (1.8×) | **431 MB/s** |
| AEGIS-128L | encrypt | 16384 | 379 MB/s | — | — | — | — |
| AEGIS-128L | decrypt | 16384 | 381 MB/s | — | — | — | — |
| AEGIS-256 | encrypt | 16384 | 260 MB/s | — | — | — | — |
| AEGIS-256 | decrypt | 16384 | 257 MB/s | — | — | — | — |
| AEGIS-128X2 | encrypt | 16384 | 359 MB/s | — | — | — | — |
| AEGIS-128X2 | decrypt | 16384 | 358 MB/s | — | — | — | — |
| AEGIS-128X4 | encrypt | 16384 | 336 MB/s | — | — | — | — |
| AEGIS-128X4 | decrypt | 16384 | 339 MB/s | — | — | — | — |
| AEGIS-256X2 | encrypt | 16384 | 247 MB/s | — | — | — | — |
| AEGIS-256X2 | decrypt | 16384 | 247 MB/s | — | — | — | — |
| AEGIS-256X4 | encrypt | 16384 | 236 MB/s | — | — | — | — |
| AEGIS-256X4 | decrypt | 16384 | 236 MB/s | — | — | — | — |

#### AEAD and hash latency at 64 bytes (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| AES-128-GCM | encrypt | 64 | 710 ns (1.2×) | 1.0 µs (1.8×) | **574 ns** | 592 ns (1.0×) | 706 ns (1.2×) |
| AES-128-GCM | decrypt | 64 | 716 ns (1.2×) | 1.0 µs (1.7×) | **600 ns** | 600 ns (1.0×) | 703 ns (1.2×) |
| AES-256-GCM | encrypt | 64 | 887 ns (1.4×) | 1.3 µs (2.0×) | **655 ns** | 670 ns (1.0×) | 933 ns (1.4×) |
| AES-256-GCM | decrypt | 64 | 894 ns (1.3×) | 1.3 µs (1.9×) | **680 ns** | 683 ns (1.0×) | 913 ns (1.3×) |
| ChaCha20-Poly1305 | encrypt | 64 | **208 ns** | 221 ns (1.1×) | 294 ns (1.4×) | 289 ns (1.4×) | 246 ns (1.2×) |
| ChaCha20-Poly1305 | decrypt | 64 | **215 ns** | 232 ns (1.1×) | 303 ns (1.4×) | 295 ns (1.4×) | 247 ns (1.1×) |
| SHA-256 | hash | 64 | **239 ns** | 265 ns (1.1×) | 278 ns (1.2×) | 277 ns (1.2×) | 266 ns (1.1×) |
| SHA-384 | hash | 64 | 184 ns (1.1×) | **172 ns** | 182 ns (1.1×) | 186 ns (1.1×) | 176 ns (1.0×) |
| SHA-512 | hash | 64 | 179 ns (1.1×) | **170 ns** | 185 ns (1.1×) | 187 ns (1.1×) | 175 ns (1.0×) |
| SHA3-256 | hash | 64 | 449 ns (2.3×) | 275 ns (1.4×) | 357 ns (1.8×) | 358 ns (1.8×) | **199 ns** |
| SHA3-384 | hash | 64 | 446 ns (2.2×) | 275 ns (1.4×) | 351 ns (1.8×) | 351 ns (1.8×) | **200 ns** |
| SHA3-512 | hash | 64 | 449 ns (2.3×) | 273 ns (1.4×) | 343 ns (1.7×) | 343 ns (1.8×) | **196 ns** |
| AEGIS-128L | encrypt | 64 | 1.6 µs | — | — | — | — |
| AEGIS-128L | decrypt | 64 | 1.6 µs | — | — | — | — |
| AEGIS-256 | encrypt | 64 | 1.7 µs | — | — | — | — |
| AEGIS-256 | decrypt | 64 | 1.7 µs | — | — | — | — |
| AEGIS-128X2 | encrypt | 64 | 3.1 µs | — | — | — | — |
| AEGIS-128X2 | decrypt | 64 | 3.1 µs | — | — | — | — |
| AEGIS-128X4 | encrypt | 64 | 6.1 µs | — | — | — | — |
| AEGIS-128X4 | decrypt | 64 | 6.1 µs | — | — | — | — |
| AEGIS-256X2 | encrypt | 64 | 3.2 µs | — | — | — | — |
| AEGIS-256X2 | decrypt | 64 | 3.2 µs | — | — | — | — |
| AEGIS-256X4 | encrypt | 64 | 6.1 µs | — | — | — | — |
| AEGIS-256X4 | decrypt | 64 | 6.1 µs | — | — | — | — |

#### KDF (time per op, lower is better)

| alg | op | size | RustCrypto | aws-lc-rs | OpenSSL 3.5.10 | OpenSSL 4.1.1 | Rind |
|---|---|---:|---:|---:|---:|---:|---:|
| HKDF-SHA256 | derive | 32 | **1.0 µs** | 1.3 µs (1.2×) | 1.9 µs (1.9×) | 1.7 µs (1.7×) | 1.2 µs (1.1×) |
| HKDF-SHA384 | derive | 32 | **1.3 µs** | 1.4 µs (1.1×) | 2.2 µs (1.6×) | 2.0 µs (1.5×) | 1.4 µs (1.1×) |
| SHAKE128 | derive | 32 | 452 ns (1.2×) | — | **371 ns** | 373 ns (1.0×) | — |
| SHAKE128 | derive | 1024 | 3.1 µs (1.4×) | — | **2.3 µs** | 2.3 µs (1.0×) | — |
| SHAKE256 | derive | 32 | 456 ns (1.3×) | — | **360 ns** | 363 ns (1.0×) | — |
| SHAKE256 | derive | 1024 | 3.5 µs (1.4×) | — | **2.5 µs** | 2.5 µs (1.0×) | — |

