# wasm32-wasi-rustcrypto

Status: complete. Full benchmark run 2026-12-07 18:37:08-18:40:46 UTC (about 3.6 min, via bench-lock), exit 0.

## Build
- Host: Apple M4 Pro, macOS (Darwin 25.6.0). Not emulated (wasmtime JIT-compiles to native aarch64).
- Toolchain: rustc 1.98.1 (48a229cea 2026-09-01), cargo 1.98.1.
- Target: `wasm32-wasip1` (WASI preview 1). Chosen over wasip2 as the simplest; both build.
- Command (from `tool/`):
  `RUSTFLAGS="-C target-feature=+simd128" CARGO_TARGET_DIR=target/wasm32-wasi-rustcrypto cargo build --release --target wasm32-wasip1 --no-default-features --features rustcrypto`
- Profile: release, opt-level 3, thin LTO, codegen-units 1.
- RUSTFLAGS: `-C target-feature=+simd128` (wasm SIMD128 **on**). `cpt info` cpu features: `simd128`.
- Module: `tool/target/wasm32-wasi-rustcrypto/wasm32-wasip1/release/cpt.wasm` (1.55 MB).

## Runtime
- wasmtime 51.0.1 (af889753a 2026-12-04), `wasmtime run` with default settings: Cranelift,
  opt-level 2 (speed), wasm SIMD enabled, no fuel/epoch interruption. Only flag: `--dir <out>::/out`.
- Clock: `std::time::Instant` via WASI `clock_time_get` (monotonic). RNG: WASI `random_get`.
- Record labels: `--target wasm32-wasi --runtime "wasmtime 51.0.1"`, emulated = false.

## Crates (from `cpt info`)
aes-gcm 0.11.1, chacha20poly1305 0.11.0, sha2 0.11.3, sha3 0.12.0, shake 0.1.0, hkdf 0.13.0,
p256 0.14.0, p384 0.14.0, p521 0.14.0, ml-kem 0.3.4, ml-dsa 0.1.2, ed448-goldilocks 0.14.0-pre.15,
x448 0.14.0-pre.12, x25519-dalek 3.0.0, ed25519-dalek 3.0.0, aegis 0.9.22.
AEGIS uses the `aegis` crate's `pure-rust` feature on wasm32 (native builds use bundled libaegis C).
ECDSA signing: RFC 6979 + added randomness; ML-DSA signing hedged.

## Verify
`wasmtime run --dir vectors::/vectors cpt.wasm verify --vectors /vectors --backend rustcrypto`

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 94 | 0 | 0 |
| sig | 88 | 0 | 0 |
| aead | 63 | 0 | 0 |
| hash | 43 | 0 | 0 |
| kdf | 28 | 0 | 0 |
| **total** | **316** | **0** | **0** |

## Benchmark
`runners/wasm32-wasi-rustcrypto/run-bench.sh` (wasmtime wrapped in `scripts/bench-lock.sh`),
`--time-ms 500 --samples 3`, output `results/wasm32-wasi-rustcrypto.jsonl`.
Expected records: 133 (kem 30, sig 25, aead 54, hash 18, kdf 6).

## N/A (same as native rustcrypto)
- sig batch-verify for Ed448, P-256, P-384, P-521, ML-DSA-44/65/87: the respective crates have no
  batch verification API. Ed25519 batch-verify (ed25519-dalek `verify_batch`, 64 sigs) is measured.

## Caveats
- wasm32 has no AES/PMULL/SHA instructions: AES-GCM and SHA-2 use RustCrypto's portable
  (bitsliced / soft) code paths; AEGIS uses its pure-Rust software AES round, so expect AEGIS and
  AES-GCM to be far slower than native, and relative orderings may differ from native.
- Whether RustCrypto crates actually exploit simd128 varies by crate (most backends are scalar on
  wasm32); the flag mainly affects auto-vectorisation.
- 32-bit target: bignum/field arithmetic (P-curves, Ed448, X448) uses 32-bit limbs where the crates
  choose by pointer width, which penalises ECC versus native 64-bit.
- Built without `+wide-arithmetic` (only `+simd128`). The rind WASI agent saw broken timings and
  panics with a `+wide-arithmetic` build under wasmtime 51, so keep that flag off. The rind WASI
  combo uses the same setup (wasip1, simd128, wasmtime 51.0.1 defaults).

## Results summary (run 2026-12-07 18:37-18:40 UTC)
133 records, as expected (kem 30, sig 25, aead 54, hash 18, kdf 6). All are labelled
wasm32-wasi / "wasmtime 51.0.1" / emulated=false. No zero, negative or absurd values, no panics, and the
only stderr notices are the declared N/A lines.

Notable results (median ns/op; MB/s at 16 KiB):
- **Symmetric:** ChaCha20-Poly1305 is the fastest AEAD (590 MB/s). AES-128-GCM gets 242 MB/s and
  AES-256-GCM 204 MB/s (software AES). AEGIS-128L is the fastest AEGIS (312 MB/s at 16 KiB) but slow
  on short messages (2.0 us at 64 B versus 0.7 us for AES-128-GCM). The X2/X4 variants gain nothing:
  the pure-Rust code has no wide-AES SIMD on wasm, so X4 costs 7.4 us at 64 B and is no faster at
  16 KiB.
- **Hash:** SHA-512 and SHA-384 (840 MB/s) are faster than SHA-256 (560 MB/s), because wasm has
  native 64-bit integer ops and no SHA instructions. SHA3-256 gets 242 MB/s.
- **KEM:** ML-KEM-768 keygen/encap/decap take 54/53/72 us and X25519 15/64/48 us.
  The P-curves get much slower as size grows: P-256 encap 330 us, P-384 1.5 ms, P-521 2.7 ms. X448
  encap takes 1.57 ms. MLKEM768-X25519 encap (143 us) is far cheaper than MLKEM768-P256 encap
  (385 us).
- **Sig:** Ed25519 sign/verify take 16/45 us, and batch-verify costs 19.8 us per signature (2.3x
  faster than single verify). ML-DSA-65 sign/verify take 1.49 ms / 164 us. Ed448 is very slow (sign
  760 us, verify 1.72 ms), as are P-384/P-521 verify (about 1.3-1.45 ms).

Anomalies / observations:
- X25519 keygen (15 us) is about 4x cheaper than encap (64 us), because keygen uses a fixed-base
  precomputed table and encap also does a variable-base DH. This is expected and not a bug.
- In the P-521 and Ed448 results, keygen and sign cost about the same as one variable-base scalar
  multiplication. Unlike p256 and p384, the p521 dependency is configured without `precomputed-tables`, so this
  is expected.
- The phase A smoke test had SHA-256 about 1.4x slower than this run because of CPU contention
  during parallel builds. Those smoke numbers are not used.
