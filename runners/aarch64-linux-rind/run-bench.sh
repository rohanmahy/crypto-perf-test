#!/bin/bash
# Full benchmark for combo aarch64-linux-rind (SPEC defaults: --time-ms 500 --samples 3).
# Runs natively (Apple silicon host, Docker --platform linux/arm64, not emulated) using the
# prebuilt image cpt-native:arm64 (docker/native/Dockerfile) with --backend rind.
# rind's aarch64 assembly backend is used (build.rs default on little-endian aarch64; no
# --cfg rind_portable). Builds nothing. The docker run is wrapped in scripts/bench-lock.sh
# on the host.
#
#   runners/aarch64-linux-rind/run-bench.sh [extra cpt bench args...]
#
# Env overrides (for smoke tests): OUT (path relative to repo root or absolute, default
# results/aarch64-linux-rind.jsonl), TIME_MS (500), SAMPLES (3).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
IMAGE="cpt-native:arm64"
OUT="${OUT:-results/aarch64-linux-rind.jsonl}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"

docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "missing image $IMAGE (build per docker/README.md)" >&2; exit 1; }

case "$OUT" in
    /*) OUT_DIR="$(dirname "$OUT")" ;;
    *)  OUT_DIR="$ROOT/$(dirname "$OUT")" ;;
esac
mkdir -p "$OUT_DIR"
OUT_FILE="$(basename "$OUT")"
rm -f "$OUT_DIR/$OUT_FILE"   # overwrite (no --append)

exec "$ROOT/scripts/bench-lock.sh" docker run --rm --platform linux/arm64 \
    -v "$OUT_DIR:/work/out" \
    "$IMAGE" bench --backend rind \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --target aarch64-linux --runtime "docker linux/arm64" \
    --out "/work/out/$OUT_FILE" "$@"
