#!/bin/bash
# Full benchmark: OpenSSL 4.1.1 on aarch64-linux, native arm64 Docker on Apple silicon (not emulated).
# Builds nothing: requires the existing image cpt-openssl:4.1.1-arm64 (docker/openssl/Dockerfile).
#
#   runners/aarch64-linux-openssl-4.1.1/run-bench.sh [extra cpt bench args...]
#
# Env overrides (for smoke tests): OUT (path relative to repo root or absolute, default
# results/aarch64-linux-openssl-4.1.1.jsonl), TIME_MS (500), SAMPLES (3).
set -euo pipefail

COMBO=aarch64-linux-openssl-4.1.1
IMAGE=cpt-openssl:4.1.1-arm64
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="${OUT:-$ROOT/results/$COMBO.jsonl}"
case "$OUT" in /*) ;; *) OUT="$ROOT/$OUT" ;; esac
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"

docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "missing image $IMAGE" >&2; exit 1; }
OUTDIR="$(dirname "$OUT")"
mkdir -p "$OUTDIR"
rm -f "$OUT"

"$ROOT/scripts/bench-lock.sh" docker run --rm --platform linux/arm64 \
    -v "$OUTDIR:/out" "$IMAGE" bench \
    --backend openssl --target aarch64-linux --runtime "docker linux/arm64" \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --out "/out/$(basename "$OUT")" "$@"

echo "wrote $OUT ($(wc -l < "$OUT" | tr -d ' ') records)" >&2
