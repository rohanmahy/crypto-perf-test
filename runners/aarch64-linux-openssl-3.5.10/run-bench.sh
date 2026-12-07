#!/bin/bash
# Full benchmark: OpenSSL 3.5.10 on aarch64-linux (native arm64 Docker on Apple silicon, not emulated).
# Uses the prebuilt image cpt-openssl:3.5.10-arm64 (docker/openssl/Dockerfile); builds nothing.
# Writes results/aarch64-linux-openssl-3.5.10.jsonl (overwritten). Holds scripts/bench-lock.sh
# on the host around `docker run`.
#
# Env overrides (for smoke tests): CPT_OUT (path relative to repo root, must be under results/ or an
# absolute host path), CPT_EXTRA_ARGS (extra `cpt bench` args, e.g. "--category hash"),
# CPT_TIME_MS (default 500), CPT_SAMPLES (default 3).
set -euo pipefail

COMBO=aarch64-linux-openssl-3.5.10
IMAGE=cpt-openssl:3.5.10-arm64
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

OUT="${CPT_OUT:-$ROOT/results/$COMBO.jsonl}"
case "$OUT" in /*) ;; *) OUT="$ROOT/$OUT" ;; esac
OUTDIR="$(dirname "$OUT")"
mkdir -p "$OUTDIR"
OUTDIR="$(cd "$OUTDIR" && pwd)"
OUTNAME="$(basename "$OUT")"

docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "missing image $IMAGE (build it first, see docker/README.md)" >&2; exit 1; }

# shellcheck disable=SC2086
scripts/bench-lock.sh docker run --rm --platform linux/arm64 \
    -v "$OUTDIR:/work/out" \
    "$IMAGE" bench --backend openssl \
    --time-ms "${CPT_TIME_MS:-500}" --samples "${CPT_SAMPLES:-3}" \
    --target aarch64-linux --runtime "docker linux/arm64" \
    ${CPT_EXTRA_ARGS:-} \
    --out "/work/out/$OUTNAME"

echo "wrote $OUTDIR/$OUTNAME ($(wc -l < "$OUTDIR/$OUTNAME" | tr -d ' ') records)" >&2
