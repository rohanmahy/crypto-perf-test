# wasm32-browser-rustcrypto

Status: done. The full benchmark ran 2026-12-07 18:51:10 to 18:54:50 UTC (about 3.7 min, under the bench lock), with
`--time-ms 500 --samples 3 --warmup-ms 100`. 133 records, as expected. No ERROR lines, no page errors, exit 0.

## Build method

- Wrapper crate `runners/wasm32-browser-rustcrypto/wasm/` (`cpt-browser-rustcrypto`, cdylib), with a
  path dependency on `tool/` (`cpt`, `default-features = false, features = ["rustcrypto"]`). It
  exports `list`, `info`, `verify(backend, vectors_json_map, verbose)` and
  `bench(backend, cat, alg, op, time_ms, samples, warmup_ms, target, runtime, emulated, on_record, on_log)`.
  All logic is in `cpt` (`verify::verify_category`, `bench::run`). The wrapper does no timing itself.
- `runners/wasm32-browser-rustcrypto/build.sh`: `cargo build --release --locked --target wasm32-unknown-unknown`
  (CARGO_TARGET_DIR `tool/target/wasm32-browser-rustcrypto`), then `wasm-bindgen --target web` into `web/pkg/`.
  The release profile is the same as `tool/Cargo.toml`: opt-level 3, lto "thin", codegen-units 1.
  `wasm-opt` is not run.
- The wrapper's Cargo.lock is a copy of `tool/Cargo.lock`, so all crate versions match the
  native/WASI builds. Cargo only pruned the non-rustcrypto packages.
- RUSTFLAGS: `-C target-feature=+simd128` (SIMD128 **on**). This matches wasm32-wasi-rustcrypto, which
  also builds with +simd128. `cpt` cpu features report: `simd128`.
- Harness: `run.mjs` (Node + Playwright) starts a local static server on 127.0.0.1. It serves `web/` and
  the repo's `vectors/`, and sends `COOP: same-origin` / `COEP: require-corp` headers, so
  `crossOriginIsolated = true`. It then launches headless Chromium. `web/index.html` starts a
  **dedicated module Web Worker** (`web/worker.js`), which loads the wasm and runs the command. The
  main thread stays idle. Records stream back to Node through `postMessage` → `page.exposeFunction`.
- Clock: `web_time::Instant` → `performance.now()` inside the worker. Chromium's resolution is ~5 µs
  when cross-origin isolated (100 µs otherwise). This is negligible for ~500 ms samples.
- RNG: getrandom `wasm_js` backend (`crypto.getRandomValues`).

## Versions

- rustc 1.98.1 (48a229cea 2026-09-01), target wasm32-unknown-unknown
- wasm-bindgen 0.2.130 (crate and CLI; CLI installed under /tmp/wasm32-browser-rustcrypto/wbg), js-sys 0.3.107, web-time 1.1.0
- Crates: aes-gcm 0.11.1, chacha20poly1305 0.11.0, sha2 0.11.3, sha3 0.12.0, shake 0.1.0, hkdf 0.13.0,
  p256/p384/p521 0.14.0, ml-kem 0.3.4, ml-dsa 0.1.2, ed448-goldilocks 0.14.0-pre.15, x448 0.14.0-pre.12,
  x25519-dalek 3.0.0, ed25519-dalek 3.0.0, aegis 0.9.22 (`pure-rust` feature on wasm32)
- Runtime: Chrome Headless Shell 159.0.8154.6 (Playwright 1.65.2 `chromium-headless-shell` v1255),
  Node v26.12.0. Record runtime label: `chromium 159.0.8154.6 headless`.
- Host: Apple M4 Pro, macOS. `navigator.hardwareConcurrency` = 12. Not emulated.

## Verify (`node runners/wasm32-browser-rustcrypto/run.mjs verify`)

| category | pass | fail | skip |
|---|---:|---:|---:|
| kem | 94 | 0 | 0 |
| sig | 88 | 0 | 0 |
| aead | 63 | 0 | 0 |
| hash | 43 | 0 | 0 |
| kdf | 28 | 0 | 0 |
| **total** | **316** | **0** | **0** |

These results are the same with and without simd128.

## N/A (from `cpt list`)

- Ed448 batch-verify: ed448-goldilocks has no batch verification API
- P-256/P-384/P-521 batch-verify: p256/p384/p521 ecdsa crates have no batch verification API
- ML-DSA-44/65/87 batch-verify: ml-dsa crate has no batch verification API

Expected records: 133 (kem 30, sig 25, aead 54, hash 18, kdf 6).

## Running

`runners/wasm32-browser-rustcrypto/run-bench.sh` takes the lock with `scripts/bench-lock.sh` and runs
`node run.mjs bench --backend rustcrypto --time-ms 500 --samples 3 --target wasm32-browser --out results/wasm32-browser-rustcrypto.jsonl`.
It builds nothing. It needs `web/pkg/` (build.sh), `node_modules/` (`npm ci`), and Chromium in
`$PLAYWRIGHT_BROWSERS_PATH` (default /tmp/wasm32-browser-rustcrypto/ms-playwright). Smoke test
(`--time-ms 20 --samples 1 --category hash`): 18 records, and `cpt report` accepts them.

## Caveats

- The browsers live in /tmp. A reboot or a /tmp cleanup removes them; reinstall with
  `PLAYWRIGHT_BROWSERS_PATH=/tmp/wasm32-browser-rustcrypto/ms-playwright npx playwright install chromium`.
- The benchmark runs in a Web Worker, not on the main thread. Headless Chromium may throttle
  background pages, but a dedicated worker in a foreground headless page was not throttled in smoke runs.
- AEGIS uses the `aegis` crate's pure-Rust implementation. The native builds use its C (libaegis) code,
  so the two are not like-for-like.
- V8 tiers wasm (Liftoff baseline, then TurboFan). The ~100 ms warmup per case should reach TurboFan
  code. The first case or two may still be affected.

## Results summary (phase B)

Sanity check: 133 records (kem 30, sig 25, aead 54, hash 18, kdf 6). All have ns_per_op > 0 and the same
runtime label (`chromium 159.0.8154.6 headless`), and none are flagged emulated. Every record has a matching record in
`wasm32-wasi-rustcrypto.jsonl` (same crates, same simd128 setting).

**Browser vs wasm32-wasi (wasmtime 51) for the same code:** the median browser/WASI ns ratio is **0.89**,
so V8 (TurboFan) is slightly faster overall. The ratio runs from 0.71 to 1.20 with this pattern:
- Keccak-heavy code (SHA3-*, SHAKE*, ML-KEM, MLKEM768-X25519) is about 0.71-0.78 of the WASI time,
  i.e. about 25% faster in Chromium.
- Prime-field EC code (P-256 ECDH/ECDSA, X448/Ed448, and the MLKEM768-P256 hybrid) is about 1.11-1.20 of the
  WASI time, i.e. 10-20% slower in Chromium. This is plausibly V8's lowering of 64-bit multiplies
  (i64 mul / 128-bit emulation) against Cranelift's.

Headline numbers (16 KiB messages; kem/sig per op):
- AEAD: ChaCha20-Poly1305 697 MB/s; AEGIS-128L 380 MB/s (the X2/X4 variants are no faster: pure Rust,
  no wide SIMD); AES-128-GCM 225 MB/s, AES-256-GCM 191 MB/s (software AES, there is no AES-NI in wasm).
- Hash: SHA-512/384 825 MB/s, SHA-256 546 MB/s, SHA3-256 310 MB/s, SHA3-512 166 MB/s.
- KEM: X25519 keygen/encap/decap 15/57/42 µs; ML-KEM-768 48/47/63 µs; ML-KEM-1024 73/70/89 µs;
  MLKEM768-X25519 64/106/105 µs; P-256 77/389/314 µs; X448 0.89/1.77/0.88 ms.
- Sig: Ed25519 keygen/sign/verify 15/16/37 µs (batch-verify 17 µs per signature); ML-DSA-44 270/951/120 µs,
  ML-DSA-65 428/1602/176 µs, ML-DSA-87 625/1737/257 µs; P-256 77/87/345 µs; Ed448 0.83/0.83/1.91 ms.

Anomalies / notes:
- P-384 and P-521 ECDH decap are almost the same (1.30 vs 1.32 ms), and P-384 ECDSA verify ≈ P-521 verify
  (1.42 vs 1.43 ms). The WASI run shows the same pattern, so it comes from the crates (p384 vs p521
  arithmetic backends) and not from the browser.
- ML-DSA-87 sign is only ~8% slower than ML-DSA-65 sign. Hedged signing has rejection-sampling variance
  (median of 3 samples), so treat ML-DSA sign differences under ~15% as noise.
- Nothing looked absurd. Throttling was not checked directly, but the timings are consistent with the WASI run (ratios 0.71-1.20, none extreme).
