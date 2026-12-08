# Docker builds

All images use the **repository root** as build context (`/.dockerignore` keeps it to sources
and vectors: no `.git`, no `target/`, no results). Each image's entrypoint is `cpt`; vectors are
baked in at `/work/vectors` (`CPT_VECTORS`), and `scripts/` is copied to `/work/scripts` so
benchmarks can run under `scripts/bench-lock.sh` inside the container.

Benchmark rule (SPEC.md): wrap every `cpt bench` with the lock, on the host:

```sh
scripts/bench-lock.sh docker run --rm --platform linux/arm64 -v "$PWD/results:/work/results" \
    cpt-openssl:3.5.10-arm64 bench --target aarch64-linux --runtime "docker linux/arm64" \
    --out results/aarch64-linux-openssl-3.5.10.jsonl
```

(The lock is a host-side `/tmp` directory, so take it on the host around `docker run`.)

## openssl

`docker/openssl/Dockerfile` builds one OpenSSL version and `cpt --no-default-features --features openssl`
against it.

| build arg | meaning |
|---|---|
| `OPENSSL_VERSION` (required) | e.g. `3.5.10`, `4.1.1` |
| `OPENSSL_SHA256` (optional) | pin; must equal both the published `.sha256` and the tarball's hash |
| `OPENSSL_CONFIG_OPTS` (optional) | extra `./Configure` options (default: upstream defaults, i.e. asm on) |
| `RUSTFLAGS` (optional) | extra rustc flags (an rpath flag is always appended) |
| `RUST_IMAGE` / `RUNTIME_IMAGE` | default `rust:1.98.1-bookworm` (same toolchain as native and the macOS host) / `debian:bookworm-slim` |

What it does:

1. Downloads `openssl-$V.tar.gz` and `openssl-$V.tar.gz.sha256` from the official GitHub release
   (`https://github.com/openssl/openssl/releases/download/openssl-$V/`, the same files
   openssl.org/source serves) and fails unless the tarball's sha256 equals the published one
   (and `OPENSSL_SHA256`, if given).
2. `./Configure --prefix=/opt/openssl --libdir=lib shared no-tests no-docs -Wl,-rpath,/opt/openssl/lib`,
   `make`, `make install_sw`.
3. Builds `cpt` with `OPENSSL_DIR=/opt/openssl` (and an rpath, so no `LD_LIBRARY_PATH` is needed).
   `ldd /usr/local/bin/cpt` shows `/opt/openssl/lib/libcrypto.so.3` (3.x) or `libcrypto.so.4` (4.x).
4. Runtime stage: `debian:bookworm-slim` + `/opt/openssl` + `cpt` + vectors + scripts.
   `/opt/toolchain.txt` records rustc/cargo versions.

```sh
# arm64 (native on Apple silicon)
docker build --platform linux/arm64 --build-arg OPENSSL_VERSION=3.5.10 \
    --build-arg OPENSSL_SHA256=809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03 \
    -f docker/openssl/Dockerfile -t cpt-openssl:3.5.10-arm64 .
docker build --platform linux/arm64 --build-arg OPENSSL_VERSION=4.1.1 \
    --build-arg OPENSSL_SHA256=cb6a1080edd2f71fd0cf785d57df479fe67998aa166151f407cb50e50db8fc62 \
    -f docker/openssl/Dockerfile -t cpt-openssl:4.1.1-arm64 .
# amd64: same with --platform linux/amd64 (emulated on Apple silicon: flag results as emulated)

docker run --rm --platform linux/arm64 cpt-openssl:3.5.10-arm64 verify
docker run --rm --platform linux/arm64 cpt-openssl:3.5.10-arm64 list
docker run --rm --platform linux/arm64 --entrypoint /opt/openssl/bin/openssl cpt-openssl:3.5.10-arm64 version -a
```

Concurrent builds share the cargo registry cache mount with `sharing=locked` (without it,
parallel builds of both versions race while unpacking crates).

### OpenSSL 4.x and openssl-sys

No workaround is needed with the locked versions: `openssl-sys` 0.9.118 already recognises
OpenSSL 4.x (its build script accepts `0x4xxxxxxx` and emits `ossl400` cfgs), and
`openssl` 0.10.82 builds against 4.1.1 unchanged. The backend only uses the crates for linking,
`openssl_sys::init()` and the error queue; every crypto call goes through its own `extern "C"`
declarations of provider-era EVP functions present in both 3.5 and 4.x
(`EVP_PKEY_fromdata`, `EVP_PKEY_{en,de}capsulate`, `EVP_PKEY_{sign,verify}_message_init`,
`EVP_DigestFinalXOF`, `EVP_KDF_*`, `EVP_*_fetch`, non-deprecated `EC_GROUP`/`EC_POINT`), so
nothing depends on APIs removed in 4.0. If a future openssl-sys rejects a newer version, the
fallback is a `[patch.crates-io] openssl-sys = { path = "patches/openssl-sys" }` copy with the
version check in `build/main.rs` relaxed (the FFI surface the backend needs does not change).

## native

`docker/native/Dockerfile` builds `cpt` for Linux with the backends that need no system library:
`rustcrypto`, `aws-lc-rs` and `rind` (one binary, select with `--backend`).

| build arg | meaning |
|---|---|
| `FEATURES` | cargo features, default `rustcrypto,aws-lc-rs,rind` |
| `RUSTFLAGS` | extra rustc flags (e.g. `-C target-cpu=native` — record it in results notes) |
| `RUST_VERSION` / `DEBIAN` | default `1.98.1` / `bookworm` (base image `rust:${RUST_VERSION}-${DEBIAN}`) |

Build deps: `cmake`, `clang`, `libclang-dev`, `pkg-config` (aws-lc-sys compiles AWS-LC with
cc + cmake; Go/perl are only needed for its FIPS build, which is not used; the `aegis` crate
compiles its bundled libaegis C code). rind and the RustCrypto crates are pure Rust.
`cargo build --locked` uses `tool/Cargo.lock`. Runtime stage: `debian:bookworm-slim` with `cpt`,
`/work/vectors` (`CPT_VECTORS`) and `/work/scripts`; working directory `/work`;
`/usr/local/share/cpt-rustc-version` records the compiler.

```sh
docker build --platform linux/arm64 -f docker/native/Dockerfile -t cpt-native:arm64 .
docker build --platform linux/amd64 -f docker/native/Dockerfile -t cpt-native:amd64 .   # emulated on Apple silicon
docker run --rm --platform linux/arm64 cpt-native:arm64 verify
docker run --rm --platform linux/arm64 cpt-native:arm64 info     # target, RUSTFLAGS, CPU features
scripts/bench-lock.sh docker run --rm --platform linux/arm64 -v "$PWD/results:/work/results" \
    cpt-native:arm64 bench --backend rind --target aarch64-linux --runtime "docker linux/arm64" \
    --out results/aarch64-linux-rind.jsonl
```

Per-target agents can extend either Dockerfile (e.g. a different `FEATURES` set, or `RUSTFLAGS`)
without changing the layout: entrypoint `cpt`, vectors in `/work/vectors`, results via a bind
mount on `/work/results`.

## small

`docker/small/Dockerfile` builds `cpt` with the single-purpose curve backends `p384-rs` and
`ed448-rs` (one binary, select with `--backend`; pure Rust + inline asm, no C toolchain needed).
Both are git dependencies pinned in `tool/Cargo.toml` / `tool/Cargo.lock` (`cargo build --locked`
fetches them; the cargo git checkout dir is a shared cache mount). The image also contains
`/usr/local/bin/cpt-oneshot` (the `oneshot` example: one-shot vs cached-key timings for results
notes, not part of `cpt bench`). Same layout as `native`: entrypoint `cpt`, vectors in
`/work/vectors`, scripts in `/work/scripts`. Build args: `FEATURES` (default
`p384-rs,ed448-rs`), `RUSTFLAGS` (default empty), `RUST_VERSION` / `DEBIAN`.

On x86_64, p384-rs selects its BMI2+ADX (MULX) field code by CPUID at run time; Rosetta 2 (the
emulated `linux/amd64` platform on Apple silicon) has no ADX, so the baseline `mul`/`adc` asm is
used there. `cpt info` prints the field backend in use.

```sh
docker build --platform linux/arm64 -f docker/small/Dockerfile -t cpt-small:arm64 .
docker build --platform linux/amd64 -f docker/small/Dockerfile -t cpt-small:amd64 .   # emulated on Apple silicon
docker run --rm --platform linux/arm64 cpt-small:arm64 verify
docker run --rm --platform linux/arm64 --entrypoint cpt-oneshot cpt-small:arm64 --time-ms 300
```
