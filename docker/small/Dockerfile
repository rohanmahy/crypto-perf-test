# syntax=docker/dockerfile:1
#
# Linux build of `cpt` with the single-purpose curve backends p384-rs and ed448-rs (pure Rust +
# inline asm; git dependencies pinned in tool/Cargo.toml / tool/Cargo.lock). One binary, select
# with --backend. Also installs the `oneshot` example (one-shot vs cached-key timings for
# results notes) as /usr/local/bin/cpt-oneshot.
# Build context = repository root (see docker/README.md):
#
#   docker build --platform linux/arm64 -f docker/small/Dockerfile -t cpt-small:arm64 .
#   docker build --platform linux/amd64 -f docker/small/Dockerfile -t cpt-small:amd64 .
#   docker run --rm --platform linux/arm64 cpt-small:arm64 verify
#
# FEATURES selects backends (comma-separated cargo features); RUSTFLAGS is passed through
# (default empty: on x86_64 p384-rs then picks its BMI2+ADX path at run time via CPUID).
ARG RUST_VERSION=1.98.1
ARG DEBIAN=bookworm

FROM rust:${RUST_VERSION}-${DEBIAN} AS build
ARG FEATURES=p384-rs,ed448-rs
ARG RUSTFLAGS=""
ARG TARGETARCH
WORKDIR /src
COPY tool/ tool/
WORKDIR /src/tool
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=cargo-registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,id=cargo-git,sharing=locked \
    --mount=type=cache,target=/src/tool/target,id=cpt-small-target-${TARGETARCH} \
    RUSTFLAGS="${RUSTFLAGS}" cargo build --release --locked --no-default-features --features "${FEATURES}" \
 && RUSTFLAGS="${RUSTFLAGS}" cargo build --release --locked --no-default-features --features p384-rs,ed448-rs --example oneshot \
 && cp target/release/cpt /usr/local/bin/cpt \
 && cp target/release/examples/oneshot /usr/local/bin/cpt-oneshot \
 && rustc --version > /usr/local/share/cpt-rustc-version

FROM debian:${DEBIAN}-slim
COPY --from=build /usr/local/bin/cpt /usr/local/bin/cpt
COPY --from=build /usr/local/bin/cpt-oneshot /usr/local/bin/cpt-oneshot
COPY --from=build /usr/local/share/cpt-rustc-version /usr/local/share/cpt-rustc-version
COPY vectors/ /work/vectors/
COPY scripts/ /work/scripts/
WORKDIR /work
ENV CPT_VECTORS=/work/vectors
ENTRYPOINT ["/usr/local/bin/cpt"]
CMD ["list"]
