# crypto-perf-test — implementation spec

This is the contract shared by the test vectors, the CLI tool (`cpt`) and the per-target
benchmark runs. README.md lists the algorithms, libraries and targets.

Goal: **relative** performance comparison (library vs library, algorithm vs algorithm). Absolute
numbers do not need to be accurate. Emulated targets are allowed but must be flagged.

## Repository layout

```
SPEC.md                 this file
vectors/                test vectors (JSON, schema below) + vectors/SOURCES.md
tool/                   Rust crate `cpt` (the CLI)
  src/backend/rustcrypto.rs, aws_lc.rs, openssl.rs, rind.rs   one module per library
  src/hybrid.rs         generic hybrid KEM construction (draft-irtf-cfrg-concrete-hybrid-kems-04)
  src/bench.rs          timing harness (no criterion; must work on wasm32)
docker/<combo>/         Dockerfiles / build scripts per target+library combination
scripts/                helper scripts (incl. scripts/bench-lock.sh)
results/<combo>.jsonl   raw benchmark output, one JSON object per line
results/<combo>.md      notes from that run (build flags, CPU features, failures, N/A reasons)
RESULTS.md              aggregated comparison tables + commentary
```

`<combo>` = `<target>-<library>`, with target in
`aarch64-linux`, `amd64-linux`, `wasm32-wasi`, `wasm32-browser` and library in
`rustcrypto`, `aws-lc-rs`, `openssl-3.5.10`, `openssl-4.1.1`, `rind`.
`wasm32-wasi` means a WASI build run under wasmtime (`wasm32-wasip1` or `wasm32-wasip2`, whichever the
library supports; record which). `wasm32-browser` means headless Chromium via Playwright.

Libraries:
- RustCrypto: RustCrypto crates (aes-gcm, chacha20poly1305, sha2, sha3, hkdf, p256/p384/p521, ml-kem,
  ml-dsa, ed448-goldilocks, x448) plus `x25519-dalek`/`ed25519-dalek` and the `aegis` crate (pure-Rust
  feature where needed). Record exact crates in `cpt list` output.
- aws-lc-rs: the `aws-lc-rs` crate (native API, not the ring-compat API).
- OpenSSL: the system libcrypto of that exact version via `openssl`/`openssl-sys` crates, or direct FFI
  for EVP APIs the crate doesn't wrap (ML-KEM, ML-DSA, encapsulate/decapsulate, SHAKE).
- Rind: the `rind` crate (https://github.com/kixel-ai/rind, 0.5.x), native `rind::` API. It is new and
  pre-1.0; check docs.rs/rind for raw-key import / seed APIs. It has X-Wing but probably not the
  concrete hybrid KEMs, so its hybrids go through the generic `hybrid.rs` like everyone else.

## Algorithm identifiers (use these exact strings everywhere)

| Category | Algorithms | Ops |
|---|---|---|
| kem | `X25519` `X448` `P-256` `P-384` `P-521` `ML-KEM-768` `ML-KEM-1024` `MLKEM768-P256` `MLKEM768-X25519` `MLKEM1024-P384` | `keygen` `encap` `decap` |
| sig | `Ed25519` `Ed448` `P-256` `P-384` `P-521` `ML-DSA-44` `ML-DSA-65` `ML-DSA-87` | `keygen` `sign` `verify` `batch-verify` |
| aead | `AES-128-GCM` `AES-256-GCM` `ChaCha20-Poly1305` `AEGIS-128L` `AEGIS-256` `AEGIS-128X2` `AEGIS-128X4` `AEGIS-256X2` `AEGIS-256X4` | `encrypt` `decrypt` |
| hash | `SHA-256` `SHA-384` `SHA-512` `SHA3-256` `SHA3-384` `SHA3-512` | `hash` |
| kdf | `HKDF-SHA256` `HKDF-SHA384` `SHAKE128` `SHAKE256` | `derive` |

Semantics:
- **ECDH "KEMs"** (X25519, X448, P-256/384/521) are raw Diffie-Hellman used as a KEM, matching the
  "nominal group" of the hybrid draft: `encap(pk)` = generate ephemeral keypair, `ct` = ephemeral
  public key (X25519/X448 raw; P-curves SEC1 **uncompressed**), `ss` = raw DH output (x-coordinate for
  P-curves, fixed-length big-endian). `decap(sk, ct)` = DH(sk, ct). Not HPKE DHKEM.
- **Hybrid KEMs** follow draft-irtf-cfrg-concrete-hybrid-kems-04 exactly (seed expansion, key
  derivation, combiner, labels). They are built generically in `tool/src/hybrid.rs` on top of each
  backend's ML-KEM, ECDH and SHA3/SHAKE primitives, so every backend that has the component
  primitives gets the hybrid. If a backend lacks a needed primitive (e.g. SHAKE), the hybrid is N/A for
  that backend. Do not mix in another library's primitive.
- **ECDSA**: P-256 with SHA-256, P-384 with SHA-384, P-521 with SHA-512. Signatures on the wire in
  vectors are fixed-length `r||s` (IEEE P1363); backends convert to/from DER as needed. The time for the
  conversion is included in the measurement (it is negligible).
- **EdDSA**: pure Ed25519 / Ed448 (no ph, empty context).
- **ML-DSA**: FIPS 204 pure ML-DSA, empty context string, hedged (randomized) signing for benchmarks;
  deterministic signing is only used for vector checks where the backend supports it.
- **batch-verify**: only where the library has a native batch API (ed25519-dalek `verify_batch`).
  Otherwise not reported (N/A). Batch size 64, reported **per signature**.
- **AEAD**: 12-byte nonce for AES-GCM/ChaCha; AEGIS nonce sizes per its spec (16 B for 128*, 32 B for
  256*); 16-byte tags (AEGIS: 16-byte tag); AAD = 16 bytes in benchmarks.
- **HKDF**: extract+expand, IKM 32 B, salt 32 B, info 16 B, L = 32 B.
- **SHAKE**: input 32 B, output 32 B and 1024 B (reported with `size` = output length).

## Test vector format (`vectors/*.json`)

Five files: `kem.json`, `sig.json`, `aead.json`, `hash.json`, `kdf.json`. Each is
`{"vectors": [ {...}, ... ]}`. All byte strings are lowercase hex. Every vector has `"alg"`, `"id"`
(unique string), and `"source"` (short citation: RFC/Wycheproof file/NIST ACVP/draft section).

- hash: `{"alg","id","source","msg","md"}`
- kdf (HKDF): `{"alg","id","source","ikm","salt","info","len","okm"}`
- kdf (SHAKE): `{"alg","id","source","msg","len","out"}`
- aead: `{"alg","id","source","key","nonce","aad","pt","ct","tag","result"}` where `result` is
  `"valid"` or `"invalid"` (invalid = decryption must fail).
- sig: `{"alg","id","source","pk","msg","sig","result", "sk"?, "seed"?, "deterministic"?}`
  - Ed25519/Ed448: `pk` raw, `sk` raw private key (32/57 B). Deterministic signing: sign must equal `sig`.
  - ECDSA: `pk` SEC1 uncompressed, `sk` raw big-endian scalar (optional), `sig` r||s. Verify-only.
  - ML-DSA: `pk` FIPS 204 encoding, `seed` 32-byte keygen seed ξ (optional), `sk` expanded (optional),
    `deterministic`: true if `sig` was produced with deterministic signing (rnd = 0^32).
- kem: `{"alg","id","source","pk","ct","ss", "sk"?, "seed"?, "eseed"?}`
  - ECDH: `sk` raw scalar/private key, `pk` own public key, `ct` peer public key, `ss` DH output.
  - ML-KEM: `seed` = 64-byte d||z, `sk` = expanded decapsulation key (optional), `pk`, `ct`, `ss`.
    `eseed` = 32-byte encapsulation randomness m (optional; enables deterministic encap check).
  - Hybrid: as given by the draft's test vectors (`seed`, `pk`, `ct`, `ss`, `eseed` if available).

Vector checks a backend performs: everything it can import. If a backend can't import a key form
(e.g. aws-lc-rs ML-KEM private keys), it must at least do encap→decap and sign→verify round trips and
check public/derived values it *can* check. The tool reports each vector as pass / fail / skip(reason).

## CLI (`cpt`)

Backends are cargo features: `rustcrypto`, `aws-lc-rs`, `openssl`, `rind` (OpenSSL found through
`OPENSSL_DIR`; one build per OpenSSL version). A binary may contain one or more backends.

```
cpt list                                   # backends compiled in, and alg/op support matrix
cpt verify [--vectors DIR] [--backend B]   # run test vectors; exit non-zero on any failure
cpt bench  [--backend B] [--category C] [--alg A] [--op O] [--time-ms 500] [--samples 3]
           [--target T] [--runtime R] [--out FILE.jsonl]
cpt report results/*.jsonl                 # print markdown comparison tables to stdout
```

### Bench methodology (`tool/src/bench.rs`)
- Set up keys/messages/ciphertexts **outside** the timed region; use `std::hint::black_box`.
- Warmup ~100 ms, then `--samples` samples of about `--time-ms` each (iteration count calibrated
  per sample). Report the **median** ns/op across samples.
- Clock: `std::time::Instant` (native, WASI); the browser build uses `performance.now()`
  (e.g. the `web-time` crate).
- Sizes: aead and hash at 64, 1024 and 16384 bytes; kdf as above; kem and sig have `size: null`.
- Single-threaded.

### Output record (one JSON object per line)
```json
{"target":"aarch64-linux","runtime":"docker linux/arm64","emulated":false,
 "library":"openssl","library_version":"3.5.10","backend":"openssl",
 "category":"aead","alg":"AES-128-GCM","op":"encrypt","size":1024,
 "iters":123456,"ns_per_op":812.3,"ops_per_sec":1231072.0,"mb_per_sec":1260.6,
 "note":null}
```
`mb_per_sec` = size / ns_per_op * 1e3 (MB = 1e6 bytes), null when size is null. Unsupported
alg/op combinations are **not** emitted as measurements; `cpt list` / results notes explain N/A.

## Benchmark-run rules
- Only one benchmark may run at a time on this machine. Wrap every `cpt bench` invocation (including
  inside `docker run`) with `scripts/bench-lock.sh <cmd...>`, which holds a global mkdir-based lock in
  `/tmp/cpt-bench.lock`. Builds don't need the lock.
- `cpt verify` must pass (or skip with a stated reason) before benchmarking a combo.
- Record the exact toolchain and crate versions, RUSTFLAGS, CPU features detected and the
  emulation status in `results/<combo>.md`.
