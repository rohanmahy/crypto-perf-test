# syntax=docker/dockerfile:1
#
# Linux build of `cpt` with the pure-Rust / bundled-C backends: rustcrypto, aws-lc-rs, rind.
# Build context = repository root (see docker/README.md):
#
#   docker build --platform linux/arm64 -f docker/native/Dockerfile -t cpt-native:arm64 .
#   docker run --rm --platform linux/arm64 cpt-native:arm64 verify
#
# FEATURES selects backends (comma-separated cargo features); RUSTFLAGS is passed through.
ARG RUST_VERSION=1.98.1
ARG DEBIAN=bookworm

FROM rust:${RUST_VERSION}-${DEBIAN} AS build
ARG FEATURES=rustcrypto,aws-lc-rs,rind
ARG RUSTFLAGS=""
ARG TARGETARCH
# aws-lc-sys builds AWS-LC from source with cc + cmake (clang preferred); Go/perl are only
# needed for its FIPS build, which we do not use. libaegis (aegis crate) needs a C compiler.
RUN apt-get update \
 && apt-get install -y --no-install-recommends cmake clang libclang-dev pkg-config \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY tool/ tool/
WORKDIR /src/tool
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=cargo-registry,sharing=locked \
    --mount=type=cache,target=/src/tool/target,id=cpt-native-target-${TARGETARCH} \
    RUSTFLAGS="${RUSTFLAGS}" cargo build --release --locked --no-default-features --features "${FEATURES}" \
 && cp target/release/cpt /usr/local/bin/cpt \
 && rustc --version > /usr/local/share/cpt-rustc-version

FROM debian:${DEBIAN}-slim
COPY --from=build /usr/local/bin/cpt /usr/local/bin/cpt
COPY --from=build /usr/local/share/cpt-rustc-version /usr/local/share/cpt-rustc-version
COPY vectors/ /work/vectors/
COPY scripts/ /work/scripts/
WORKDIR /work
ENV CPT_VECTORS=/work/vectors
ENTRYPOINT ["/usr/local/bin/cpt"]
CMD ["list"]
