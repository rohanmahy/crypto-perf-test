# wasm32-wasi-openssl-3.5.10

OpenSSL 3.5.10 libcrypto cross-compiled to `wasm32-wasip1` with wasi-sdk 34, statically linked into
`cpt --no-default-features --features openssl` (wasm32-wasip1), run under wasmtime.

Files:
- `build.sh` — full recipe (download + sha256-check wasi-sdk and OpenSSL into `/tmp/wasm32-wasi-openssl-3.5.10/`,
  patch, Configure, build libcrypto, build `cpt.wasm`). Idempotent; ~2 min.
- `wasi-getentropy.patch` — the only source change (RNG seeding, see below).
- `run-bench.sh` — full benchmark under `scripts/bench-lock.sh`; builds nothing.

## Recipe

1. **Toolchain**: wasi-sdk 34.0 (clang 23.1.0-wasi-sdk), `wasi-sdk-34.0-arm64-macos.tar.gz`
   sha256 `9c59398106b417f8f14913380fdf0097a8cc0ff4af9eb3ce0065a859e88d49e9`.
2. **Source**: `openssl-3.5.10.tar.gz` from the GitHub release (same as openssl.org/source), sha256
   `809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03`, checked against both the pin and
   the published `.sha256`.
3. **Patch** `wasi-getentropy.patch` (`providers/implementations/rands/seeding/rand_unix.c`,
   `syscall_random()`): on `__wasi__`, seed from `getentropy()` (wasi-libc -> WASI `random_get`) in
   256-byte chunks (wasi-libc's limit). Unpatched 3.5.10 has no working entropy source on WASI: the
   weak-`getentropy` path requires `__ELF__` (wasm objects are not ELF), the `DSO_global_lookup`
   fallback is gone with `no-dso`, there is no `getrandom` syscall, and `/dev/urandom` is not
   available under wasmtime without a preopen, so (by code inspection; not tested unpatched) seeding
   would fail. (OpenSSL 4.x has its own `__wasi__` path.)
4. **Configure**:
   ```
   CC=<sdk>/bin/clang AR=<sdk>/bin/llvm-ar RANLIB=<sdk>/bin/llvm-ranlib \
   CFLAGS="--target=wasm32-wasip1 --sysroot=<sdk>/share/wasi-sysroot -O3 -msimd128 \
           -D_WASI_EMULATED_GETPID -DOPENSSL_NO_SECURE_MEMORY" \
   ./Configure linux-generic32 --prefix=/tmp/wasm32-wasi-openssl-3.5.10/prefix --libdir=lib \
     no-asm no-pic no-threads no-sock no-afalgeng no-ui-console no-shared no-dso no-module \
     no-tests no-docs no-apps
   make build_libs && make install_dev
   ```
   - `linux-generic32`: plain-C ILP32 Unix config (wasm32 is ILP32) -> 32-bit `BN_ULONG` limbs.
   - `no-pic`: otherwise OpenSSL adds `-fPIC`, which on wasm means GOT indirection for globals.
   - Only `getpid()` needs WASI emulation (checked with `llvm-nm -u`); `NO_SYSLOG` is already set for
     `__wasi__` by `crypto/bio/bss_log.c`. Builds with zero warnings.
5. **cpt**:
   ```
   CARGO_TARGET_DIR=tool/target/wasm32-wasi-openssl-3.5.10
   OPENSSL_DIR=/tmp/wasm32-wasi-openssl-3.5.10/prefix OPENSSL_STATIC=1 OPENSSL_NO_VENDOR=1
   CC_wasm32_wasip1=<sdk>/bin/clang AR_wasm32_wasip1=<sdk>/bin/llvm-ar
   CFLAGS_wasm32_wasip1="--target=wasm32-wasip1 --sysroot=<sdk>/share/wasi-sysroot -msimd128"
   CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="-C target-feature=+simd128 -L /tmp/wasm32-wasi-openssl-3.5.10/extralib -l static=wasi-emulated-getpid"
   cargo build --release --target wasm32-wasip1 --no-default-features --features openssl
   ```
   `extralib/` holds only a copy of the sysroot's `libwasi-emulated-getpid.a`. Do **not** put the whole
   wasi-sdk sysroot lib dir on `-L`: rust-lld then picks wasi-sdk's `libc.a` instead of Rust's
   self-contained one and fails with `undefined symbol: __wasi_init_tp` (crt1 mismatch).
   openssl-sys uses `CC_wasm32_wasip1`/`CFLAGS_wasm32_wasip1` for its version-detection compile.
6. **Run**: `wasmtime run --dir vectors::/vectors <cpt.wasm> verify --vectors /vectors`; benchmarks via
   `run-bench.sh` (`--target wasm32-wasi --runtime "wasmtime <ver> (wasm32-wasip1)"`, not emulated).

No shared files (tool/, docker/, scripts/) were changed for this combo.
