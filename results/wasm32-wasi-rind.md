# wasm32-wasi-rind

Library **rind 0.5.0** (`rind::` native API) compiled to **wasm32-wasip1** and run under
**wasmtime 51.0.1** on the macOS host (Apple M4 Pro, macOS 26.7.3). Not emulated (wasm JIT-compiled
by Cranelift to native aarch64).

Status: benchmark complete. Full run 2026-12-07 19:40:55 to 19:43:08 CET (about 2 min after a short wait
for the lock), `runners/wasm32-wasi-rind/run-bench.sh`, SPEC defaults (`--time-ms 500 --samples 3`,
warmup 100 ms). Output `results/wasm32-wasi-rind.jsonl`: 77 records, as expected; all ns_per_op > 0,
minimum iteration count per sample 2514.

## Build

From `tool/`:

```sh
RUSTFLAGS="-C target-feature=+simd128" CARGO_TARGET_DIR=target/wasm32-wasi-rind \
  cargo build --release --target wasm32-wasip1 --no-default-features --features rind
```

- Module: `tool/target/wasm32-wasi-rind/wasm32-wasip1/release/cpt.wasm` (1,374,167 bytes,
  sha256 `a36e9ddbcd1510aafb1143f4d6827abac541016ab821ea521684d6b328a900e3`).
- Toolchain: rustc 1.98.1 (48a229cea 2026-09-01), cargo 1.98.1; release profile opt-level=3,
  thin LTO, codegen-units=1.
- Target: `wasm32-wasip1` (chosen to match the other wasm32-wasi combos; rind's CI tests
  wasm32-wasip2, and that target also builds `cpt`, but it was not needed).
- RUSTFLAGS: `-C target-feature=+simd128` (same as wasm32-wasi-rustcrypto / aws-lc-rs). rind has
  no explicit wasm SIMD code (no `simd128` intrinsics in its source), so simd128 only affects
  LLVM auto-vectorization.
- Crates: rind 0.5.0 (default features `ml-dsa`, `slh-dsa`) with its deps curve25519-dalek 5.1.0,
  fiat-crypto 0.3.0, libcrux-poly1305 0.0.8 / libcrux-hacl-rs 0.0.7, getrandom 0.4.4.
- **rind backend on wasm32: `rind_backend="portable"`** (its build.rs selects assembly backends
  only for x86_64/aarch64/armv7; everything else is the portable pure-Rust backend), with
  **`rind_limb="32"`** (32-bit limbs for public-key arithmetic, because `wide-arithmetic` is not
  enabled; see caveats). No AES hardware (`cpt info`: `AES hardware: false`), so AES-GCM uses
  rind's portable constant-time software AES/GHASH. aarch64 DIT toggling does not apply on wasm.

## Runtime

`wasmtime run --dir <outdir>::/out cpt.wasm bench --backend rind ...` with wasmtime defaults:
Cranelift compiler, opt-level 2 (speed), SIMD proposal enabled, no fuel/epoch interruption,
compilation cache default. Record labels: `target=wasm32-wasi`,
`runtime="wasmtime 51.0.1 (wasm32-wasip1)"`, `emulated=false`.

`cpt info` (under wasmtime):

```
target: wasm32-wasip1
profile: release
rustflags: -C target-feature=+simd128
default record target/runtime: wasm32-wasi / wasmtime
cpu features: simd128
backend rind: crate: rind 0.5.0 (native rind:: API, default features ml-dsa + slh-dsa); AES hardware: false; ...
```

## Verify

`wasmtime run --dir ../vectors::/vectors cpt.wasm verify --vectors /vectors --backend rind`:

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 53 | 0 | 37 |
| sig | 74 | 0 | 12 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 13 | 0 | 15 |
| **total** | **214** | **0** | **96** |

Identical to the native rind counts. All 96 skips are N/A declared by `cpt list`: hybrid KEMs (30,
need SHAKE256), AEGIS (32), Ed448 (12), X448 (7), SHAKE128/256 (15). 15 passing ML-DSA vectors
skip the deterministic-signing sub-check (rind has no deterministic ML-DSA signing API).

## N/A (not measured)

X448, Ed448 (rind has neither); MLKEM768-P256 / MLKEM768-X25519 / MLKEM1024-P384 (generic hybrid
needs SHAKE256, which rind does not expose; rind's native X-Wing is not used per SPEC); all AEGIS
variants (no AEGIS in rind); SHAKE128/SHAKE256 (no public XOF API); batch-verify for all sig algs
(no batch API).

Expected records for a full run: 77 (kem 18, sig 21, aead 18, hash 18, kdf 2).

## Caveats

- **wide-arithmetic variant rejected.** rind's build.rs uses 64-bit limbs on wasm32 when the
  `wide-arithmetic` target feature is on, and wasmtime 51 enables that proposal by default. I built
  a variant with `RUSTFLAGS="-C target-feature=+simd128,+wide-arithmetic"`
  (`tool/target/wasm32-wasi-rind-wide/`). It passes `cpt verify` (214/0/96), but `cpt bench` is
  broken: intermittent panics in std's float formatting (`flt2dec/mod.rs:184: assertion failed:
  buf[0] > b'0'`, also with wasmtime `-O opt-level=0`) and impossible timings (X25519 keygen
  ~27 ns/op vs ~24+ µs with the primary build). That suggests a miscompile of 128-bit
  multiply/add in either LLVM's wide-arithmetic lowering or Cranelift's aarch64 lowering (the
  benchmark timing math in std/cpt is also compiled with it). Not investigated further; the
  primary results use 32-bit limbs, so rind's public-key ops on wasm are likely slower than they
  could be with a working wide-arithmetic toolchain.
- Single-threaded; wasm has no constant-time guarantees beyond what the source provides.
- WASI clock (`Instant`) resolution under wasmtime is the host monotonic clock (ns).

## Results summary

The comparisons below come from `cpt report` over this file, `aarch64-linux-rind.jsonl` (native rind,
same machine, in Docker) and `wasm32-wasi-rustcrypto.jsonl` (same target and runtime).

- **Overhead vs native rind (aarch64 assembly backend).** Curve25519 (X25519 and Ed25519) is about
  3.9x slower. P-256, P-384 and P-521 are 4-9x slower. ML-DSA is 3-4x slower. AES-128-GCM is
  about 70x slower (142 MB/s vs ~10 GB/s): there are no AES/PMULL instructions on wasm, so it falls
  back to constant-time software AES. ChaCha20-Poly1305 (680 MB/s) and SHA-256 (525 MB/s) are
  4-6x slower. **ML-KEM and SHA-3 are barely slower** than native (ML-KEM-768 encap 1.16x, SHA3-256
  at 16 KiB 1.09x), so rind's native Keccak gains little over the portable code.
- **vs RustCrypto on wasm32-wasi.** X25519 and Ed25519 are essentially identical; rind uses
  curve25519-dalek for these, as does RustCrypto. rind is much faster for P-256, P-384 and P-521
  (2-4x; P-521 keygen 7x), ML-KEM (6-13x), ML-DSA (5-35x; ML-DSA-65 sign 8x) and SHA-3 (2.7x).
  RustCrypto is faster for AES-GCM (242 vs 142 MB/s at 16 KiB). ChaCha20-Poly1305 and SHA-2 are
  within about 15% of each other.

## Anomalies and observations

- On wasm, P-521 ECDH decap (406 µs) is slightly *faster* than P-384 decap (423 µs), and P-521
  encap is only 15% slower than P-384. rind's P-521 field (a Mersenne prime with fiat-crypto
  arithmetic) evidently suits 32-bit limbs better than its generic P-384 Montgomery code. Native
  rind does not show this ordering.
- SHA-384 and SHA-512 (870 MB/s) are faster than SHA-256 (525 MB/s). This is expected: wasm has
  native i64, and SHA-512 processes 128-byte blocks.
- X25519 encap ≈ keygen + decap (15 + 49 ≈ 64 µs), which is consistent.
- AES-GCM encrypt and decrypt are identical; the AEAD API is in-place, so input is copied first,
  and that copy is negligible.
- No obviously absurd values. The lock serializes benchmarks only; I did not check whether builds
  by other agents were running at the same time. Encrypt/decrypt pairs and same-cost rows agree
  closely, so noise appears low.
