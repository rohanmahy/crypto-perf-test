# syntax=docker/dockerfile:1
# Builds OpenSSL $OPENSSL_VERSION from the official release tarball (sha256-verified) into
# /opt/openssl, then builds `cpt --features openssl` against it.
#
#   docker build --platform linux/arm64 --build-arg OPENSSL_VERSION=3.5.10 \
#       -f docker/openssl/Dockerfile -t cpt-openssl:3.5.10-arm64 .
#   docker run --rm --platform linux/arm64 cpt-openssl:3.5.10-arm64 verify
#
# Build context: the repository root (see /.dockerignore).

ARG RUST_IMAGE=rust:1.98.1-bookworm
ARG RUNTIME_IMAGE=debian:bookworm-slim

FROM ${RUST_IMAGE} AS build
ARG OPENSSL_VERSION
ARG OPENSSL_SHA256=""
# Extra OpenSSL Configure options (e.g. "no-asm" to compare); default = upstream defaults.
ARG OPENSSL_CONFIG_OPTS=""
RUN test -n "$OPENSSL_VERSION" || (echo "--build-arg OPENSSL_VERSION=x.y.z is required" >&2; exit 1)
RUN apt-get update && apt-get install -y --no-install-recommends perl make gcc curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /src/openssl
# Official tarball and its published .sha256 (GitHub release assets; openssl.org/source mirrors
# the same files). If OPENSSL_SHA256 is given it must also match (pins against a changed .sha256).
RUN set -eux; \
    base="https://github.com/openssl/openssl/releases/download/openssl-${OPENSSL_VERSION}"; \
    curl -fsSLO "$base/openssl-${OPENSSL_VERSION}.tar.gz"; \
    curl -fsSLO "$base/openssl-${OPENSSL_VERSION}.tar.gz.sha256"; \
    published="$(cut -d' ' -f1 openssl-${OPENSSL_VERSION}.tar.gz.sha256)"; \
    actual="$(sha256sum openssl-${OPENSSL_VERSION}.tar.gz | cut -d' ' -f1)"; \
    echo "published=$published actual=$actual pinned=${OPENSSL_SHA256}"; \
    test "$published" = "$actual"; \
    if [ -n "$OPENSSL_SHA256" ]; then test "$OPENSSL_SHA256" = "$actual"; fi; \
    tar xzf "openssl-${OPENSSL_VERSION}.tar.gz" --strip-components=1

# Shared libcrypto in /opt/openssl/lib with an rpath so cpt finds it without LD_LIBRARY_PATH.
RUN set -eux; \
    ./Configure --prefix=/opt/openssl --libdir=lib --openssldir=/opt/openssl/ssl \
        shared no-tests no-docs "-Wl,-rpath,/opt/openssl/lib" ${OPENSSL_CONFIG_OPTS}; \
    make -j"$(nproc)" >/dev/null; \
    make install_sw >/dev/null; \
    /opt/openssl/bin/openssl version -a

WORKDIR /src
COPY tool/ tool/
COPY vectors/ vectors/
ENV OPENSSL_DIR=/opt/openssl \
    OPENSSL_NO_VENDOR=1 \
    CARGO_TARGET_DIR=/src/target
ARG RUSTFLAGS=""
ENV RUSTFLAGS="${RUSTFLAGS} -C link-arg=-Wl,-rpath,/opt/openssl/lib"
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    cd tool && cargo build --release --locked --no-default-features --features openssl \
    && cp /src/target/release/cpt /usr/local/bin/cpt \
    && rustc --version > /opt/toolchain.txt && cargo --version >> /opt/toolchain.txt

FROM ${RUNTIME_IMAGE}
COPY --from=build /opt/openssl /opt/openssl
COPY --from=build /usr/local/bin/cpt /usr/local/bin/cpt
COPY --from=build /opt/toolchain.txt /opt/toolchain.txt
COPY vectors/ /work/vectors/
COPY scripts/ /work/scripts/
WORKDIR /work
ENV CPT_VECTORS=/work/vectors
ENTRYPOINT ["/usr/local/bin/cpt"]
CMD ["list"]
