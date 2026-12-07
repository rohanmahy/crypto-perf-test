#!/usr/bin/env python3
"""Convert upstream test vectors into the vectors/*.json format defined in SPEC.md.

usage: python3 -I vectors/scripts/convert.py SRC_DIR OUT_DIR

SRC_DIR is the scratch directory filled by vectors/scripts/fetch.sh. Its contents are
treated as untrusted data: they are only parsed (JSON / plain text), never executed.
Stdlib only.
"""
import base64
import json
import os
import re
import sys
import zipfile

SRC = None


def die(msg):
    sys.exit("convert.py: " + msg)


def check(cond, msg):
    if not cond:
        die(msg)


def load_json(*parts):
    with open(os.path.join(SRC, *parts), encoding="utf-8") as f:
        return json.load(f)


def load_text(*parts):
    with open(os.path.join(SRC, *parts), encoding="utf-8") as f:
        return f.read()


def hx(s):
    """Normalize a hex string: lowercase, validated."""
    s = s.strip().lower()
    check(re.fullmatch(r"(?:[0-9a-f]{2})*", s) is not None, "bad hex: %r" % s[:40])
    return s


def b64u(s, n=None):
    raw = base64.urlsafe_b64decode(s + "=" * (-len(s) % 4))
    if n is not None:
        check(len(raw) <= n, "JWK value too long")
        raw = raw.rjust(n, b"\0")
    return raw.hex()


def text_lines(txt):
    """Split an RFC/I-D text file into lines with page headers/footers removed."""
    out = []
    for line in txt.replace("\r", "").split("\n"):
        if "\f" in line:
            continue
        if re.search(r"\[Page \d+\]\s*$", line):
            continue
        if re.match(r"^(RFC \d{4}|Internet-Draft) {2,}", line):
            continue
        out.append(line)
    return out


def section(lines, start_re, end_re):
    """Lines strictly between the first line matching start_re and the next matching end_re."""
    for i, l in enumerate(lines):
        if re.match(start_re, l):
            for j in range(i + 1, len(lines)):
                if re.match(end_re, lines[j]):
                    return lines[i + 1:j]
            die("no end for section " + start_re)
    die("section not found: " + start_re)


def cavp_rsp(zipname, member):
    """Parse a NIST CAVP .rsp file (read from the zip, never extracted).

    Returns a list of record dicts; each carries the [bracketed] group params in force
    under the key "_params"."""
    with zipfile.ZipFile(os.path.join(SRC, "cavp", zipname)) as z:
        txt = z.read(member).decode("ascii")
    recs, params, cur, in_header = [], {}, None, False
    for line in txt.replace("\r", "").split("\n"):
        line = line.strip()
        if line.startswith("#"):
            continue
        if not line:
            cur = None
            continue
        m = re.fullmatch(r"\[(\w+) = (\w+)\]", line)
        if m:
            if not in_header:
                params = {}
            in_header = True
            params[m.group(1)] = m.group(2)
            cur = None
            continue
        in_header = False
        if line == "FAIL":
            check(cur is not None, "stray FAIL")
            cur["FAIL"] = True
            continue
        m = re.fullmatch(r"(\w+) = ?(.*)", line)
        check(m is not None, "bad CAVP line %r" % line)
        if cur is None:
            cur = {"_params": params}
            recs.append(cur)
        cur[m.group(1)] = m.group(2).strip()
    return recs


# ---------------------------------------------------------------- RFC parsers

def rfc8032_blocks(lines):
    """Parse '-----NAME' blocks of RFC 8032 section 7 into dicts."""
    blocks, cur, label = [], None, None
    for l in lines:
        m = re.match(r"^   -----(.*)$", l)
        if m:
            if cur:
                blocks.append(cur)
            cur, label = ({"name": m.group(1).strip()} if m.group(1).strip() else None), None
            continue
        if cur is None:
            continue
        s = l.strip()
        if not s:
            continue
        if re.fullmatch(r"[0-9a-f]+", s) and label:
            cur[label] += s
            continue
        if label == "ALGORITHM" and not cur[label]:
            cur[label] = s
            continue
        m = re.fullmatch(r"([A-Z][A-Z ]+?)(?: \(length (\d+) bytes?\))?:", s)
        check(m is not None, "unexpected RFC 8032 line %r" % s)
        label = m.group(1)
        cur[label] = ""
        if m.group(2) is not None:
            cur["_msglen"] = int(m.group(2))
    if cur:
        blocks.append(cur)
    for b in blocks:
        check(len(b.get("MESSAGE", "")) // 2 == b["_msglen"], "msg length mismatch " + b["name"])
    return blocks


def labeled_hex(lines):
    """Generic 'Label:' followed by indented pure-hex lines (RFC 7748 style)."""
    out, label = [], None
    for l in lines:
        s = l.strip()
        if not s:
            continue
        if re.fullmatch(r"[0-9a-f]+", s) and label is not None:
            out[-1][1] += s
        elif s.endswith(":"):
            label = s[:-1]
            out.append([label, ""])
        else:
            label = None
    return dict(out)


def hexdump_sections(lines):
    """RFC 8439 hexdumps: label lines followed by '000  xx xx ...' or 'xx:xx:..' lines."""
    res, label = {}, None
    for l in lines:
        m = re.match(r"^\s*(\d{3})  ((?:[0-9a-f]{2} ){0,15}[0-9a-f]{2})(?:\s|$)", l)
        if m and label is not None:
            data = m.group(2).replace(" ", "")
            check(int(m.group(1)) == len(res[label]) // 2, "hexdump offset mismatch in " + label)
            res[label] += data
            continue
        m = re.match(r"^\s*((?:[0-9a-f]{2}:)+[0-9a-f]{2}):?\s*$", l)
        if m and label is not None:
            res[label] += m.group(1).replace(":", "")
            continue
        s = l.strip()
        if s:
            label = s
            if label not in res:
                res[label] = ""
    return res


def rfc5869_cases(lines):
    cases, cur, field = [], None, None
    for l in lines:
        m = re.match(r"^A\.(\d)\.  Test Case (\d)$", l)
        if m:
            cur = {"case": int(m.group(2))}
            cases.append(cur)
            field = None
            continue
        if cur is None:
            continue
        m = re.match(r"^   (Hash|IKM|salt|info|L|PRK|OKM) *= (.*)$", l)
        if m:
            field, val = m.group(1), m.group(2).strip()
            if field in ("Hash", "L"):
                cur[field] = val
                field = None
                continue
            cur[field] = ""
            cur["_" + field + "_n"] = None
            l = "          " + val
        if field is None:
            continue
        s = l.strip()
        mm = re.match(r"^(?:0x)?([0-9a-f]*)\s*(?:\((\d+) octets\))?$", s)
        if s.startswith("not provided"):
            cur["_" + field + "_n"] = "absent"
            field = None
            continue
        if not s or mm is None:
            field = None
            continue
        cur[field] += mm.group(1)
        if mm.group(2) is not None:
            cur["_" + field + "_n"] = int(mm.group(2))
            field = None
    for c in cases:
        for f in ("IKM", "salt", "info", "OKM"):
            n = c.get("_" + f + "_n")
            if n != "absent":
                check(len(c[f]) // 2 == n, "RFC 5869 length mismatch case %d %s" % (c["case"], f))
    return cases


# --------------------------------------------------------------------- output

def write_vectors(path, vectors):
    ids = [v["id"] for v in vectors]
    check(len(ids) == len(set(ids)), "duplicate ids in " + path)
    with open(path, "w", encoding="utf-8") as f:
        f.write('{"vectors": [\n')
        for i, v in enumerate(vectors):
            f.write("  " + json.dumps(v, separators=(", ", ": ")))
            f.write(",\n" if i + 1 < len(vectors) else "\n")
        f.write("]}\n")
    print("wrote %s (%d vectors)" % (path, len(vectors)))


def first_distinct(tests, n, key=lambda t: t.get("comment", "")):
    """Pick up to n tests, at most one per distinct key (keeps file order)."""
    seen, out = set(), []
    for t in tests:
        k = key(t)
        if k in seen:
            continue
        seen.add(k)
        out.append(t)
        if len(out) == n:
            break
    return out


def wp_tests(fname):
    d = load_json("wp", fname)
    for g in d["testGroups"]:
        for t in g["tests"]:
            yield g, t


# ------------------------------------------------------------------------ KEM

def kem_vectors():
    vec = []
    rfc7748 = text_lines(load_text("rfc", "rfc7748.txt"))
    for alg, sec, nxt in (("X25519", r"^6\.1\.  Curve25519$", r"^6\.2\.  Curve448$"),
                          ("X448", r"^6\.2\.  Curve448$", r"^7\.  Security Considerations$")):
        f = labeled_hex(section(rfc7748, sec, nxt))
        fn = "X25519" if alg == "X25519" else "X448"
        base = "9" if alg == "X25519" else "5"
        a, A = f["Alice's private key, a"], f["Alice's public key, %s(a, %s)" % (fn, base)]
        b, B = f["Bob's private key, b"], f["Bob's public key, %s(b, %s)" % (fn, base)]
        K = f["Their shared secret, K"]
        src = "RFC 7748 Section %s" % ("6.1" if alg == "X25519" else "6.2")
        vec.append({"alg": alg, "id": alg + "-rfc7748-alice", "source": src,
                    "sk": a, "pk": A, "ct": B, "ss": K})
        vec.append({"alg": alg, "id": alg + "-rfc7748-bob", "source": src,
                    "sk": b, "pk": B, "ct": A, "ss": K})
        # Wycheproof JWK files carry the private key's own public key ("x").
        fname = "%s_jwk_test.json" % alg.lower()
        n = 32 if alg == "X25519" else 56
        tests = [t for g, t in wp_tests(fname) if t["result"] == "valid"
                 and "Ktv" not in t["flags"]]
        for t in first_distinct(tests, 5):
            vec.append({"alg": alg, "id": "%s-wycheproof-tc%d" % (alg, t["tcId"]),
                        "source": "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], t["comment"]),
                        "sk": b64u(t["private"]["d"], n), "pk": b64u(t["private"]["x"], n),
                        "ct": b64u(t["public"]["x"], n), "ss": hx(t["shared"])})

    for alg, curve, n in (("P-256", "secp256r1", 32), ("P-384", "secp384r1", 48),
                          ("P-521", "secp521r1", 66)):
        fname = "ecdh_%s_webcrypto_test.json" % curve
        tests = [t for g, t in wp_tests(fname) if t["result"] == "valid"]
        for t in first_distinct(tests, 6, key=lambda t: t["comment"][:30]):
            pub, prv = t["public"], t["private"]
            check(pub["crv"] == alg and prv["crv"] == alg, "curve mismatch")
            ss = hx(t["shared"])
            check(len(ss) // 2 == n, "ECDH shared secret length")
            vec.append({"alg": alg, "id": "%s-ecdh-wycheproof-tc%d" % (alg, t["tcId"]),
                        "source": "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], t["comment"]),
                        "sk": b64u(prv["d"], n),
                        "pk": "04" + b64u(prv["x"], n) + b64u(prv["y"], n),
                        "ct": "04" + b64u(pub["x"], n) + b64u(pub["y"], n),
                        "ss": ss})

    # ML-KEM: ACVP encapsulation (dk, ek, c, k, m) and valid decapsulation
    acvp = load_json("acvp", "ML-KEM-encapDecap-FIPS203.json")
    for ps in ("ML-KEM-768", "ML-KEM-1024"):
        for g in acvp["testGroups"]:
            if g["parameterSet"] != ps:
                continue
            if g["function"] == "encapsulation":
                for t in g["tests"][:4]:
                    vec.append({"alg": ps, "id": "%s-acvp-encap-tc%d" % (ps, t["tcId"]),
                                "source": "NIST ACVP-Server ML-KEM-encapDecap-FIPS203 tcId %d (encapsulation AFT)" % t["tcId"],
                                "sk": hx(t["dk"]), "pk": hx(t["ek"]), "ct": hx(t["c"]),
                                "ss": hx(t["k"]), "eseed": hx(t["m"])})
            elif g["function"] == "decapsulation":
                for t in [t for t in g["tests"] if t["testPassed"]][:2]:
                    vec.append({"alg": ps, "id": "%s-acvp-decap-tc%d" % (ps, t["tcId"]),
                                "source": "NIST ACVP-Server ML-KEM-encapDecap-FIPS203 tcId %d (decapsulation VAL, %s)" % (t["tcId"], t["reason"]),
                                "sk": hx(t["dk"]), "pk": hx(t["ek"]), "ct": hx(t["c"]),
                                "ss": hx(t["k"])})
        # Wycheproof: seed (d||z), ek, c, K. Includes implicit-rejection cases.
        fname = "mlkem_%s_test.json" % ps.split("-")[-1]
        picks = []
        all_t = list(wp_tests(fname))
        picks += [t for g, t in all_t if g["source"]["name"] == "FIPS 203" and t["result"] == "valid"][:3]
        picks += [t for g, t in all_t if "Strcmp" in t["flags"] and t["result"] == "valid"][:1]
        picks += [t for g, t in all_t if "MalleableCiphertext" in t["flags"] and t["result"] == "valid"][:1]
        for t in picks:
            g = next(g for g, tt in all_t if tt is t)
            check(g["parameterSet"] == ps, "ML-KEM param mismatch")
            cmt = t.get("comment") or ",".join(t["flags"]) or g["source"]["name"]
            vec.append({"alg": ps, "id": "%s-wycheproof-tc%d" % (ps, t["tcId"]),
                        "source": "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], cmt[:80]),
                        "seed": hx(t["seed"]), "pk": hx(t["ek"]), "ct": hx(t["c"]), "ss": hx(t["K"])})

    # Hybrids: draft-irtf-cfrg-concrete-hybrid-kems-04 Appendix B (repo JSON at the -04 tag),
    # cross-checked against the hex in the draft text itself.
    hyb = load_json("hyb", "test-vectors.json")
    draft = text_lines(load_text("rfc", "draft-irtf-cfrg-concrete-hybrid-kems-04.txt"))
    names = (("mlkem768_p256", "MLKEM768-P256", "B.1"),
             ("mlkem768_x25519", "MLKEM768-X25519", "B.2"),
             ("mlkem1024_p384", "MLKEM1024-P384", "B.3"))
    for i, (key, alg, sec) in enumerate(names):
        end = r"^B\.%d\.  " % (i + 2) if i < 2 else r"^Acknowledgments$"
        body = section(draft, r"^%s\.  %s$" % (re.escape(sec), re.escape(alg)), end)
        txt_vecs, cur, field = [], None, None
        for l in body:
            m = re.match(r"^   ([a-z_]+) = ([0-9a-f]+)$", l)
            if m:
                field = m.group(1)
                if field == "seed":
                    cur = {}
                    txt_vecs.append(cur)
                cur[field] = m.group(2)
                continue
            m = re.match(r"^\s+([0-9a-f]+)$", l)
            if m and field:
                cur[field] += m.group(1)
            elif l.strip():
                field = None
        check(len(txt_vecs) == len(hyb[key]), "hybrid vector count mismatch for " + alg)
        for j, (tv, jv) in enumerate(zip(txt_vecs, hyb[key])):
            check(tv == {k: v.lower() for k, v in jv.items()}, "hybrid draft text != JSON for %s #%d" % (alg, j))
            vec.append({"alg": alg, "id": "%s-draft04-%d" % (alg, j),
                        "source": "draft-irtf-cfrg-concrete-hybrid-kems-04 Appendix %s vector %d" % (sec, j),
                        "seed": hx(jv["seed"]), "pk": hx(jv["encapsulation_key"]),
                        "ct": hx(jv["ciphertext"]), "ss": hx(jv["shared_secret"]),
                        "eseed": hx(jv["randomness"])})
    return vec


# ------------------------------------------------------------------------ SIG

def sig_vectors():
    vec = []
    rfc8032 = text_lines(load_text("rfc", "rfc8032.txt"))
    wp_ed = {}
    for alg, sec, nxt, fname in (
            ("Ed25519", r"^7\.1\.  Test Vectors for Ed25519$", r"^7\.2\.  ", "ed25519_test.json"),
            ("Ed448", r"^7\.4\.  Test Vectors for Ed448$", r"^7\.5\.  ", "ed448_test.json")):
        wp = {(g["publicKey"]["pk"], t["msg"], t["sig"]): t for g, t in wp_tests(fname)}
        wp_ed[alg] = wp
        for b in rfc8032_blocks(section(rfc8032, sec, nxt)):
            check(b["ALGORITHM"] == alg, "RFC 8032 algorithm mismatch in " + b["name"])
            if "CONTEXT" in b:
                continue  # SPEC: pure EdDSA with empty context only
            name = re.sub(r"[^A-Za-z0-9]+", "-", b["name"]).strip("-").lower()
            v = {"alg": alg, "id": "%s-rfc8032-%s" % (alg, name),
                 "source": "RFC 8032 Section %s (%s)" % ("7.1" if alg == "Ed25519" else "7.4", b["name"]),
                 "pk": hx(b["PUBLIC KEY"]), "msg": hx(b.get("MESSAGE", "")),
                 "sig": hx(b["SIGNATURE"]), "result": "valid", "sk": hx(b["SECRET KEY"])}
            vec.append(v)
        # a few invalid signatures (correct length only)
        siglen = 64 if alg == "Ed25519" else 114
        # Cases every RFC 8032 verifier must reject (no "accepted only by verifiers that ..." ones)
        wanted = ("special values for r and s", "all bits flipped in R",
                  "the encoded s was replaced by s + 2^25" if alg == "Ed25519" else "the encoded s was replaced by s + 2^446",
                  "Signature with S just above the bound" if alg == "Ed25519" else "RFC 8032: 1 octet with context")
        bad = [t for g, t in wp_tests(fname) if t["result"] == "invalid" and len(t["sig"]) == 2 * siglen
               and t["comment"].startswith(wanted)]
        for t in first_distinct(bad, 4, key=lambda t: next(w for w in wanted if t["comment"].startswith(w))):
            g = next(g for g, tt in wp_tests(fname) if tt["tcId"] == t["tcId"])
            vec.append({"alg": alg, "id": "%s-wycheproof-tc%d" % (alg, t["tcId"]),
                        "source": "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], t["comment"] or ",".join(t["flags"])),
                        "pk": hx(g["publicKey"]["pk"]), "msg": hx(t["msg"]), "sig": hx(t["sig"]),
                        "result": "invalid"})
    # Cross-check: RFC 8032 vectors that Wycheproof also carries must agree.
    for v in vec:
        if "-rfc8032-" in v["id"]:
            t = wp_ed[v["alg"]].get((v["pk"], v["msg"], v["sig"]))
            if t is not None:
                check(t["result"] == "valid", "Wycheproof disagrees with RFC 8032 on " + v["id"])

    for alg, fname, n in (("P-256", "ecdsa_secp256r1_sha256_p1363_test.json", 32),
                          ("P-384", "ecdsa_secp384r1_sha384_p1363_test.json", 48),
                          ("P-521", "ecdsa_secp521r1_sha512_p1363_test.json", 66)):
        allt = list(wp_tests(fname))
        good = [(g, t) for g, t in allt if t["result"] == "valid"]
        bad = [(g, t) for g, t in allt if t["result"] == "invalid" and len(t["sig"]) == 4 * n]
        picks = first_distinct(good, 4, key=lambda gt: gt[1]["comment"][:12])
        picks += first_distinct(bad, 4, key=lambda gt: tuple(gt[1]["flags"]))
        for g, t in picks:
            pk = hx(g["publicKey"]["uncompressed"])
            check(len(pk) == 2 * (1 + 2 * n) and pk.startswith("04"), "ECDSA pk format")
            vec.append({"alg": alg, "id": "%s-ecdsa-wycheproof-tc%d" % (alg, t["tcId"]),
                        "source": "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], t["comment"]),
                        "pk": pk, "msg": hx(t["msg"]), "sig": hx(t["sig"]), "result": t["result"]})

    sg = load_json("acvp", "ML-DSA-sigGen-FIPS204.json")
    sv = load_json("acvp", "ML-DSA-sigVer-FIPS204.json")
    for ps in ("ML-DSA-44", "ML-DSA-65", "ML-DSA-87"):
        num = ps.split("-")[-1]
        # Wycheproof sign (seed): deterministic unless 'rnd' given
        fname = "mldsa_%s_sign_seed_test.json" % num
        allt = [(g, t) for g, t in wp_tests(fname)
                if t["result"] == "valid" and "ctx" not in t and "msg" in t
                and "Internal" not in t["flags"]]
        want = ["baseline", "signing exercises all rejection paths", "z_max below the limit",
                "h_ones above the limit", "randomized valid signature"]
        for w in want:
            gt = next(((g, t) for g, t in allt if t["comment"] == w), None)
            check(gt is not None, "missing Wycheproof ML-DSA test %r" % w)
            g, t = gt
            vec.append({"alg": ps, "id": "%s-wycheproof-sign-tc%d" % (ps, t["tcId"]),
                        "source": "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], t["comment"]),
                        "pk": hx(g["publicKey"]), "msg": hx(t["msg"]), "sig": hx(t["sig"]),
                        "result": "valid", "seed": hx(g["privateSeed"]),
                        "deterministic": "rnd" not in t})
        # ACVP sigGen, external interface, pure, empty context
        for g in sg["testGroups"]:
            if (g["parameterSet"], g["signatureInterface"], g["preHash"]) != (ps, "external", "pure"):
                continue
            for t in [t for t in g["tests"] if t.get("context") == ""][:1]:
                det = bool(g["deterministic"])
                vec.append({"alg": ps, "id": "%s-acvp-siggen-tc%d" % (ps, t["tcId"]),
                            "source": "NIST ACVP-Server ML-DSA-sigGen-FIPS204 tcId %d (external, pure, %s)" % (t["tcId"], "deterministic" if det else "hedged"),
                            "pk": hx(t["pk"]), "msg": hx(t["message"]), "sig": hx(t["signature"]),
                            "result": "valid", "sk": hx(t["sk"]), "deterministic": det})
        for g in sv["testGroups"]:
            if (g["parameterSet"], g["signatureInterface"], g["preHash"]) != (ps, "external", "pure"):
                continue
            for t in [t for t in g["tests"] if t.get("context") == ""][:2]:
                vec.append({"alg": ps, "id": "%s-acvp-sigver-tc%d" % (ps, t["tcId"]),
                            "source": "NIST ACVP-Server ML-DSA-sigVer-FIPS204 tcId %d (%s)" % (t["tcId"], t["reason"]),
                            "pk": hx(t["pk"]), "msg": hx(t["message"]), "sig": hx(t["signature"]),
                            "result": "valid" if t["testPassed"] else "invalid", "deterministic": False})
        # Wycheproof verify: invalid signatures of correct length
        fname = "mldsa_%s_verify_test.json" % num
        siglen = {"44": 2420, "65": 3309, "87": 4627}[num]
        bad = [(g, t) for g, t in wp_tests(fname) if t["result"] == "invalid" and "ctx" not in t
               and len(t["sig"]) == 2 * siglen and len(g["publicKey"]) == 2 * {"44": 1312, "65": 1952, "87": 2592}[num]]
        for g, t in first_distinct(bad, 3, key=lambda gt: tuple(gt[1]["flags"])):
            vec.append({"alg": ps, "id": "%s-wycheproof-verify-tc%d" % (ps, t["tcId"]),
                        "source": "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], t["comment"]),
                        "pk": hx(g["publicKey"]), "msg": hx(t["msg"]), "sig": hx(t["sig"]),
                        "result": "invalid", "deterministic": False})
    return vec


# ----------------------------------------------------------------------- AEAD

def aead_vectors():
    vec = []

    def add(alg, id_, src, key, nonce, aad, pt, ct, tag, result):
        vec.append({"alg": alg, "id": id_, "source": src, "key": hx(key), "nonce": hx(nonce),
                    "aad": hx(aad), "pt": hx(pt), "ct": hx(ct), "tag": hx(tag), "result": result})

    # AES-GCM: Wycheproof + ACVP
    fname = "aes_gcm_test.json"
    for alg, ks in (("AES-128-GCM", 128), ("AES-256-GCM", 256)):
        tests = [t for g, t in wp_tests(fname) if g["keySize"] == ks and g["ivSize"] == 96 and g["tagSize"] == 128]
        picks = [t for t in tests if t["result"] == "valid" and "Ktv" in t["flags"]][:3]
        picks += [t for t in tests if t["result"] == "valid" and "Pseudorandom" in t["flags"] and len(t["msg"]) >= 64][:1]
        picks += first_distinct([t for t in tests if t["result"] == "invalid" and t["msg"]], 2,
                                key=lambda t: len(t["msg"]))
        for t in picks:
            add(alg, "%s-wycheproof-tc%d" % (alg, t["tcId"]),
                "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], t["comment"] or ",".join(t["flags"])),
                t["key"], t["iv"], t["aad"], t["msg"], t["ct"], t["tag"], t["result"])
        enc = [r for r in cavp_rsp("gcmtestvectors.zip", "gcmEncryptExtIV%d.rsp" % ks)
               if (r["_params"]["IVlen"], r["_params"]["Taglen"]) == ("96", "128")]
        dec = [r for r in cavp_rsp("gcmtestvectors.zip", "gcmDecrypt%d.rsp" % ks)
               if (r["_params"]["IVlen"], r["_params"]["Taglen"]) == ("96", "128")]
        picks = []
        for ptl, aadl in (("0", "128"), ("128", "0"), ("408", "160"), ("256", "720")):
            r = next((r for r in enc if (r["_params"]["PTlen"], r["_params"]["AADlen"]) == (ptl, aadl)), None)
            check(r is not None, "CAVP GCM group missing %s/%s" % (ptl, aadl))
            picks.append(("gcmEncryptExtIV%d.rsp" % ks, r, "valid"))
        r = next(r for r in dec if "FAIL" not in r and r["_params"]["PTlen"] == "408")
        picks.append(("gcmDecrypt%d.rsp" % ks, r, "valid"))
        for r in [r for r in dec if "FAIL" in r and r["_params"]["PTlen"] in ("128", "408")][:2]:
            picks.append(("gcmDecrypt%d.rsp" % ks, r, "invalid"))
        for fn, r, res in picks:
            pr = r["_params"]
            check(len(r["Tag"]) == 32 and len(r["IV"]) == 24, "CAVP GCM sizes")
            ident = "PTlen=%s,AADlen=%s,Count=%s" % (pr["PTlen"], pr["AADlen"], r["Count"])
            add(alg, "%s-cavp-%s-%s" % (alg, fn.split(".")[0], ident.replace("=", "").replace(",", "-")),
                "NIST CAVP gcmtestvectors.zip %s [%s]%s" % (fn, ident, " FAIL" if res == "invalid" else ""),
                r["Key"], r["IV"], r["AAD"], r.get("PT", ""), r["CT"], r["Tag"], res)

    # ChaCha20-Poly1305: RFC 8439 2.8.2 and A.5, plus Wycheproof
    rfc = text_lines(load_text("rfc", "rfc8439.txt"))
    s = hexdump_sections(section(rfc, r"^2\.8\.2\.  Example and Test Vector", r"^3\.  Implementation Advice$"))
    v282 = dict(key=s["Key:"], nonce=s["32-bit fixed-common part:"] + s["IV:"], aad=s["AAD:"],
                pt=s["Plaintext:"], ct=s["Ciphertext:"], tag=s["Tag:"])
    check(len(v282["tag"]) == 32 and len(v282["nonce"]) == 24, "RFC 8439 2.8.2 parse")
    s = hexdump_sections(section(rfc, r"^A\.5\.  ChaCha20-Poly1305 AEAD Decryption$", r"^Appendix B\."))
    va5 = dict(key=s["The ChaCha20 Key"], nonce=s["The nonce:"], aad=s["The AAD:"],
               pt=s["Plaintext::"], ct=s["Ciphertext:"], tag=s["Received Tag:"])
    check(s["Calculated Tag:"] == va5["tag"], "RFC 8439 A.5 tag mismatch")
    fname = "chacha20_poly1305_test.json"
    wp = list(wp_tests(fname))
    rfc_t = next(t for g, t in wp if t["comment"] == "RFC 7539")
    check((rfc_t["key"], rfc_t["iv"], rfc_t["aad"], rfc_t["msg"], rfc_t["ct"], rfc_t["tag"]) ==
          (v282["key"], v282["nonce"], v282["aad"], v282["pt"], v282["ct"], v282["tag"]),
          "RFC 8439 2.8.2 disagrees with Wycheproof tcId %d" % rfc_t["tcId"])
    add("ChaCha20-Poly1305", "ChaCha20-Poly1305-rfc8439-2.8.2", "RFC 8439 Section 2.8.2", result="valid", **v282)
    add("ChaCha20-Poly1305", "ChaCha20-Poly1305-rfc8439-A.5", "RFC 8439 Appendix A.5", result="valid", **va5)
    tests = [t for g, t in wp if g["ivSize"] == 96 and g["keySize"] == 256 and g["tagSize"] == 128]
    picks = first_distinct([t for t in tests if t["result"] == "valid" and len(t["msg"]) >= 2 * 16
                            and t["comment"] != "RFC 7539"], 3, key=lambda t: len(t["msg"]) // 64)
    picks += first_distinct([t for t in tests if t["result"] == "invalid" and "ModifiedTag" in t["flags"]], 3,
                            key=lambda t: len(t["msg"]))
    for t in picks:
        add("ChaCha20-Poly1305", "ChaCha20-Poly1305-wycheproof-tc%d" % t["tcId"],
            "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], t["comment"] or ",".join(t["flags"])),
            t["key"], t["iv"], t["aad"], t["msg"], t["ct"], t["tag"], t["result"])

    # AEGIS family: draft-irtf-cfrg-aegis-aead-18 Appendix A (tag128 only)
    draft = text_lines(load_text("rfc", "draft-irtf-cfrg-aegis-aead-18.txt"))
    body = section(draft, r"^Appendix A\.  Test Vectors$", r"^A\.8\.  AEGISMAC Test Vectors$")
    secmap = {"2": "AEGIS-128L", "3": "AEGIS-256", "4": "AEGIS-128X2", "5": "AEGIS-128X4",
              "6": "AEGIS-256X2", "7": "AEGIS-256X4"}
    cur, field, tvs = None, None, []
    for l in body:
        m = re.match(r"^A\.(\d)\.(\d+)\.\s+(.*)$", l)
        if m or re.match(r"^A\.\d\.\s", l):
            cur, field = None, None
            if m and m.group(3).startswith("Test Vector"):
                cur = {"alg": secmap[m.group(1)], "sec": "A.%s.%s" % (m.group(1), m.group(2)),
                       "name": m.group(3), "invalid": False}
                tvs.append(cur)
            continue
        if cur is None:
            continue
        if "MUST return a" in l and "verification failed" in l:
            cur["invalid"] = True
        m = re.match(r"^   (key|nonce|ad|msg|ct|tag128|tag256)\s*:\s*([0-9a-f]*)$", l)
        if m:
            field = m.group(1)
            cur[field] = m.group(2)
            continue
        m = re.match(r"^\s{6,}([0-9a-f]+)$", l)
        if m and field:
            cur[field] += m.group(1)
        elif l.strip():
            field = None
    for tv in tvs:
        k = 16 if tv["alg"].startswith("AEGIS-128") else 32
        check(len(tv["key"]) == 2 * k and len(tv["nonce"]) == 2 * k and len(tv["tag128"]) == 32,
              "AEGIS parse error in " + tv["sec"])
        if not tv["invalid"]:
            check(len(tv["msg"]) == len(tv["ct"]), "AEGIS msg/ct length in " + tv["sec"])
        else:
            check("msg" not in tv, "AEGIS invalid vector unexpectedly has msg " + tv["sec"])
        add(tv["alg"], "%s-draft18-%s" % (tv["alg"], tv["sec"]),
            "draft-irtf-cfrg-aegis-aead-18 Appendix %s (%s)" % (tv["sec"], tv["name"]),
            tv["key"], tv["nonce"], tv["ad"], tv.get("msg", ""), tv["ct"], tv["tag128"],
            "invalid" if tv["invalid"] else "valid")
    # Wycheproof AEGIS-128L / AEGIS-256: a couple of longer messages + a modified tag
    for alg, fname in (("AEGIS-128L", "aegis128L_test.json"), ("AEGIS-256", "aegis256_test.json")):
        tests = [t for g, t in wp_tests(fname) if g["tagSize"] == 128 and "OldVersion" not in t["flags"]]
        picks = first_distinct([t for t in tests if t["result"] == "valid" and len(t["msg"]) >= 2 * 64],
                               2, key=lambda t: len(t["msg"]) // 128)
        picks += [t for t in tests if t["result"] == "invalid" and "ModifiedTag" in t["flags"]][:1]
        for t in picks:
            add(alg, "%s-wycheproof-tc%d" % (alg, t["tcId"]),
                "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], t["comment"] or ",".join(t["flags"])),
                t["key"], t["iv"], t["aad"], t["msg"], t["ct"], t["tag"], t["result"])
    return vec


# ----------------------------------------------------------------------- hash

def acvp_bytes(t):
    bits = t["len"]
    check(bits % 8 == 0, "non byte-aligned")
    return hx(t["msg"])[: bits // 4] if bits else ""


def hash_vectors():
    vec = []
    files = (("SHA3-256", "SHA3-256-2.0"), ("SHA3-384", "SHA3-384-2.0"), ("SHA3-512", "SHA3-512-2.0"))
    targets = (0, 3, 55, 64, 111, 136, 200, 500)
    for alg, num in (("SHA-256", "256"), ("SHA-384", "384"), ("SHA-512", "512")):
        short = cavp_rsp("shabytetestvectors.zip", "shabytetestvectors/SHA%sShortMsg.rsp" % num)
        for n in (0, 3, 55, 56, 64, 111, 112, 128):
            r = next((r for r in short if int(r["Len"]) == 8 * n), None)
            if r is None:
                continue
            vec.append({"alg": alg, "id": "%s-cavp-short-len%d" % (alg, n),
                        "source": "NIST CAVP shabytetestvectors.zip SHA%sShortMsg.rsp [Len = %d]" % (num, 8 * n),
                        "msg": hx(r["Msg"])[: 2 * n], "md": hx(r["MD"])})
        r = cavp_rsp("shabytetestvectors.zip", "shabytetestvectors/SHA%sLongMsg.rsp" % num)[0]
        vec.append({"alg": alg, "id": "%s-cavp-long-len%d" % (alg, int(r["Len"]) // 8),
                    "source": "NIST CAVP shabytetestvectors.zip SHA%sLongMsg.rsp [Len = %s]" % (num, r["Len"]),
                    "msg": hx(r["Msg"]), "md": hx(r["MD"])})
    for alg, fn in files:
        if alg.startswith("SHA-"):
            continue
        d = load_json("acvp", fn + ".json")
        aft = [t for g in d["testGroups"] if g["testType"] == "AFT" for t in g["tests"] if t["len"] % 8 == 0]
        chosen = []
        for n in targets:
            t = min(aft, key=lambda t: (abs(t["len"] // 8 - n), t["tcId"]))
            if t not in chosen:
                chosen.append(t)
        for t in chosen:
            vec.append({"alg": alg, "id": "%s-acvp-tc%d" % (alg, t["tcId"]),
                        "source": "NIST ACVP-Server %s tcId %d (AFT, %d-byte msg)" % (fn, t["tcId"], t["len"] // 8),
                        "msg": acvp_bytes(t), "md": hx(t["md"])})
    return vec


# ------------------------------------------------------------------------ KDF

def kdf_vectors():
    vec = []
    rfc = text_lines(load_text("rfc", "rfc5869.txt"))
    for c in rfc5869_cases(section(rfc, r"^Appendix A\.  Test Vectors$", r"^Authors' Addresses$")):
        if c["Hash"] != "SHA-256":
            continue
        okm = hx(c["OKM"])
        check(int(c["L"]) == len(okm) // 2, "RFC 5869 L mismatch")
        vec.append({"alg": "HKDF-SHA256", "id": "HKDF-SHA256-rfc5869-case%d" % c["case"],
                    "source": "RFC 5869 Appendix A.%d (Test Case %d)" % (c["case"], c["case"]),
                    "ikm": hx(c["IKM"]), "salt": hx(c["salt"]), "info": hx(c["info"]),
                    "len": len(okm) // 2, "okm": okm})
    for alg, fname, n in (("HKDF-SHA256", "hkdf_sha256_test.json", 3), ("HKDF-SHA384", "hkdf_sha384_test.json", 7)):
        rfc_keys = {(v["ikm"], v["salt"], v["info"]) for v in vec}
        tests = [t for g, t in wp_tests(fname) if t["result"] == "valid" and t["size"] <= 128
                 and (t["ikm"], t["salt"], t["info"]) not in rfc_keys]
        picks = first_distinct(tests, n, key=lambda t: (tuple(t["flags"]), t["salt"] == "", t["info"] == "", t["size"] > 64))
        for t in picks:
            check(len(t["okm"]) == 2 * t["size"], "HKDF size")
            vec.append({"alg": alg, "id": "%s-wycheproof-tc%d" % (alg, t["tcId"]),
                        "source": "Wycheproof %s tcId %d (%s)" % (fname, t["tcId"], ",".join(t["flags"])),
                        "ikm": hx(t["ikm"]), "salt": hx(t["salt"]), "info": hx(t["info"]),
                        "len": t["size"], "okm": hx(t["okm"])})
    for alg, fn in (("SHAKE128", "SHAKE-128-1.0"), ("SHAKE256", "SHAKE-256-1.0")):
        d = load_json("acvp", fn + ".json")
        aft = [t for g in d["testGroups"] if g["testType"] == "AFT" for t in g["tests"]
               if t["len"] % 8 == 0 and t["outLen"] % 8 == 0]
        vot = [t for g in d["testGroups"] if g["testType"] == "VOT" for t in g["tests"]
               if t["len"] % 8 == 0 and t["outLen"] % 8 == 0]
        chosen = []
        for n in (0, 32, 136, 200):
            t = min(aft, key=lambda t: (abs(t["len"] // 8 - n), t["tcId"]))
            if t not in chosen:
                chosen.append(t)
        for n in (32, 100, 256, 512):
            t = min(vot, key=lambda t: (abs(t["outLen"] // 8 - n), t["tcId"]))
            if t not in chosen:
                chosen.append(t)
        for t in chosen:
            out = hx(t["md"])
            check(len(out) == t["outLen"] // 4, "SHAKE outLen")
            vec.append({"alg": alg, "id": "%s-acvp-tc%d" % (alg, t["tcId"]),
                        "source": "NIST ACVP-Server %s tcId %d (%s, %d-byte msg, %d-byte out)" % (
                            fn, t["tcId"], "AFT" if t in aft else "VOT", t["len"] // 8, t["outLen"] // 8),
                        "msg": acvp_bytes(t), "len": t["outLen"] // 8, "out": out})
    return vec


def main():
    global SRC
    if len(sys.argv) != 3:
        die(__doc__)
    SRC, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    write_vectors(os.path.join(out, "hash.json"), hash_vectors())
    write_vectors(os.path.join(out, "kdf.json"), kdf_vectors())
    write_vectors(os.path.join(out, "aead.json"), aead_vectors())
    write_vectors(os.path.join(out, "sig.json"), sig_vectors())
    write_vectors(os.path.join(out, "kem.json"), kem_vectors())


if __name__ == "__main__":
    main()
