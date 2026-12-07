#!/usr/bin/env python3
"""Validate vectors/*.json against the "Test vector format" in SPEC.md.

usage: python3 -I vectors/validate.py [VECTORS_DIR]

Stdlib only. Checks:
  * file/vector schema (required + optional fields, no unknown fields), unique ids
  * lowercase, even-length hex for every byte string
  * expected byte lengths per algorithm
  * recomputes what the stdlib can: SHA-2/SHA-3 (hashlib), SHAKE128/256 (hashlib),
    HKDF-SHA256/384 (hmac); plus pure-integer checks for X25519/X448/P-curve ECDH
    (pk = sk*G, ss = DH(sk, ct)) and ECDSA verify, and hash-based consistency checks
    of ML-KEM decapsulation keys (H(ek) inside dk) and ML-DSA private keys (tr = H(pk)).
Exits non-zero on any failure.
"""
import hashlib
import hmac
import json
import os
import re
import sys
from collections import Counter

CATS = {
    "kem": ["X25519", "X448", "P-256", "P-384", "P-521", "ML-KEM-768", "ML-KEM-1024",
            "MLKEM768-P256", "MLKEM768-X25519", "MLKEM1024-P384"],
    "sig": ["Ed25519", "Ed448", "P-256", "P-384", "P-521", "ML-DSA-44", "ML-DSA-65", "ML-DSA-87"],
    "aead": ["AES-128-GCM", "AES-256-GCM", "ChaCha20-Poly1305", "AEGIS-128L", "AEGIS-256",
             "AEGIS-128X2", "AEGIS-128X4", "AEGIS-256X2", "AEGIS-256X4"],
    "hash": ["SHA-256", "SHA-384", "SHA-512", "SHA3-256", "SHA3-384", "SHA3-512"],
    "kdf": ["HKDF-SHA256", "HKDF-SHA384", "SHAKE128", "SHAKE256"],
}
BASE = ("alg", "id", "source")
# (required fields, optional fields) per category / sub-kind
SCHEMA = {
    "hash": (("msg", "md"), ()),
    "hkdf": (("ikm", "salt", "info", "len", "okm"), ()),
    "shake": (("msg", "len", "out"), ()),
    "aead": (("key", "nonce", "aad", "pt", "ct", "tag", "result"), ()),
    "sig": (("pk", "msg", "sig", "result"), ("sk", "seed", "deterministic")),
    "kem": (("pk", "ct", "ss"), ("sk", "seed", "eseed")),
}
NON_HEX = {"alg", "id", "source", "result", "len", "deterministic"}

# expected byte lengths
KEM_LEN = {
    "X25519": dict(sk=32, pk=32, ct=32, ss=32),
    "X448": dict(sk=56, pk=56, ct=56, ss=56),
    "P-256": dict(sk=32, pk=65, ct=65, ss=32),
    "P-384": dict(sk=48, pk=97, ct=97, ss=48),
    "P-521": dict(sk=66, pk=133, ct=133, ss=66),
    "ML-KEM-768": dict(seed=64, sk=2400, pk=1184, ct=1088, ss=32, eseed=32),
    "ML-KEM-1024": dict(seed=64, sk=3168, pk=1568, ct=1568, ss=32, eseed=32),
    # draft-irtf-cfrg-concrete-hybrid-kems-04: pk/ct = PQ || T; eseed = full encap randomness
    "MLKEM768-P256": dict(seed=32, pk=1184 + 65, ct=1088 + 65, ss=32, eseed=160),
    "MLKEM768-X25519": dict(seed=32, pk=1184 + 32, ct=1088 + 32, ss=32, eseed=64),
    "MLKEM1024-P384": dict(seed=32, pk=1568 + 97, ct=1568 + 97, ss=32, eseed=80),
}
SIG_LEN = {
    "Ed25519": dict(sk=32, pk=32, sig=64),
    "Ed448": dict(sk=57, pk=57, sig=114),
    "P-256": dict(sk=32, pk=65, sig=64),
    "P-384": dict(sk=48, pk=97, sig=96),
    "P-521": dict(sk=66, pk=133, sig=132),
    "ML-DSA-44": dict(seed=32, sk=2560, pk=1312, sig=2420),
    "ML-DSA-65": dict(seed=32, sk=4032, pk=1952, sig=3309),
    "ML-DSA-87": dict(seed=32, sk=4896, pk=2592, sig=4627),
}
AEAD_LEN = {  # key, nonce
    "AES-128-GCM": (16, 12), "AES-256-GCM": (32, 12), "ChaCha20-Poly1305": (32, 12),
    "AEGIS-128L": (16, 16), "AEGIS-128X2": (16, 16), "AEGIS-128X4": (16, 16),
    "AEGIS-256": (32, 32), "AEGIS-256X2": (32, 32), "AEGIS-256X4": (32, 32),
}
HASH = {"SHA-256": "sha256", "SHA-384": "sha384", "SHA-512": "sha512",
        "SHA3-256": "sha3_256", "SHA3-384": "sha3_384", "SHA3-512": "sha3_512"}
HKDF = {"HKDF-SHA256": "sha256", "HKDF-SHA384": "sha384"}
SHAKE = {"SHAKE128": "shake_128", "SHAKE256": "shake_256"}

errors = []


def err(vid, msg):
    errors.append("%s: %s" % (vid, msg))


def b(v, k):
    return bytes.fromhex(v[k])


# ---------------------------------------------------------------- X25519 / X448 (RFC 7748)

def x_ladder(k, u, bits, p, a24):
    x1, x2, z2, x3, z3, swap = u, 1, 0, u, 1, 0
    for t in reversed(range(bits)):
        kt = (k >> t) & 1
        swap ^= kt
        if swap:
            x2, x3, z2, z3 = x3, x2, z3, z2
        swap = kt
        A, B = (x2 + z2) % p, (x2 - z2) % p
        AA, BB = A * A % p, B * B % p
        E = (AA - BB) % p
        C, D = (x3 + z3) % p, (x3 - z3) % p
        DA, CB = D * A % p, C * B % p
        x3, z3 = (DA + CB) ** 2 % p, x1 * (DA - CB) ** 2 % p
        x2, z2 = AA * BB % p, E * (AA + a24 * E) % p
    if swap:
        x2, z2 = x3, z3
    return x2 * pow(z2, p - 2, p) % p


def x25519(k, u):
    k = bytearray(k)
    k[0] &= 248
    k[31] &= 127
    k[31] |= 64
    p = 2 ** 255 - 19
    uu = int.from_bytes(u, "little") & ((1 << 255) - 1)
    return x_ladder(int.from_bytes(k, "little"), uu % p, 255, p, 121665).to_bytes(32, "little")


def x448(k, u):
    k = bytearray(k)
    k[0] &= 252
    k[55] |= 128
    p = 2 ** 448 - 2 ** 224 - 1
    return x_ladder(int.from_bytes(k, "little"), int.from_bytes(u, "little") % p, 448, p,
                    39081).to_bytes(56, "little")


# ---------------------------------------------------------------- NIST P-curves

CURVES = {
    "P-256": dict(
        p=0xffffffff00000001000000000000000000000000ffffffffffffffffffffffff,
        b=0x5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b,
        n=0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551,
        gx=0x6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296,
        gy=0x4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5,
        size=32, hash="sha256"),
    "P-384": dict(
        p=int("ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
              "fffeffffffff0000000000000000ffffffff", 16),
        b=int("b3312fa7e23ee7e4988e056be3f82d19181d9c6efe8141120314088f5013"
              "875ac656398d8a2ed19d2a85c8edd3ec2aef", 16),
        n=int("ffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f437"
              "2ddf581a0db248b0a77aecec196accc52973", 16),
        gx=int("aa87ca22be8b05378eb1c71ef320ad746e1d3b628ba79b9859f741e08254"
               "2a385502f25dbf55296c3a545e3872760ab7", 16),
        gy=int("3617de4a96262c6f5d9e98bf9292dc29f8f41dbd289a147ce9da3113b5f0"
               "b8c00a60b1ce1d7e819d7a431d7c90ea0e5f", 16),
        size=48, hash="sha384"),
    "P-521": dict(
        p=2 ** 521 - 1,
        b=int("0051953eb9618e1c9a1f929a21a0b68540eea2da725b99b315f3b8b489918ef1"
              "09e156193951ec7e937b1652c0bd3bb1bf073573df883d2c34f1ef451fd46b50"
              "3f00", 16),
        n=int("01ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
              "fffa51868783bf2f966b7fcc0148f709a5d03bb5c9b8899c47aebb6fb71e9138"
              "6409", 16),
        gx=int("00c6858e06b70404e9cd9e3ecb662395b4429c648139053fb521f828af606b4d"
               "3dbaa14b5e77efe75928fe1dc127a2ffa8de3348b3c1856a429bf97e7e31c2e5"
               "bd66", 16),
        gy=int("011839296a789a3bc0045c8a5fb42c7d1bd998f54449579b446817afbd17273e"
               "662c97ee72995ef42640c550b9013fad0761353c7086a272c24088be94769fd1"
               "6650", 16),
        size=66, hash="sha512"),
}


def ec_add(c, P, Q):
    p = c["p"]
    if P is None:
        return Q
    if Q is None:
        return P
    if P[0] == Q[0]:
        if (P[1] + Q[1]) % p == 0:
            return None
        lam = (3 * P[0] * P[0] - 3) * pow(2 * P[1], -1, p) % p
    else:
        lam = (Q[1] - P[1]) * pow(Q[0] - P[0], -1, p) % p
    x = (lam * lam - P[0] - Q[0]) % p
    return x, (lam * (P[0] - x) - P[1]) % p


def ec_mul(c, k, P):
    R = None
    for bit in bin(k)[2:]:
        R = ec_add(c, R, R)
        if bit == "1":
            R = ec_add(c, R, P)
    return R


def ec_point(c, data):
    n = c["size"]
    if len(data) != 1 + 2 * n or data[0] != 4:
        return None
    x, y = int.from_bytes(data[1:1 + n], "big"), int.from_bytes(data[1 + n:], "big")
    p = c["p"]
    if x >= p or y >= p or (y * y - (x ** 3 - 3 * x + c["b"])) % p:
        return None
    return x, y


def ec_enc(c, P):
    n = c["size"]
    return b"\x04" + P[0].to_bytes(n, "big") + P[1].to_bytes(n, "big")


def ecdsa_verify(c, P, msg, sig):
    n, size = c["n"], c["size"]
    r, s = int.from_bytes(sig[:size], "big"), int.from_bytes(sig[size:], "big")
    if not (0 < r < n and 0 < s < n):
        return False
    h = hashlib.new(c["hash"], msg).digest()
    e = int.from_bytes(h, "big")
    nbits = n.bit_length()
    if len(h) * 8 > nbits:
        e >>= len(h) * 8 - nbits
    w = pow(s, -1, n)
    R = ec_add(c, ec_mul(c, e * w % n, (c["gx"], c["gy"])), ec_mul(c, r * w % n, P))
    return R is not None and R[0] % n == r


# ---------------------------------------------------------------- HKDF

def hkdf(hname, ikm, salt, info, L):
    hlen = hashlib.new(hname).digest_size
    prk = hmac.new(salt or b"\0" * hlen, ikm, hname).digest()
    out, t, i = b"", b"", 1
    while len(out) < L:
        t = hmac.new(prk, t + info + bytes([i]), hname).digest()
        out += t
        i += 1
    return out[:L]


# ---------------------------------------------------------------- checks

def check_lengths(v, table):
    for k, n in table.items():
        if k in v and len(v[k]) != 2 * n:
            err(v["id"], "%s is %d bytes, expected %d" % (k, len(v[k]) // 2, n))


def check_kem(v):
    alg, vid = v["alg"], v["id"]
    check_lengths(v, KEM_LEN[alg])
    if alg.startswith("MLKEM"):
        if "sk" in v:
            err(vid, "hybrid vectors carry seed, not sk")
        if "seed" not in v:
            err(vid, "hybrid vector without seed")
        return
    if alg.startswith("ML-KEM"):
        if "seed" not in v and "sk" not in v:
            err(vid, "ML-KEM vector needs seed or sk")
        if "sk" in v:
            # FIPS 203: dk = dk_PKE || ek || H(ek) || z, H = SHA3-256
            sk, pk = b(v, "sk"), b(v, "pk")
            k = len(pk) // 384
            if sk[384 * k:768 * k + 32] != pk:
                err(vid, "ek not embedded in dk")
            if sk[768 * k + 32:768 * k + 64] != hashlib.sha3_256(pk).digest():
                err(vid, "H(ek) in dk does not match SHA3-256(pk)")
        return
    for k in ("seed", "eseed"):
        if k in v:
            err(vid, "ECDH vector has unexpected %s" % k)
    if "sk" not in v:
        err(vid, "ECDH vector without sk")
        return
    sk, pk, ct, ss = b(v, "sk"), b(v, "pk"), b(v, "ct"), b(v, "ss")
    if alg in ("X25519", "X448"):
        f, base = (x25519, b"\x09" + b"\0" * 31) if alg == "X25519" else (x448, b"\x05" + b"\0" * 55)
        if f(sk, base) != pk:
            err(vid, "pk != %s(sk, base)" % alg)
        if f(sk, ct) != ss:
            err(vid, "ss != %s(sk, ct)" % alg)
        return
    c = CURVES[alg]
    d = int.from_bytes(sk, "big")
    P, Q = ec_point(c, pk), ec_point(c, ct)
    if not 0 < d < c["n"]:
        err(vid, "sk out of range")
        return
    if P is None or Q is None:
        err(vid, "pk/ct not an uncompressed point on the curve")
        return
    if ec_enc(c, ec_mul(c, d, (c["gx"], c["gy"]))) != pk:
        err(vid, "pk != sk*G")
    S = ec_mul(c, d, Q)
    if S is None or S[0].to_bytes(c["size"], "big") != ss:
        err(vid, "ss != x(sk*ct)")


def check_sig(v):
    alg, vid = v["alg"], v["id"]
    check_lengths(v, SIG_LEN[alg])
    if alg.startswith("ML-DSA"):
        if "deterministic" in v and not isinstance(v["deterministic"], bool):
            err(vid, "deterministic must be a boolean")
        if v.get("deterministic") and "sk" not in v and "seed" not in v:
            err(vid, "deterministic vector without sk or seed")
        if "sk" in v:
            # FIPS 204: sk = rho || K || tr || ..., tr = H(pk, 64), rho = pk[:32]
            sk, pk = b(v, "sk"), b(v, "pk")
            if sk[:32] != pk[:32]:
                err(vid, "rho in sk != rho in pk")
            if sk[64:128] != hashlib.shake_256(pk).digest(64):
                err(vid, "tr in sk != SHAKE256(pk, 64)")
    else:
        for k in ("seed", "deterministic"):
            if k in v:
                err(vid, "%s only allowed for ML-DSA" % k)
    if alg.startswith("P-"):
        if "sk" in v:
            err(vid, "ECDSA vectors are verify-only here (no sk expected)")
        c = CURVES[alg]
        P = ec_point(c, b(v, "pk"))
        if P is None:
            err(vid, "pk not an uncompressed point on the curve")
            return
        ok = ecdsa_verify(c, P, b(v, "msg"), b(v, "sig"))
        if ok != (v["result"] == "valid"):
            err(vid, "ECDSA verify gives %s, vector says %s" % (ok, v["result"]))


def check_aead(v):
    vid = v["id"]
    kl, nl = AEAD_LEN[v["alg"]]
    check_lengths(v, dict(key=kl, nonce=nl, tag=16))
    if v["result"] == "valid" and len(v["pt"]) != len(v["ct"]):
        err(vid, "pt and ct lengths differ")
    if v["result"] == "invalid" and v["pt"] and len(v["pt"]) != len(v["ct"]):
        err(vid, "invalid vector: pt must be empty or match ct length")


def check_hash(v):
    h = hashlib.new(HASH[v["alg"]], b(v, "msg")).hexdigest()
    if h != v["md"]:
        err(v["id"], "md mismatch (hashlib gives %s)" % h)


def check_kdf(v):
    vid = v["id"]
    if not isinstance(v["len"], int) or isinstance(v["len"], bool) or v["len"] < 0:
        err(vid, "len must be a non-negative integer")
        return
    if v["alg"] in HKDF:
        if len(v["okm"]) != 2 * v["len"]:
            err(vid, "okm length != len")
        out = hkdf(HKDF[v["alg"]], b(v, "ikm"), b(v, "salt"), b(v, "info"), v["len"]).hex()
        if out != v["okm"]:
            err(vid, "okm mismatch (hmac gives %s...)" % out[:32])
    else:
        if len(v["out"]) != 2 * v["len"]:
            err(vid, "out length != len")
        out = hashlib.new(SHAKE[v["alg"]], b(v, "msg")).hexdigest(v["len"])
        if out != v["out"]:
            err(vid, "out mismatch (hashlib gives %s...)" % out[:32])


CHECK = {"kem": check_kem, "sig": check_sig, "aead": check_aead, "hash": check_hash, "kdf": check_kdf}


def schema_for(cat, v):
    if cat == "kdf":
        return SCHEMA["hkdf" if v.get("alg") in HKDF else "shake"]
    return SCHEMA[cat]


def main():
    d = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    all_ids = set()
    summary = []
    for cat in CATS:
        path = os.path.join(d, cat + ".json")
        try:
            with open(path, encoding="utf-8") as f:
                doc = json.load(f)
        except (OSError, ValueError) as e:
            errors.append("%s: cannot load: %s" % (path, e))
            continue
        if not isinstance(doc, dict) or set(doc) != {"vectors"} or not isinstance(doc["vectors"], list):
            errors.append('%s: top level must be {"vectors": [...]}' % path)
            continue
        counts = Counter()
        for i, v in enumerate(doc["vectors"]):
            vid = v.get("id") if isinstance(v, dict) else None
            label = "%s.json[%d]%s" % (cat, i, " (%s)" % vid if vid else "")
            if not isinstance(v, dict):
                errors.append(label + ": not an object")
                continue
            missing = [k for k in BASE if not isinstance(v.get(k), str) or not v.get(k)]
            if missing:
                errors.append(label + ": missing/empty %s" % ",".join(missing))
                continue
            if v["alg"] not in CATS[cat]:
                errors.append(label + ": unknown alg %r for %s" % (v["alg"], cat))
                continue
            if vid in all_ids:
                errors.append(label + ": duplicate id")
            all_ids.add(vid)
            req, opt = schema_for(cat, v)
            miss = [k for k in req if k not in v]
            extra = [k for k in v if k not in BASE + req + opt]
            if miss or extra:
                errors.append(label + ": missing %s / unexpected %s" % (miss, extra))
                continue
            bad_hex = [k for k in v if k not in NON_HEX
                       and (not isinstance(v[k], str) or not re.fullmatch(r"(?:[0-9a-f]{2})*", v[k]))]
            if bad_hex:
                errors.append(label + ": not lowercase even-length hex: %s" % ",".join(bad_hex))
                continue
            if "result" in v and v["result"] not in ("valid", "invalid"):
                errors.append(label + ": result must be valid|invalid")
                continue
            try:
                CHECK[cat](v)
            except Exception as e:  # report, don't crash
                err(vid, "checker exception: %r" % e)
            counts[(v["alg"], v.get("result", "-"))] += 1
        for alg in CATS[cat]:
            tot = sum(n for (a, _), n in counts.items() if a == alg)
            inv = counts.get((alg, "invalid"), 0)
            summary.append("  %-5s %-18s %3d%s" % (cat, alg, tot, " (%d invalid)" % inv if inv else ""))
            if tot == 0:
                summary[-1] += "   <-- no vectors"
    print("vector counts:")
    print("\n".join(summary))
    if errors:
        print("\n%d error(s):" % len(errors))
        for e in errors:
            print("  " + e)
        sys.exit(1)
    print("\nOK: %d vectors" % len(all_ids))


if __name__ == "__main__":
    main()
