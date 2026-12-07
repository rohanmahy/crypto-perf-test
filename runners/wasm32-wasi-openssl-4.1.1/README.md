# wasm32-wasi-openssl-4.1.1

OpenSSL 4.1.1 libcrypto/libssl cross-compiled to `wasm32-wasip1` with wasi-sdk, statically linked
into `cpt --no-default-features --features openssl`, run under wasmtime.

## Recipe

```sh
runners/wasm32-wasi-openssl-4.1.1/build-openssl.sh   # ~3 min; -> /tmp/wasm32-wasi-openssl-4.1.1/prefix
runners/wasm32-wasi-openssl-4.1.1/build-cpt.sh       # -> tool/target/wasm32-wasi-openssl-4.1.1/wasm32-wasip1/release/cpt.wasm
wasmtime run --dir vectors::/vectors tool/target/wasm32-wasi-openssl-4.1.1/wasm32-wasip1/release/cpt.wasm \
    verify --vectors /vectors --backend openssl
runners/wasm32-wasi-openssl-4.1.1/run-bench.sh       # full benchmark (takes the bench lock)
```

### build-openssl.sh
- Downloads (into `/tmp/wasm32-wasi-openssl-4.1.1/`) wasi-sdk 34 (arm64-macos, clang 23.1.0, sha256
  `9c5939…49e9`) and `openssl-4.1.1.tar.gz` (sha256 `cb6a1080…8fc62`, checked).
- `CC="<wasi-sdk>/bin/clang --target=wasm32-wasip1 --sysroot=<wasi-sysroot>"`, llvm-ar/ranlib.
- `./Configure linux-generic32 no-asm no-threads no-shared no-dso no-tests no-apps no-docs no-sock
  no-dgram no-http no-afalgeng no-ui-console no-secure-memory no-async no-engine no-quic
  -DOPENSSL_NO_SECURE_MEMORY -D_WASI_EMULATED_SIGNAL -D_WASI_EMULATED_MMAN -D_WASI_EMULATED_GETPID
  -D_WASI_EMULATED_PROCESS_CLOCKS -O3 -msimd128`, then `make build_libs install_dev`.
- **No source patches needed.** OpenSSL 4.1.1's `rand_unix.c` already has a `__wasi__` branch that
  seeds from `getentropy()` (wasi-libc -> WASI `random_get`). (`no-engine`/`no-afalgeng` are reported
  as deprecated no-ops in 4.x; harmless.) The one compiler warning is `NO_SYSLOG` redefinition in
  `bss_log.c` (WASI already defines it).

### build-cpt.sh
- `CARGO_TARGET_DIR=tool/target/wasm32-wasi-openssl-4.1.1`, target-specific env only:
  `WASM32_WASIP1_OPENSSL_DIR=<prefix>`, `WASM32_WASIP1_OPENSSL_STATIC=1`,
  `CC_wasm32_wasip1`/`AR_wasm32_wasip1` = wasi-sdk (openssl-sys' version probe), and
  `CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="-C target-feature=+simd128 -L native=<emu-libs>
  -l static=wasi-emulated-{signal,mman,getpid,process-clocks}"`.
- Gotcha: only the four `libwasi-emulated-*.a` archives are copied into a private dir
  (`/tmp/wasm32-wasi-openssl-4.1.1/emu-libs`). Putting the whole wasi-sdk `lib/wasm32-wasip1` dir on
  `-L` makes `-lc` resolve to wasi-sdk's libc instead of Rust's self-contained one, and linking fails
  with `crt1-command.o: undefined symbol: __wasi_init_tp`.
- openssl-sys 0.9.118 / openssl 0.10.82 build unchanged for wasm32-wasip1 (no shared-file edits).
