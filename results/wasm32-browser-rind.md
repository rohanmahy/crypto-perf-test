# wasm32-browser × rind

Status: **done**. The full benchmark ran on 2026-12-07 from 18:54:58Z to 18:57:06Z (about 2 min, held
the bench lock). It used `runners/wasm32-browser-rind/run-bench.sh` with SPEC defaults
(`--time-ms 500 --samples 3`, warmup 100 ms) and wrote `results/wasm32-browser-rind.jsonl`:
77 records, exit 0, no ERROR lines.

## Build method

- Wrapper crate `runners/wasm32-browser-rind/` (`cpt-browser-rind`, `cdylib`) with its own empty
  `[workspace]`. It depends on `cpt` by path (`../../tool`, `default-features = false,
  features = ["rind"]`, so the rind backend is the only one compiled in). It exports four wasm-bindgen
  functions: `info()`, `list()`, `verify(json)` (vector file texts are passed in as JSON strings) and
  `bench(opts_json, on_record, on_log)`. `bench` streams JSONL lines produced by `Record::to_line()`.
  All logic is in the `cpt` library: `verify::verify_category` and `bench::run`.
- `runners/wasm32-browser-rind/build.sh` does the following:
  - `RUSTFLAGS="-C target-feature=+simd128" cargo build --release --target wasm32-unknown-unknown`
    with `CARGO_TARGET_DIR=tool/target/wasm32-browser-rind`. The profile is opt-level 3, thin LTO and
    codegen-units 1, the same as `tool/`. `Cargo.lock` started as a copy of `tool/Cargo.lock`, so
    the crate versions match the other combos.
  - `wasm-bindgen --target web` (wasm-bindgen-cli 0.2.130, installed into `/tmp/wasm32-browser-rind/wbg`)
    writes `www/pkg/`. The `.wasm` is 1.33 MB.
  - `npm install` (playwright) and `npx playwright install chromium`.
- `getrandom` 0.4 uses its `wasm_js` backend (`crypto.getRandomValues`). `tool/Cargo.toml` already
  enables it for wasm32-unknown-unknown, and no `--cfg` RUSTFLAG is needed. rind uses the same
  getrandom 0.4.4.
- Clock: `web_time::Instant`, which is `performance.now()` in the worker. The page is served with
  COOP `same-origin` and COEP `require-corp`, so `crossOriginIsolated=true`. That gives Chromium's
  5 µs timer resolution instead of 100 µs, which is negligible for samples of about 500 ms.
- Execution: `driver.mjs` (Node + Playwright) starts a local static server on 127.0.0.1 with a
  random port. It serves `www/` and the repo's `vectors/`, loads the page in headless Chromium and
  runs each command in a **module Web Worker**, not on the main thread. Records come back to Node
  through `postMessage` and `page.exposeFunction`, and Node writes them to the output file. The
  bench is single-threaded, with one worker.

## Versions

| item | version |
|---|---|
| rustc | 1.98.1 (48a229cea 2026-09-01), target `wasm32-unknown-unknown` |
| rind | 0.5.0 (crates.io), default features (`ml-dsa`, `slh-dsa`), native `rind::` API |
| rind deps | curve25519-dalek 5.1.0, fiat-crypto 0.3.0, libcrux-poly1305 0.0.8, libcrux-hacl-rs 0.0.7, getrandom 0.4.4 |
| wasm-bindgen / wasm-bindgen-cli | 0.2.130 / 0.2.130 |
| js-sys / web-time | 0.3.107 / 1.1.0 |
| browser | Chromium 159.0.8154.6, Playwright's `chromium-headless-shell` (Playwright rev 1255), headless |
| Playwright | 1.65.2 (npm, local to `runners/wasm32-browser-rind/node_modules`) |
| Node | v26.12.0 |
| host | Apple M4 Pro, macOS 26.7.3 (native, not emulated) |

Record labels: `target` = `wasm32-browser`, `runtime` = `chromium 159.0.8154.6 headless`. The
driver detects the version from the launched browser. `emulated` = false.

## RUSTFLAGS / target features / rind backend

- RUSTFLAGS: `-C target-feature=+simd128`, so **simd128 is ON**. This follows the lead's
  decision that every wasm combo, including the WASI builds, uses simd128. wide-arithmetic is not
  enabled. The other wasm features are the target defaults: bulk-memory, multivalue,
  mutable-globals, nontrapping-fptoint, reference-types and sign-ext. `SIMD128=0 build.sh`
  builds without simd128; that variant was not used.
- rind's `build.rs` picks the **portable** backend on wasm32, so none of its aarch64/x86_64
  assembly is used. It also uses **32-bit limbs** (`rind_limb="32"`), because the
  `wide-arithmetic` wasm feature is not enabled. rind reports `AES hardware: false`, so AES-GCM
  runs on its portable constant-time software AES. The aarch64 DIT toggling that rind does natively
  does not apply here.
- `cpt info` (through `node driver.mjs info`):
  ```
  target: wasm32-unknown-unknown
  profile: release
  rustflags: -C target-feature=+simd128
  default record target/runtime: wasm32-browser / browser
  cpu features: simd128
  backend rind: crate: rind 0.5.0 (...); AES hardware: false; ...
  browser: crossOriginIsolated=true context=WebWorker(module) userAgent=... HeadlessChrome/159.0.8154.6 ... hardwareConcurrency=12
  ```

## Verify (`node driver.mjs verify`, in the browser worker, simd128 build)

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 53 | 0 | 37 |
| sig | 74 | 0 | 12 |
| aead | 31 | 0 | 32 |
| hash | 43 | 0 | 0 |
| kdf | 13 | 0 | 15 |
| **total** | **214** | **0** | **96** |

These counts match native `aarch64-linux-rind`. Every skip is an N/A that `cpt list` declares:
X448 (7), the hybrids (30, which need SHAKE256), Ed448 (12), AEGIS (32) and SHAKE128/256 (15).
Of the passes, 15 ML-DSA vectors skipped only the deterministic-sign sub-check, because rind has no
deterministic ML-DSA signing API.

## N/A (not emitted)

- kem X448: rind has no X448.
- kem MLKEM768-P256, MLKEM768-X25519, MLKEM1024-P384: these need SHAKE256 for the PRG, which rind
  does not expose. rind's native X-Wing is not used, because SPEC.md requires the generic hybrid.
- sig Ed448: rind has no Ed448. batch-verify (all algorithms): rind has no batch API.
- aead AEGIS-* (all 6): rind has no AEGIS.
- kdf SHAKE128, SHAKE256: rind has no public SHAKE/XOF API.

Expected records for a full run: **77** (kem 18, sig 21, aead 18, hash 18, kdf 2).

## Runner

`runners/wasm32-browser-rind/run-bench.sh` runs `scripts/bench-lock.sh node driver.mjs bench --backend rind
--time-ms 500 --samples 3 --target wasm32-browser --out results/wasm32-browser-rind.jsonl`. Env
`OUT`, `TIME_MS` and `SAMPLES` override those values, and extra args are passed through. The
script does not build anything. Smoke tests on the simd128 build ran through the lock and were accepted by `cpt report`:

- `--category hash --time-ms 20 --samples 1` wrote 18 records to `/tmp/wasm32-browser-rind/smoke.jsonl`.
- All categories with `--time-ms 10 --samples 1 --warmup-ms 10` wrote 77 records and no ERROR lines.

## Caveats

- This is a browser JIT/wasm tier (V8 Liftoff, then TurboFan). The ~100 ms warmup per case
  should reach the optimized tier for the hot loops.
- The run uses headless-shell Chromium, not branded Chrome. Performance should be the same V8.
- Results depend on rind's portable 32-bit-limb code. They say nothing about rind's native assembly.
- simd128 only lets the compiler auto-vectorize. rind 0.5's portable backend has no explicit
  wasm SIMD code paths.

## Results summary (phase B)

Sanity check: there are 77 records (kem 18, sig 21, aead 18, hash 18, kdf 2), as expected. All
have target `wasm32-browser` and runtime `chromium 159.0.8154.6 headless`. Iteration counts range
from 2.7k (P-521 encap) to 8.6M (SHA-384 at 64 B), and there are no zero or absurd values.
ECDH encap is about keygen + decap, as it should be (X25519: 15.0 + 42.3 ≈ 57.5 µs; P-256:
23.5 + 126 ≈ 150 µs).

Notable results (median ns/op):
- **KEM:** ML-KEM-768 keygen/encap/decap take 17.2/5.4/8.5 µs. ML-KEM-1024 takes 27.5/6.9/11.1 µs.
  X25519 decap is 42 µs. P-256, P-384 and P-521 decap take 126, 376 and 371 µs.
- **Sig:** Ed25519 sign/verify takes 15.3/37.7 µs. ML-DSA-44/65/87 sign takes 112/172/185 µs and
  verify takes 13.8/18.0/24.1 µs. ECDSA P-256 sign/verify takes 45/131 µs, and P-521 takes 296/479 µs.
- **AEAD at 16 KiB:** ChaCha20-Poly1305 runs at about 705 MB/s. AES-128-GCM manages only 146 MB/s
  and AES-256-GCM 111 MB/s, because rind's portable constant-time software AES and GHASH have no
  AES or PMULL hardware in wasm.
- **Hash at 16 KiB:** SHA-256 runs at 502 MB/s, SHA-384/512 at 838 MB/s (64-bit words are native
  i64 in wasm) and SHA3-256 at 813 MB/s.
- **HKDF:** HKDF-SHA256 takes 1.15 µs and HKDF-SHA384 takes 1.41 µs.

Compared with other rind combos (ratio of ns/op):
- **vs wasm32-wasi-rind (wasmtime 51):** the browser is mostly 0.85–1.0×, i.e. equal to or
  slightly faster than wasmtime. SHA-2 is about 1.03× (slightly slower). SHA3 is about 0.8×,
  i.e. Chromium is about 20% faster.
- **vs aarch64-linux-rind (native, assembly backend):**
  - public-key ops are 2–8× slower (ML-KEM about 2×, ML-DSA 2.3–3.9×, P-curves 4–8×, X25519/Ed25519
    about 3–4×);
  - AES-GCM is 12–78× slower, because there is no hardware AES in wasm;
  - ChaCha20-Poly1305 is 1.2–4× slower and SHA-2 is 1.6–5.4× slower.

Anomalies:
- **SHA3 is faster in the browser than natively** (about 0.8–0.9× of native aarch64-linux-rind's ns/op).
  This is plausible. Presumably rind's Keccak is portable Rust on aarch64 too and does not use the
  SHA3 instructions, so native has no hardware advantage. I have not checked this. The Chromium JIT with simd128
  apparently compiles it slightly better than LLVM's native build does. It was reproducible
  across all 9 SHA3 records. I did not investigate further.
- **P-521 is barely slower than P-384** (decap 371 vs 376 µs; keygen 166 vs 84 µs). A plausible
  cause, which I have not verified, is that rind's portable P-521 uses a cheap Mersenne-prime
  reduction while P-384 uses a generic path with 32-bit limbs. The wasi-rind numbers show the same pattern.
- **ML-KEM encap is faster than keygen and decap.** This is expected, because keygen expands the
  matrix and decap re-encrypts.
