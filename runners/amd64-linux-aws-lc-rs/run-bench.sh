#!/bin/bash
# Full benchmark: library aws-lc-rs, target amd64-linux, EMULATED (linux/amd64 container on
# Apple silicon; OrbStack runs x86_64 Linux binaries through Rosetta).
# Builds nothing: requires the image cpt-native:amd64 (docker/native/Dockerfile, --platform linux/amd64).
#
#   runners/amd64-linux-aws-lc-rs/run-bench.sh [extra cpt bench args...]
#
# Env: OUT (default results/amd64-linux-aws-lc-rs.jsonl, relative to repo root; must be under
# results/ or an absolute path), TIME_MS (500), SAMPLES (3).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

IMAGE=cpt-native:amd64
OUT="${OUT:-results/amd64-linux-aws-lc-rs.jsonl}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"

docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "missing image $IMAGE (build it first)" >&2; exit 1; }

# Mount the output file's directory at /out so OUT can be anywhere (e.g. /tmp for smoke runs).
case "$OUT" in /*) ;; *) OUT="$ROOT/$OUT" ;; esac
OUTDIR="$(dirname "$OUT")"
mkdir -p "$OUTDIR"
rm -f "$OUT"

exec "$ROOT/scripts/bench-lock.sh" docker run --rm --platform linux/amd64 \
    -v "$OUTDIR:/out" "$IMAGE" bench \
    --backend aws-lc-rs \
    --target amd64-linux \
    --runtime "docker linux/amd64 (emulated)" \
    --emulated \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --out "/out/$(basename "$OUT")" \
    "$@"
