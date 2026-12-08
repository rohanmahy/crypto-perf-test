# cpt — crypto-perf-test CLI

`cpt` verifies crypto libraries against `vectors/*.json` and benchmarks them, following
[`../SPEC.md`](../SPEC.md). Each library is a cargo feature (a "backend"):

| feature | library | notes |
|---|---|---|
| `rustcrypto` (default) | RustCrypto crates + x25519/ed25519-dalek + `aegis` | pure Rust except AEGIS, which uses the `aegis` crate's bundled libaegis C code natively and its `pure-rust` feature on wasm32 |
| `aws-lc-rs` | `aws-lc-rs` (native API) | needs a C toolchain + cmake to build AWS-LC |
| `openssl` | system libcrypto via `openssl`/`openssl-sys` + raw EVP FFI | one build per OpenSSL version, found through `OPENSSL_DIR` |
| `rind` | `rind` 0.5 (native `rind::` API) | pure Rust (assembly in Rust source) |
| `p384-rs` | [`p384-rs`](https://github.com/rohanmahy/p384-rs) 0.1.0, git rev `eca0be4` (features `hazmat`, `std`) | P-384 only: ECDSA-SHA384 + raw ECDH. Pure Rust; field arithmetic in inline asm on aarch64/x86_64 (x86_64: BMI2+ADX MULX path chosen by CPUID, baseline `mul`/`adc` otherwise), SIMD128 on wasm32 when built with `+simd128`, portable otherwise |
| `ed448-rs` | [`ed448-rs`](https://github.com/rohanmahy/ed448-rs) 0.1.0, git rev `63c5fe6` (feature `hazmat`) | Ed448 + raw X448 only. Pure Rust; field arithmetic in inline asm on aarch64/x86_64 (baseline instructions only, no BMI2/ADX path), SIMD128 on wasm32 with `+simd128`, portable otherwise |

A binary may contain several backends; `--backend` selects among them.

## Commands

```
cpt list                                   # backends compiled in + alg/op support matrix (markdown)
cpt info                                   # target, RUSTFLAGS, detected CPU features, crate versions
cpt verify [--vectors DIR] [--backend B] [-v]
cpt bench  [--backend B] [--category C] [--alg A] [--op O] [--time-ms 500] [--samples 3]
           [--warmup-ms 100] [--target T] [--runtime R] [--emulated] [--out FILE.jsonl] [--append]
cpt report results/*.jsonl                 # markdown comparison tables on stdout
```

- `--backend/--category/--alg/--op` take comma-separated lists of exact identifiers.
- `verify` looks for vectors in `--vectors`, `$CPT_VECTORS`, `./vectors`, `../vectors`. It prints
  every non-passing vector (and passing vectors that skipped some sub-checks; `-v` prints all),
  then a per-backend/category summary, and exits 1 on any failure.
- `bench` writes JSONL records (SPEC.md "Output record") to `--out` (truncated unless
  `--append`) or stdout; progress and N/A lines go to stderr. `--target`/`--runtime` default to
  the compile target (`aarch64-linux`, `amd64-linux`, `wasm32-wasi`, `wasm32-browser`,
  `aarch64-macos`) and `native`/`wasmtime`/`browser`. Pass `--emulated` under QEMU etc.
- **Always** run benchmarks through `../scripts/bench-lock.sh` (on the host, around `docker run`
  or `wasmtime` too).

## Building

```sh
cd tool
cargo build --release                                            # rustcrypto only
cargo build --release --no-default-features --features aws-lc-rs
cargo build --release --no-default-features --features rind
cargo build --release --no-default-features --features p384-rs     # or ed448-rs, or p384-rs,ed448-rs
cargo build --release --features rustcrypto,aws-lc-rs,rind        # several backends in one binary
OPENSSL_DIR=/opt/openssl cargo build --release --no-default-features --features openssl
cargo test                                                       # unit tests (hybrid, records, DER)
```

Use a separate `CARGO_TARGET_DIR` per feature set when building concurrently.

### p384-rs / ed448-rs

Single-purpose curve libraries, pulled as git dependencies pinned to a revision (Cargo.lock
records it; `library_version` is `"<crate version> (<short rev>)"`). Both take
caller-supplied randomness: the backends draw it from the OS with `getrandom` inside every timed
keygen / sign / encap. KEM rows use the crates' `hazmat` raw DH (`p384_rs::hazmat::{mul_base,
ecdh}`, `ed448_rs::hazmat::{x448_base, x448}`), not their RFC 9180 DHKEMs. Signatures use the
cached `SigningKey` / `VerifyingKey` objects, built outside the timed region. p384-rs's
`VerifyingKey` precomputes wNAF tables for Q and 2^192·Q (~6 KiB), more than other libraries'
parsed public keys hold; `cargo run --release --no-default-features --features p384-rs,ed448-rs
--example oneshot` times the one-shot (raw-bytes) APIs against the cached ones for results notes.
`cpt info` / `cpt list` print the field backend compiled in. Linux image: `docker/small/Dockerfile`.

### OpenSSL

OpenSSL is built from the official tarball in Docker: see [`../docker/README.md`](../docker/README.md)
(`docker/openssl/Dockerfile`, `--build-arg OPENSSL_VERSION=3.5.10|4.1.1`). See that file for the
openssl-sys workaround for OpenSSL 4.x.

### Linux (rustcrypto + aws-lc-rs + rind)

`docker/native/Dockerfile`, see [`../docker/README.md`](../docker/README.md).

### WASI (wasmtime)

```sh
rustup target add wasm32-wasip1 wasm32-wasip2
cargo build --release --target wasm32-wasip1 --no-default-features --features rustcrypto
wasmtime run --dir ../vectors::/vectors target/wasm32-wasip1/release/cpt.wasm verify --vectors /vectors
../scripts/bench-lock.sh wasmtime run --dir .::/out target/wasm32-wasip1/release/cpt.wasm \
    bench --out /out/wasm32-wasi-rustcrypto.jsonl
```

`wasm32-wasip2` also builds (`target/wasm32-wasip2/release/cpt.wasm`, run with `wasmtime run`
the same way). On wasm32 the `aegis` crate is built with its `pure-rust` feature. `cpt info`
reports `simd128` if built with `RUSTFLAGS="-C target-feature=+simd128"`.

### Browser (wasm32-unknown-unknown)

The library target (`cpt::...`) contains all backend-neutral logic and compiles for
`wasm32-unknown-unknown` (`cargo build --lib --target wasm32-unknown-unknown --no-default-features
--features rustcrypto`); `getrandom` uses its `wasm_js` backend there and the clock is `web_time`
(`performance.now()`). A wasm-bindgen wrapper only needs to call:

- `cpt::backend::all()` / `cpt::backend::find(name)`
- `cpt::vectors::parse(category, json_text)` + `cpt::verify::verify_category(backend, category, &vectors)`
- `cpt::bench::run(backend, &Filter, &Opts, &Env, on_record, log)` with `Env { target: "wasm32-browser", runtime: "chromium ...", .. }`
- `cpt::record::Record::to_line()` and `cpt::report::list(&backends)`

## Design

- `src/api.rs` — backend traits. Keys are imported/generated once into opaque objects
  (`KemPrivate`, `SigPublic`, `AeadKey`, ...), so parsing and expansion happen outside timed
  regions. Keygen must compute the public key. Unsupported (category, alg, op) triples are
  declared explicitly by each backend with a reason (`Backend::unsupported`); import limitations
  (cannot load a seed, an expanded key, no deterministic API) surface as `Error::Unsupported`
  and become verify skips with that reason.
- `src/hybrid.rs` — the three hybrid KEMs of draft-irtf-cfrg-concrete-hybrid-kems-04 (CG
  framework of draft-irtf-cfrg-hybrid-kems-12): SHAKE256 PRG seed expansion, RandomScalar
  rejection sampling, C2PRI combiner `SHA3-256(ss_PQ || ss_T || ct_T || ek_T || label)`, labels,
  and EncapsDerand (randomness = ML-KEM m || group seed). It uses only the selected backend's
  ML-KEM (seed import = DeriveKeyPair), ECDH (raw-scalar import), SHA3-256 and SHAKE256. If any is
  missing the hybrid is N/A for that backend. The private-key object keeps the expanded component
  keys (the draft re-expands the 32-byte seed in every Decaps; outputs are identical, and this
  matches how the component KEMs are benchmarked).
- `src/verify.rs` — per vector, every check the backend can run (seed/sk import → public key,
  decap, deterministic encap/sign, verify, AEAD seal/open, rejection of invalid vectors), plus
  per-algorithm round trips (`roundtrip:<alg>`) and batch verification (`batch:<alg>`).
- `src/bench.rs` — warmup ~100 ms (doubling batches, also estimates cost), then `--samples`
  samples of ~`--time-ms` each with a calibrated iteration count; median ns/op;
  `std::hint::black_box`; single-threaded; clock `web_time::Instant`.

### Benchmark inputs

| category | op | input |
|---|---|---|
| kem | keygen / encap / decap | fresh key pair; decap of a ciphertext from encap |
| sig | sign / verify | 32-byte random message; ML-DSA hedged, ECDSA library-default randomized (RustCrypto: RFC 6979 + extra entropy), EdDSA deterministic |
| sig | batch-verify | 64 distinct keys/messages/signatures, reported per signature (`note`) |
| aead | encrypt / decrypt | 64 / 1024 / 16384-byte messages, 16-byte AAD, detached 16-byte tag, out-of-place buffers |
| hash | hash | 64 / 1024 / 16384-byte messages |
| kdf | HKDF derive | salt 32 B, IKM 32 B, info 16 B, L = 32 (`size` = 32) |
| kdf | SHAKE derive | input 32 B, output 32 and 1024 B (`size` = output length) |

## Support matrix

As printed by `cpt list` from a binary with all six backends (the N/A declarations do not
depend on the OpenSSL version; 3.5.10 and 4.1.1 print the same). Reuse the reasons in RESULTS.md.

`yes` = measured; `N/A[n]` = not supported, reason below.

| category | alg | op | rustcrypto | aws-lc-rs | openssl | rind | p384-rs | ed448-rs |
|---|---|---|---|---|---|---|---|---|
| kem | X25519 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | X25519 | encap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | X25519 | decap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | X448 | keygen | yes | N/A[3] | yes | N/A[4] | N/A[1] | yes |
| kem | X448 | encap | yes | N/A[3] | yes | N/A[4] | N/A[1] | yes |
| kem | X448 | decap | yes | N/A[3] | yes | N/A[4] | N/A[1] | yes |
| kem | P-256 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | P-256 | encap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | P-256 | decap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | P-384 | keygen | yes | yes | yes | yes | yes | N/A[2] |
| kem | P-384 | encap | yes | yes | yes | yes | yes | N/A[2] |
| kem | P-384 | decap | yes | yes | yes | yes | yes | N/A[2] |
| kem | P-521 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | P-521 | encap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | P-521 | decap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | ML-KEM-768 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | ML-KEM-768 | encap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | ML-KEM-768 | decap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | ML-KEM-1024 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | ML-KEM-1024 | encap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | ML-KEM-1024 | decap | yes | yes | yes | yes | N/A[1] | N/A[2] |
| kem | MLKEM768-P256 | keygen | yes | N/A[5] | yes | N/A[6] | N/A[7] | N/A[8] |
| kem | MLKEM768-P256 | encap | yes | N/A[5] | yes | N/A[6] | N/A[7] | N/A[8] |
| kem | MLKEM768-P256 | decap | yes | N/A[5] | yes | N/A[6] | N/A[7] | N/A[8] |
| kem | MLKEM768-X25519 | keygen | yes | N/A[5] | yes | N/A[6] | N/A[7] | N/A[8] |
| kem | MLKEM768-X25519 | encap | yes | N/A[5] | yes | N/A[6] | N/A[7] | N/A[8] |
| kem | MLKEM768-X25519 | decap | yes | N/A[5] | yes | N/A[6] | N/A[7] | N/A[8] |
| kem | MLKEM1024-P384 | keygen | yes | N/A[5] | yes | N/A[6] | N/A[7] | N/A[8] |
| kem | MLKEM1024-P384 | encap | yes | N/A[5] | yes | N/A[6] | N/A[7] | N/A[8] |
| kem | MLKEM1024-P384 | decap | yes | N/A[5] | yes | N/A[6] | N/A[7] | N/A[8] |
| sig | Ed25519 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | Ed25519 | sign | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | Ed25519 | verify | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | Ed25519 | batch-verify | yes | N/A[9] | N/A[10] | N/A[11] | N/A[1] | N/A[2] |
| sig | Ed448 | keygen | yes | N/A[12] | yes | N/A[13] | N/A[1] | yes |
| sig | Ed448 | sign | yes | N/A[12] | yes | N/A[13] | N/A[1] | yes |
| sig | Ed448 | verify | yes | N/A[12] | yes | N/A[13] | N/A[1] | yes |
| sig | Ed448 | batch-verify | N/A[14] | N/A[12] | N/A[10] | N/A[13] | N/A[1] | N/A[15] |
| sig | P-256 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | P-256 | sign | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | P-256 | verify | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | P-256 | batch-verify | N/A[16] | N/A[9] | N/A[10] | N/A[11] | N/A[1] | N/A[2] |
| sig | P-384 | keygen | yes | yes | yes | yes | yes | N/A[2] |
| sig | P-384 | sign | yes | yes | yes | yes | yes | N/A[2] |
| sig | P-384 | verify | yes | yes | yes | yes | yes | N/A[2] |
| sig | P-384 | batch-verify | N/A[17] | N/A[9] | N/A[10] | N/A[11] | N/A[18] | N/A[2] |
| sig | P-521 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | P-521 | sign | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | P-521 | verify | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | P-521 | batch-verify | N/A[19] | N/A[9] | N/A[10] | N/A[11] | N/A[1] | N/A[2] |
| sig | ML-DSA-44 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | ML-DSA-44 | sign | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | ML-DSA-44 | verify | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | ML-DSA-44 | batch-verify | N/A[20] | N/A[9] | N/A[10] | N/A[11] | N/A[1] | N/A[2] |
| sig | ML-DSA-65 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | ML-DSA-65 | sign | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | ML-DSA-65 | verify | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | ML-DSA-65 | batch-verify | N/A[20] | N/A[9] | N/A[10] | N/A[11] | N/A[1] | N/A[2] |
| sig | ML-DSA-87 | keygen | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | ML-DSA-87 | sign | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | ML-DSA-87 | verify | yes | yes | yes | yes | N/A[1] | N/A[2] |
| sig | ML-DSA-87 | batch-verify | N/A[20] | N/A[9] | N/A[10] | N/A[11] | N/A[1] | N/A[2] |
| aead | AES-128-GCM | encrypt | yes | yes | yes | yes | N/A[21] | N/A[22] |
| aead | AES-128-GCM | decrypt | yes | yes | yes | yes | N/A[21] | N/A[22] |
| aead | AES-256-GCM | encrypt | yes | yes | yes | yes | N/A[21] | N/A[22] |
| aead | AES-256-GCM | decrypt | yes | yes | yes | yes | N/A[21] | N/A[22] |
| aead | ChaCha20-Poly1305 | encrypt | yes | yes | yes | yes | N/A[21] | N/A[22] |
| aead | ChaCha20-Poly1305 | decrypt | yes | yes | yes | yes | N/A[21] | N/A[22] |
| aead | AEGIS-128L | encrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-128L | decrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-256 | encrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-256 | decrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-128X2 | encrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-128X2 | decrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-128X4 | encrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-128X4 | decrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-256X2 | encrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-256X2 | decrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-256X4 | encrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| aead | AEGIS-256X4 | decrypt | yes | N/A[23] | N/A[24] | N/A[25] | N/A[21] | N/A[22] |
| hash | SHA-256 | hash | yes | yes | yes | yes | N/A[21] | N/A[22] |
| hash | SHA-384 | hash | yes | yes | yes | yes | N/A[21] | N/A[22] |
| hash | SHA-512 | hash | yes | yes | yes | yes | N/A[21] | N/A[22] |
| hash | SHA3-256 | hash | yes | yes | yes | yes | N/A[21] | N/A[22] |
| hash | SHA3-384 | hash | yes | yes | yes | yes | N/A[21] | N/A[22] |
| hash | SHA3-512 | hash | yes | yes | yes | yes | N/A[21] | N/A[22] |
| kdf | HKDF-SHA256 | derive | yes | yes | yes | yes | N/A[21] | N/A[22] |
| kdf | HKDF-SHA384 | derive | yes | yes | yes | yes | N/A[21] | N/A[22] |
| kdf | SHAKE128 | derive | yes | N/A[26] | yes | N/A[27] | N/A[21] | N/A[22] |
| kdf | SHAKE256 | derive | yes | N/A[26] | yes | N/A[27] | N/A[21] | N/A[22] |

N/A reasons:

1. p384-rs: p384-rs implements only P-384 (ECDSA-SHA384 and ECDH)
2. ed448-rs: ed448-rs implements only Ed448 and X448
3. aws-lc-rs: aws-lc-rs has no X448
4. rind: rind has no X448
5. aws-lc-rs: aws-lc-rs has no ML-KEM DeriveKeyPair(seed) import (only expanded-dk import) and no SHAKE256 API, both needed by the draft's seed expansion
6. rind: needs SHAKE256 (PRG), which rind does not expose; rind's native X-Wing is not used because SPEC.md requires the generic hybrid construction
7. p384-rs: p384-rs has no ML-KEM (SPEC.md forbids mixing in another library's primitive)
8. ed448-rs: ed448-rs has no ML-KEM (SPEC.md forbids mixing in another library's primitive)
9. aws-lc-rs: aws-lc-rs has no batch verification API
10. openssl: OpenSSL has no batch signature verification API
11. rind: rind has no batch verification API
12. aws-lc-rs: aws-lc-rs has no Ed448
13. rind: rind has no Ed448
14. rustcrypto: ed448-goldilocks has no batch verification API
15. ed448-rs: ed448-rs has no batch verification API
16. rustcrypto: p256/ecdsa crate has no batch verification API
17. rustcrypto: p384/ecdsa crate has no batch verification API
18. p384-rs: p384-rs has no batch verification API
19. rustcrypto: p521/ecdsa crate has no batch verification API
20. rustcrypto: ml-dsa crate has no batch verification API
21. p384-rs: p384-rs is a P-384-only library (its SHA-384/HMAC/HKDF are internal building blocks; hazmat::sha384 exists but is out of scope)
22. ed448-rs: ed448-rs is an Ed448/X448-only library (its SHAKE256/SHA-512/HKDF-SHA512 are internal building blocks exposed under hazmat for testing; out of scope)
23. aws-lc-rs: aws-lc-rs has no AEGIS
24. openssl: OpenSSL has no AEGIS implementation
25. rind: rind has no AEGIS
26. aws-lc-rs: aws-lc-rs exposes no SHAKE/XOF API (AWS-LC has EVP_shake128/256, but only via aws-lc-sys FFI)
27. rind: rind has no public SHAKE/XOF API (SHAKE is internal to its ML-KEM/ML-DSA)
