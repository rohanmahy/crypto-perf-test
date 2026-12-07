#!/bin/bash
# Full benchmark for combo aarch64-linux-aws-lc-rs: aws-lc-rs backend of the prebuilt
# cpt-native:arm64 image, run natively (not emulated) in Docker linux/arm64 on Apple silicon.
# Builds nothing. The docker run is wrapped in scripts/bench-lock.sh on the host.
#
#   runners/aarch64-linux-aws-lc-rs/run-bench.sh [extra cpt bench args...]
#
# Env overrides (for smoke tests): OUT (default results/aarch64-linux-aws-lc-rs.jsonl, relative to
# the repo root, or an absolute path), TIME_MS (500), SAMPLES (3).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
IMAGE=cpt-native:arm64
OUT="${OUT:-results/aarch64-linux-aws-lc-rs.jsonl}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"

docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "missing image $IMAGE (build it first, see docker/README.md)" >&2; exit 1; }

case "$OUT" in
    /*) OUTDIR="$(dirname "$OUT")"; OUTFILE="$(basename "$OUT")" ;;
    *)  OUTDIR="$ROOT/$(dirname "$OUT")"; OUTFILE="$(basename "$OUT")" ;;
esac
mkdir -p "$OUTDIR"
rm -f "$OUTDIR/$OUTFILE"   # overwrite

cd "$ROOT"
exec scripts/bench-lock.sh docker run --rm --platform linux/arm64 \
    -v "$OUTDIR:/work/out" \
    "$IMAGE" bench --backend aws-lc-rs \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --target aarch64-linux --runtime "docker linux/arm64" \
    --out "/work/out/$OUTFILE" "$@"
