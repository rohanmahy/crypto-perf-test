# aarch64-linux × rind

Status: done. Full benchmark run 2026-12-07 18:33:45Z to 18:35:52Z (UTC), about 2 minutes, through
`runners/aarch64-linux-rind/run-bench.sh` under `scripts/bench-lock.sh` with SPEC defaults
(`--time-ms 500 --samples 3`). No other benchmark was running. Output: `results/aarch64-linux-rind.jsonl`.

## Build method

- Image `cpt-native:arm64`, built from `docker/native/Dockerfile` (default build args:
  `FEATURES=rustcrypto,aws-lc-rs,rind`, `RUSTFLAGS` empty) with `docker build --platform linux/arm64`.
  One binary carries three backends; this combo uses `--backend rind`. The image is newer than
  every file in `tool/`, `vectors/` and `docker/native/`.
- `cargo build --release --locked` (lockfile `tool/Cargo.lock`), target `aarch64-unknown-linux-gnu`.
- No shared files were edited. No combo-specific build: `runners/aarch64-linux-rind/` holds only
  `run-bench.sh`.

## Versions

| item | version |
|---|---|
| rustc | 1.98.1 (48a229cea 2026-09-01), image `rust:1.98.1-bookworm` |
| rind | 0.5.0 (crates.io, checksum `dc8cb87a…6c80`), default features `ml-dsa` and `slh-dsa`, native `rind::` API |
| runtime image | `debian:bookworm-slim` (Debian 12.15) |
| container runtime | Docker 29.8.2 on OrbStack (Linux kernel 7.2.12-orbstack, aarch64), `--platform linux/arm64` |
| host | Apple M4 Pro, macOS 26.7.3, 12 vCPUs visible to the container |

## rind backend in use: aarch64 assembly (not portable)

rind's `build.rs` chooses one low-level backend at compile time. Little-endian aarch64 with NEON gets
the **aarch64 assembly backend**, which is derived from s2n-bignum and formally verified. The build sets
no `--cfg rind_portable`, so the portable fallback is not used. According to rind's README, the verified
aarch64 code covers AES-GCM, ChaCha20-Poly1305, SHA-256 and HMAC/HKDF ("some CPUs", meaning those
with the crypto extensions), plus SHA-512, SHA-3, X25519, Ed25519, P-256 and P-384. `cpt info`
reports `AES hardware: true`.

## Target features / CPU

- RUSTFLAGS: none (no `-C target-cpu`; rind detects crypto extensions at runtime).
- `cpt info` CPU features: `neon aes pmull sha2 sha3 dit`.
- `/proc/cpuinfo` in the container also lists `sha512 atomics i8mm bf16 sb ...`.

## DIT (data-independent timing) overhead

On aarch64 CPUs with DIT (present here), each rind call that handles a secret sets PSTATE.DIT on
entry and clears it on return. The `cpt` backend does **not** hold `rind::cpu::Dit::hold()` across
the benchmark loop, so every timed operation pays the toggle. rind's README puts this at about
**45-60 ns per call on Apple M1/M4** (about a fifth of sealing a 1350-byte packet) and about 1.6 ns
on Neoverse N2. This is the overhead the cpt backend's author noted. Small-input operations
(64-byte hashes, small AEAD messages, HKDF) carry a fixed cost that is significant on this
machine. Large inputs and public-key operations are barely affected. AWS-LC, OpenSSL and RustCrypto
do not set DIT, so the comparison is not like-for-like on short inputs. Public-input operations
(for example verify and SHA hashing) may not toggle DIT at all, depending on rind's classification.

## Emulation

None. The arm64 container runs natively on Apple silicon (`"emulated": false`).

## Verify (`cpt verify --backend rind` in the container)

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 53 | 0 | 37 |
| sig | 74 | 0 | 12 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 13 | 0 | 15 |
| **total** | **214** | **0** | **96** |

Of the passes, 15 skipped some sub-checks. These are the vector-import limitations `cpt list`
declares: ML-DSA has no deterministic signing API, and expanded-sk import goes through rind's PKCS#8
parser. All 96 skips are N/A entries declared in `cpt list`.

## N/A (not benchmarked)

| alg / op | reason |
|---|---|
| X448 (kem) | rind has no X448 |
| MLKEM768-X25519, MLKEM768-P256, MLKEM1024-P384 | the hybrids need SHAKE256 (PRG) for the draft's seed expansion, and rind does not expose it. rind's native X-Wing is not used because SPEC.md requires the generic hybrid construction |
| Ed448 (sig) | rind has no Ed448 |
| batch-verify (all sig algs) | rind has no batch verification API |
| AEGIS-128L/256/128X2/128X4/256X2/256X4 | rind has no AEGIS |
| SHAKE128, SHAKE256 (kdf) | rind has no public SHAKE/XOF API |

## Running

`runners/aarch64-linux-rind/run-bench.sh` runs this command through `scripts/bench-lock.sh` on the
host:
`docker run --rm --platform linux/arm64 -v results:/work/out cpt-native:arm64 bench --backend rind
--time-ms 500 --samples 3 --target aarch64-linux --runtime "docker linux/arm64"`. It overwrites
`results/aarch64-linux-rind.jsonl`. Expected: **77 records**: kem 18, sig 21, aead 18 (AES-128-GCM,
AES-256-GCM and ChaCha20-Poly1305 × encrypt/decrypt × 3 sizes), hash 18, kdf 2 (HKDF-SHA256 and
HKDF-SHA384). I confirmed this with a 1 ms pipeline run. The smoke run (hash only, 20 ms, 1 sample)
was accepted by `cpt report`.

## Caveats

- DIT toggling per call, as described above. It inflates small-input timings compared with the
  other libraries.
- rind's AEAD API works in place only. cpt's seal/open copy the input into the output buffer first,
  so the timings include a memcpy.
- ECDSA uses a fresh random nonce and ML-DSA signing is hedged. Both include RNG cost.
- The container runs under OrbStack's Linux VM, not bare-metal Linux, so the hypervisor adds some
  scheduling noise.

## Results summary (phase B)

Sanity check: 77 records, as expected (kem 18, sig 21, aead 18, hash 18, kdf 2). All records have
`emulated: false` and `runtime: "docker linux/arm64"`. Values range from 57 ns (AES-256-GCM decrypt,
64 B) to 140 µs (P-521 encap), with at least 10,635 iterations per measurement. Nothing looks absurd.
`cpt report` accepts the file.

Notable results:

- **AES-GCM**: about 10 GB/s at 16 KiB for AES-128 and about 8.5-8.7 GB/s for AES-256. Encrypting
  64 B takes 57-71 ns, and a measurable part of that is the per-call DIT toggle (see below).
- **ChaCha20-Poly1305**: about 2.9 GB/s at 16 KiB and about 210 ns at 64 B.
- **SHA-256**: about 3.0 GB/s (SHA2 extensions). SHA-384/512 reach about 1.9 GB/s (SHA512
  extensions). SHA3-256 reaches about 0.72 GB/s.
- **HKDF**: HKDF-SHA256 takes 365 ns and HKDF-SHA384 749 ns (32-byte output).
- **ML-KEM**: 768 takes keygen 8.4 / encap 4.8 / decap 5.3 µs. 1024 takes keygen 12.4 / encap 3.3 /
  decap 6.7 µs.
- **ML-DSA**: sign takes 31 / 47 / 54 µs and verify 3.9 / 4.7 / 6.2 µs for 44 / 65 / 87. Signing
  is hedged, so the sign figures are means over the rejection-sampling variance.
- **ECC**: X25519 DH (decap) takes 12.6 µs. Ed25519 takes sign 4.0 / verify 13.9 µs. P-256 takes
  sign 6.8 / verify 21.8 µs. P-384 and P-521 are about 3-5 times slower than P-256.

Anomalies:

- **ML-KEM-1024 encap (3.3 µs) is faster than ML-KEM-768 encap (4.8 µs).** A targeted re-run of
  ML-KEM gave 3.22 and 4.82 µs, so the result is reproducible. The rind 0.5.0 sources
  (`src/mid/mlkem.rs`) explain it. For ML-KEM-768, rind delegates encapsulation, key generation and
  decapsulation to pyca/verified-garbage ("VG") routines. VG encapsulation starts from the encoded
  key and samples the matrix and hashes `H(ek)` on every call. For ML-KEM-1024, rind uses its own
  code. Its `EncapsulationKey` caches `H(ek)` and the decoded form that encryption multiplies by
  (about 10 KiB), so each encap skips matrix sampling. cpt builds the encapsulation key once,
  outside the timed loop, so ML-KEM-1024 encap benefits from the cache and ML-KEM-768 does not. The
  result is a real property of rind's API with reused keys, not a measurement error. It is not a
  like-for-like comparison of the parameter sets.
- **ECDH encap compared with decap**: X25519, P-256, P-384 and P-521 encap equals ephemeral keygen
  plus DH, so encap > decap is expected.
- A smoke run in phase A, made while other agents were compiling, was up to 30 times slower on
  some hashes. The phase B numbers come from a quiet machine.

DIT caveat (repeated from above): rind sets and clears PSTATE.DIT around every secret-handling call
and cpt does not hold `rind::cpu::Dit::hold()`. rind documents a cost of about 45-60 ns per call on
Apple M1/M4. That is comparable to the entire 64 B AES-GCM time here, so rind's small-input AEAD,
HKDF and secret-key operations are penalised compared with libraries that never set DIT. Bulk
(16 KiB) and public-key timings are barely affected. Holding DIT across the loop would probably give
much lower 64 B AEAD numbers. That variant was not measured.

## Follow-up: why ML-DSA verify is so fast (ML-DSA-65 verify takes 4.7 µs here; aws-lc-rs 20.8 µs, OpenSSL 4.1.1 45 µs)

**Cause: rind caches the public-key expansion.** The verify timings are real, but they measure
verification with a cached, already-expanded public key. That is not like-for-like with the other
libraries. Source: rind 0.5.0 `src/mid/mldsa.rs` and `src/low/generic/reuse_cache.rs`.

- **(a) Yes, rind caches the expansion in the `PublicKey`.** `PublicKey::new` hashes the key into
  `tr` once. Each `PublicKey` also holds a `VerifyingKey` with a
  `ReuseCache<Option<Box<[Poly]>>>` "expansion, `A`, then `t1 * 2^d`, in the NTT domain, which its
  second verification keeps for later ones". The first verify expands `A` without keeping it. The
  second verify builds the cache (`expand_public`). Every verify after that skips ExpandA (K·L
  SHAKE128 rejection samplings) and the NTT of t1·2^d. cpt's backend builds the `PublicKey` once in
  setup (`sig.public(...)` in `tool/src/bench.rs`). Setup and warm-up make the first verifies, so
  every timed iteration uses the warm cache, and the `tr` hash is never in the timed loop. This
  matches the ML-KEM-1024 encapsulation-key cache described above.
- **(b) No, cpt is not doing anything wrong.** Each iteration calls the real
  `PublicKey::verify(&[], msg, sig)` on a valid signature. rind does not cache the result: it
  recomputes mu (SHAKE256 over tr‖msg), unpacks z, checks the norm, runs the NTTs, computes A·z −
  c·t1·2^d, applies UseHint and re-hashes for c̃ on every call. The loop discards the boolean, but
  setup checks that the signature verifies, and the probe below counted every timed verify as Ok
  and confirmed that a corrupted signature is rejected. The message and signature are the same on
  every iteration, which is standard practice, and none of rind's caching depends on them.
- **(c) The numbers are real for the "verify many signatures with one key object" pattern.** They
  reflect a design choice in rind, not a measurement error. A fresh key costs about 4 times more
  (see below).

**Quick check** (`/tmp/aarch64-linux-rind/mldsa-probe`): a standalone program against the same
rind 0.5.0, built natively on macOS (aarch64 assembly backend, same M4 Pro, not in the Linux
container). It ran under `scripts/bench-lock.sh` and reports the minimum of 3 × 20,000 iterations.

| | warm verify (cached A, t1) | `PublicKey::new` + verify (cold) | `PublicKey::new` alone (tr hash) | sign (reused `KeyPair`) |
|---|---:|---:|---:|---:|
| ML-DSA-44 | 3.5 µs | 12.2 µs | 1.5 µs | 25.4 µs |
| ML-DSA-65 | 4.2 µs | 19.7 µs | 2.2 µs | 38.8 µs |
| ML-DSA-87 | 5.6 µs | 33.4 µs | 2.9 µs | 42.4 µs |

The warm figures match cpt's container results (3.9 / 4.7 / 6.2 µs; cpt reports means, the probe
reports minimums). A cold ML-DSA-65 verify costs about 17.5 µs plus a 2.2 µs `tr` hash. That is
in line with aws-lc-rs's 20.8 µs, so ExpandA and the t1 NTTs account for about 75-85% of a cold
verify.

**Sign and keygen.** `KeyPair` stores an expansion built at keygen or load: `A`, `s1`, `s2` and
`t0`, all in the NTT domain. So cpt's sign benchmark, which reuses one key pair, never pays for
ExpandA or the secret-vector NTTs per signature, and keygen pays for them once. I have not checked
whether aws-lc-rs and OpenSSL re-expand A on every sign. If they do, rind's sign advantage is
partly the same caching effect, though sign is dominated by the rejection-sampling loop, so the
effect is smaller than for verify. ML-DSA-44 and ML-DSA-87 behave like ML-DSA-65 throughout.

**Reading the numbers.** rind's ML-DSA verify and sign figures (and ML-KEM-1024 encap) are
"amortised key reuse" numbers. Do not compare them directly with libraries that re-expand per
operation. For a like-for-like cold verify, use the probe's `PublicKey::new` + verify column, or
about 17.5 µs if the tr hash is excluded. cpt and the jsonl are unchanged.
