#!/bin/bash
# Full benchmark: rind backend, amd64-linux target, run in an emulated linux/amd64 Docker
# container on Apple silicon (Docker Desktop: Rosetta or QEMU) -> flagged --emulated.
# Requires image cpt-native:amd64 (docker/native/Dockerfile, --platform linux/amd64). Builds nothing.
#
#   runners/amd64-linux-rind/run-bench.sh            # full run -> results/amd64-linux-rind.jsonl
#   OUT=/tmp/amd64-linux-rind/smoke.jsonl runners/amd64-linux-rind/run-bench.sh --time-ms 20 --samples 1 --category hash
#
# Extra args are appended to `cpt bench`. cpt rejects repeated options, so the SPEC defaults
# (--time-ms 500 --samples 3) are only added when the caller does not pass them.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
IMAGE="${IMAGE:-cpt-native:amd64}"
OUT="${OUT:-$ROOT/results/amd64-linux-rind.jsonl}"
mkdir -p "$(dirname "$OUT")"
OUTDIR="$(cd "$(dirname "$OUT")" && pwd)"
OUTFILE="$(basename "$OUT")"

DEFAULTS=()
case " $* " in *" --time-ms "*) ;; *) DEFAULTS+=(--time-ms 500) ;; esac
case " $* " in *" --samples "*) ;; *) DEFAULTS+=(--samples 3) ;; esac

docker image inspect "$IMAGE" >/dev/null 2>&1 || { echo "missing image $IMAGE" >&2; exit 1; }

exec "$ROOT/scripts/bench-lock.sh" docker run --rm --platform linux/amd64 \
    -v "$OUTDIR:/work/out" "$IMAGE" \
    bench --backend rind --target amd64-linux \
    --runtime "docker linux/amd64 (emulated)" --emulated \
    ${DEFAULTS[@]+"${DEFAULTS[@]}"} \
    --out "/work/out/$OUTFILE" "$@"
