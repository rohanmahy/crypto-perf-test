# Brief for per-combo benchmark agents

Repo: /Users/rohan/src/ietf/rohanmahy/crypto-perf-test (Apple M4 Pro, macOS, Docker Desktop, Rust 1.98.1,
node/npm, wasmtime 51). Read SPEC.md, tool/README.md, docker/README.md first.
Already done: test vectors (vectors/), the `cpt` CLI (tool/) with backends rustcrypto, aws-lc-rs, openssl,
rind, all passing `cpt verify`. Docker images already built: cpt-native:arm64 (rustcrypto+aws-lc-rs+rind),
cpt-openssl:3.5.10-arm64, cpt-openssl:4.1.1-arm64, cpt-openssl:4.1.1-amd64. `cpt bench` options: see
`cpt` usage (--backend --category --alg --op --time-ms --samples --warmup-ms --target --runtime --emulated
--out --append); `cpt info` prints toolchain/CPU details.

You own exactly ONE combo (target × library). Your private workspace is `runners/<combo>/` (Dockerfiles,
scripts, web harness, emscripten glue, etc.). Use your own CARGO_TARGET_DIR (`tool/target/<combo>`)
and your own scratch dirs under /tmp/<combo>/. ~19 other agents are working in parallel on other combos.

Shared code (tool/src, tool/Cargo.toml, docker/*, scripts/*) is shared with other agents:
- Prefer not to touch it. If your target genuinely needs a change (e.g. a cfg(target_os = "emscripten")
  shim, a feature flag), keep it minimal, additive and cfg-gated so other targets are unaffected; re-read
  the file immediately before editing; afterwards confirm native `cargo test` and native
  `cpt verify --backend <your library>` still pass; list every shared-file edit in your report.
- Never edit vectors/ or SPEC.md. No git commits.

Downloaded third-party sources/toolchains (wasi-sdk, emsdk, etc.) go under /tmp/<combo>/ — not the repo.

## Two phases. You are told which phase you are in.

PHASE A (now): build + verify + prepare. NO real benchmarking (other agents are compiling, numbers would
be garbage).
1. Build `cpt` for your combo.
2. Run `cpt verify` for your library on your target. It must pass (fail = 0) or skip only with reasons
   that `cpt list` already declares; record counts.
3. Write `runners/<combo>/run-bench.sh` that runs the FULL benchmark for your library on your target with
   SPEC defaults (`--time-ms 500 --samples 3`), with correct `--target`, `--runtime`, `--emulated` (if
   applicable) labels, writing `results/<combo>.jsonl` (overwrite). The actual timed command (docker run /
   wasmtime / playwright script) MUST be wrapped in `scripts/bench-lock.sh` on the host. The script must
   not build anything — all images/binaries must already exist.
4. Smoke-test the pipeline with a tiny run (e.g. `--time-ms 20 --samples 1 --category hash`) via the lock,
   output to /tmp/<combo>/smoke.jsonl (not results/), and check `cpt report` accepts it.
5. Start `results/<combo>.md` with: build method, exact versions (toolchain, crates, library, runtime),
   RUSTFLAGS/target features, CPU features detected (`cpt info`), emulation status, verify counts, N/A list
   with reasons, and caveats.
6. Report back concisely: status (ready / not possible), verify counts, how run-bench.sh works, expected
   number of records, shared-file edits, caveats. Then STOP and wait.

PHASE B (later, when I message you): run `runners/<combo>/run-bench.sh` (it will queue on the lock —
that's expected; just wait). Don't build anything in phase B. Then sanity-check results/<combo>.jsonl
(record count, no absurd values), finish results/<combo>.md (add timestamp, a short summary of notable
results and anomalies), and report back briefly.

If your combo is marked STRETCH: it's acceptable to conclude it is not feasible. Timebox the effort
(roughly 90 minutes of serious attempts). If not feasible, write results/<combo>.md explaining what you
tried and why it failed, and report "not possible". Partial support (a subset of algorithms) is fine —
document which.
