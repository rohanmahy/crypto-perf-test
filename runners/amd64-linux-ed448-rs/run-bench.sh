#!/bin/bash
# Full benchmark for combo amd64-linux-ed448-rs (SPEC defaults: --time-ms 500 --samples 3).
# Runs in an EMULATED linux/amd64 Docker container on Apple silicon (OrbStack, Rosetta 2) ->
# flagged --emulated. Image cpt-small:amd64 (docker/small/Dockerfile, --platform linux/amd64).
# Rosetta exposes no BMI2/ADX: p384-rs uses its baseline x86_64 mul/adc asm (no MULX path);
# ed448-rs has only a baseline x86_64 asm path. Builds nothing. The docker run is wrapped in
# scripts/bench-lock.sh on the host.
#
#   runners/amd64-linux-ed448-rs/run-bench.sh [extra cpt bench args...]
#
# Env overrides (for smoke tests): OUT (path relative to repo root or absolute, default
# results/amd64-linux-ed448-rs.jsonl), TIME_MS (500), SAMPLES (3), IMAGE (cpt-small:amd64).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
IMAGE="${IMAGE:-cpt-small:amd64}"
OUT="${OUT:-results/amd64-linux-ed448-rs.jsonl}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"

docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "missing image $IMAGE (build per docker/README.md)" >&2; exit 1; }

case "$OUT" in
    /*) OUT_DIR="$(dirname "$OUT")" ;;
    *)  OUT_DIR="$ROOT/$(dirname "$OUT")" ;;
esac
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT_FILE="$(basename "$OUT")"
rm -f "$OUT_DIR/$OUT_FILE"   # overwrite (no --append)

exec "$ROOT/scripts/bench-lock.sh" docker run --rm --platform linux/amd64 \
    -v "$OUT_DIR:/work/out" \
    "$IMAGE" bench --backend ed448-rs \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --target amd64-linux --runtime "docker linux/amd64 (emulated)" --emulated \
    --out "/work/out/$OUT_FILE" "$@"
