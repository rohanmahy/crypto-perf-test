#!/usr/bin/env python3
"""Generate the per-target comparison tables used in RESULTS.md.

Usage: python3 -I scripts/results_tables.py results/*.jsonl > /tmp/tables.md

The library label comes from the file name (results/<target>-<library>.jsonl), so the two OpenSSL
versions are distinct columns. Public-key operations are shown as time per operation; AEAD, hash and
KDF operations as MB/s at 16 KiB (AEAD/hash) or ns/op (HKDF, SHAKE). The best value in each row is
bold, and every other cell shows its ratio to the best.
"""
import json
import os
import sys
from collections import defaultdict

TARGETS = ["aarch64-linux", "amd64-linux", "wasm32-wasi", "wasm32-browser"]
LIBS = ["rustcrypto", "aws-lc-rs", "openssl-3.5.10", "openssl-4.1.1", "rind", "p384-rs", "ed448-rs"]
LIB_TITLES = {"rustcrypto": "RustCrypto", "aws-lc-rs": "aws-lc-rs", "openssl-3.5.10": "OpenSSL 3.5.10",
              "openssl-4.1.1": "OpenSSL 4.1.1", "rind": "Rind",
              "p384-rs": "p384-rs", "ed448-rs": "ed448-rs"}
TARGET_TITLES = {
    "aarch64-linux": "aarch64-linux (native arm64, Docker/OrbStack on M4 Pro)",
    "amd64-linux": "amd64-linux (EMULATED: Rosetta 2, no AVX/AVX2/SHA-NI/ADX/VAES)",
    "wasm32-wasi": "wasm32-wasi (wasmtime 51.0.1, wasip1, simd128)",
    "wasm32-browser": "wasm32-browser (headless Chromium 159, Web Worker, simd128)",
}
CATEGORIES = ["kem", "sig", "aead", "hash", "kdf"]


def load(paths):
    data = defaultdict(dict)  # (target, lib) -> {(cat, alg, op, size): rec}
    order = []                # row keys in first-seen order
    seen = set()
    for p in paths:
        stem = os.path.basename(p)[: -len(".jsonl")]
        target = next(t for t in TARGETS if stem.startswith(t + "-"))
        lib = stem[len(target) + 1:]
        with open(p) as f:
            for line in f:
                r = json.loads(line)
                key = (r["category"], r["alg"], r["op"], r["size"])
                data[(target, lib)][key] = r
                if key not in seen:
                    seen.add(key)
                    order.append(key)
    return data, order


def fmt_time(ns):
    if ns >= 1e6:
        return f"{ns / 1e6:.2f} ms"
    if ns >= 1e3:
        return f"{ns / 1e3:.1f} µs"
    return f"{ns:.0f} ns"


def throughput_row(key):
    cat, _, _, size = key
    return cat in ("aead", "hash") and size is not None and size >= 1024


def table(data, order, target, cats, sizes=None):
    out = []
    head = "| alg | op | size | " + " | ".join(LIB_TITLES[l] for l in LIBS) + " |"
    out.append(head)
    out.append("|---|---|---:|" + "---:|" * len(LIBS))
    for key in order:
        cat, alg, op, size = key
        if cat not in cats or (sizes is not None and size not in sizes):
            continue
        recs = [data.get((target, l), {}).get(key) for l in LIBS]
        if not any(recs):
            continue
        tp = throughput_row(key)
        vals = [(r["mb_per_sec"] if tp else r["ns_per_op"]) if r else None for r in recs]
        present = [v for v in vals if v is not None]
        best = max(present) if tp else min(present)
        cells = []
        for v in vals:
            if v is None:
                cells.append("—")
                continue
            s = f"{v:,.0f} MB/s" if tp else fmt_time(v)
            if v == best and len(present) > 1:
                s = f"**{s}**"
            elif len(present) > 1:
                ratio = (best / v) if tp else (v / best)
                s = f"{s} ({ratio:.1f}×)"
            cells.append(s)
        size_s = "-" if size is None else str(size)
        if alg == "Ed25519" and op == "batch-verify":
            op = "batch-verify (per sig, n=64)"
        out.append(f"| {alg} | {op} | {size_s} | " + " | ".join(cells) + " |")
    return "\n".join(out)


def main():
    data, order = load(sys.argv[1:])
    for target in TARGETS:
        print(f"### {TARGET_TITLES[target]}\n")
        print("#### Key exchange / KEMs (time per op, lower is better)\n")
        print(table(data, order, target, {"kem"}) + "\n")
        print("#### Signatures (time per op, lower is better)\n")
        print(table(data, order, target, {"sig"}) + "\n")
        print("#### AEAD and hash throughput at 16 KiB (higher is better)\n")
        print(table(data, order, target, {"aead", "hash"}, sizes={16384}) + "\n")
        print("#### AEAD and hash latency at 64 bytes (time per op, lower is better)\n")
        print(table(data, order, target, {"aead", "hash"}, sizes={64}) + "\n")
        print("#### KDF (time per op, lower is better)\n")
        print(table(data, order, target, {"kdf"}) + "\n")


if __name__ == "__main__":
    main()
