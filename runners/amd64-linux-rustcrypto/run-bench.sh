#!/bin/bash
# Full benchmark: RustCrypto backend, amd64-linux target, run in an emulated linux/amd64
# Docker container on Apple silicon (Rosetta/QEMU) -> flagged --emulated.
# Requires image cpt-native:amd64 (docker/native/Dockerfile, --platform linux/amd64). Builds nothing.
#
#   runners/amd64-linux-rustcrypto/run-bench.sh            # full run -> results/amd64-linux-rustcrypto.jsonl
#   OUT=/tmp/x.jsonl TIME_MS=20 SAMPLES=1 runners/amd64-linux-rustcrypto/run-bench.sh --category hash
#
# Extra args (filters such as --category/--alg/--op) are appended to `cpt bench`; cpt rejects
# repeated options, so override --time-ms/--samples via TIME_MS/SAMPLES (SPEC defaults 500/3).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
IMAGE="${IMAGE:-cpt-native:amd64}"
TIME_MS="${TIME_MS:-500}"
SAMPLES="${SAMPLES:-3}"
OUT="${OUT:-$ROOT/results/amd64-linux-rustcrypto.jsonl}"
mkdir -p "$(dirname "$OUT")"
OUTDIR="$(cd "$(dirname "$OUT")" && pwd)"
OUTFILE="$(basename "$OUT")"

docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "missing image $IMAGE" >&2; exit 1; }

exec "$ROOT/scripts/bench-lock.sh" docker run --rm --platform linux/amd64 \
    -v "$OUTDIR:/work/out" "$IMAGE" \
    bench --backend rustcrypto --target amd64-linux \
    --runtime "docker linux/amd64 (emulated)" --emulated \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --out "/work/out/$OUTFILE" "$@"
