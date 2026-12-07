#!/bin/bash
# Run a command while holding the global benchmark lock (SPEC.md "Benchmark-run rules").
#
#   scripts/bench-lock.sh <cmd> [args...]
#
# Lock = directory /tmp/cpt-bench.lock (mkdir is atomic), with the holder's PID in
# /tmp/cpt-bench.lock/pid. A lock whose PID is no longer running (or whose pid file has been
# missing for over 30 s) is treated as stale and broken. Waiters poll every 2 s.
#
# Run it on the HOST, around `docker run ...` / `wasmtime ...` / a native `cpt bench`: a
# container has its own /tmp and PID namespace, so a lock taken inside one protects nothing.
# Works with macOS's bash 3.2. Env: CPT_BENCH_LOCK (lock dir), CPT_BENCH_LOCK_POLL (seconds).

LOCK="${CPT_BENCH_LOCK:-/tmp/cpt-bench.lock}"
POLL="${CPT_BENCH_LOCK_POLL:-2}"

if [ $# -eq 0 ]; then
    echo "usage: $0 <command> [args...]" >&2
    exit 2
fi

held=0
release() {
    if [ "$held" = 1 ]; then
        # Only remove the lock if it is still ours.
        if [ "$(cat "$LOCK/pid" 2>/dev/null)" = "$$" ]; then
            rm -f "$LOCK/pid" "$LOCK/cmd"
            rmdir "$LOCK" 2>/dev/null
        fi
        held=0
    fi
}
trap release EXIT
trap 'release; exit 130' INT
trap 'release; exit 143' TERM
trap 'release; exit 129' HUP

missing=0
announced=0
while :; do
    if mkdir "$LOCK" 2>/dev/null; then
        held=1
        echo "$$" > "$LOCK/pid"
        echo "$*" > "$LOCK/cmd"
        break
    fi
    pid="$(cat "$LOCK/pid" 2>/dev/null)"
    if [ -n "$pid" ]; then
        missing=0
        if ! kill -0 "$pid" 2>/dev/null; then
            # Holder is gone: break the stale lock (rename first so only one waiter wins).
            stale="$LOCK.stale.$$"
            if mv "$LOCK" "$stale" 2>/dev/null; then
                echo "bench-lock: removed stale lock of dead pid $pid" >&2
                rm -rf "$stale"
            fi
            continue
        fi
    else
        # Lock dir exists without a pid file: holder is between mkdir and writing the pid,
        # or died there. Give it 30 s.
        missing=$((missing + POLL))
        if [ "$missing" -ge 30 ]; then
            stale="$LOCK.stale.$$"
            if mv "$LOCK" "$stale" 2>/dev/null; then
                echo "bench-lock: removed stale lock without pid file" >&2
                rm -rf "$stale"
            fi
            missing=0
            continue
        fi
    fi
    if [ "$announced" = 0 ]; then
        echo "bench-lock: waiting for $LOCK (held by pid ${pid:-?}: $(cat "$LOCK/cmd" 2>/dev/null))" >&2
        announced=1
    fi
    sleep "$POLL"
done

"$@"
status=$?
release
exit $status
