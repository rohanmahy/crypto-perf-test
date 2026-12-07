#!/bin/bash
# Full benchmark: OpenSSL 4.1.1 on amd64-linux, EMULATED (Docker --platform linux/amd64 on an
# Apple Silicon host; OrbStack runs x86_64 containers through Rosetta 2).
# Builds nothing: needs the existing image cpt-openssl:4.1.1-amd64 (docker/openssl/Dockerfile).
#
#   runners/amd64-linux-openssl-4.1.1/run-bench.sh            # SPEC defaults -> results/<combo>.jsonl
#   runners/amd64-linux-openssl-4.1.1/run-bench.sh --time-ms 20 --samples 1 --category hash \
#       --out /tmp/amd64-linux-openssl-4.1.1/smoke.jsonl       # smoke test (extra args appended)
#
# --time-ms / --samples / --out override the defaults (500 / 3 / results/<combo>.jsonl); any other
# args (--category, --alg, --op, --warmup-ms, ...) are passed through to `cpt bench`. The --out
# directory is bind-mounted at /out.
set -euo pipefail

COMBO=amd64-linux-openssl-4.1.1
IMAGE=cpt-openssl:4.1.1-amd64
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

# Resolve --out (default results/$COMBO.jsonl) to a host dir + file name.
OUT="results/$COMBO.jsonl"
TIME_MS=500
SAMPLES=3
ARGS=()
while [ $# -gt 0 ]; do
    case "$1" in
        --out) OUT="$2"; shift 2 ;;
        --out=*) OUT="${1#--out=}"; shift ;;
        --time-ms) TIME_MS="$2"; shift 2 ;;
        --samples) SAMPLES="$2"; shift 2 ;;
        *) ARGS+=("$1"); shift ;;
    esac
done
OUT_DIR="$(dirname "$OUT")"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT_FILE="$(basename "$OUT")"

docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "missing image $IMAGE (build it first, see docker/README.md)" >&2; exit 1; }
arch="$(docker image inspect "$IMAGE" --format '{{.Architecture}}')"
[ "$arch" = amd64 ] || { echo "$IMAGE is $arch, expected amd64" >&2; exit 1; }

exec "$ROOT/scripts/bench-lock.sh" docker run --rm --platform linux/amd64 \
    -v "$OUT_DIR:/out" "$IMAGE" bench \
    --backend openssl \
    --time-ms "$TIME_MS" --samples "$SAMPLES" \
    --target amd64-linux --runtime "docker linux/amd64 (emulated)" --emulated \
    "${ARGS[@]+"${ARGS[@]}"}" \
    --out "/out/$OUT_FILE"
