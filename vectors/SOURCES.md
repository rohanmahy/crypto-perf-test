# Test vector sources

Every vector in `kem.json`, `sig.json`, `aead.json`, `hash.json`, and `kdf.json` is copied from a
published source. None were generated locally. Each vector's `source` field names the file and test
case (or RFC/draft section) it came from. Hex is lowercased and keys are re-encoded where needed (see
"Conversions" below). The values themselves are unchanged.

## Reproducing

```sh
vectors/scripts/fetch.sh /tmp/cptv-src             # downloads into a scratch dir (pinned revisions)
python3 -I vectors/scripts/convert.py /tmp/cptv-src vectors
python3 -I vectors/validate.py
```

`fetch.sh` only downloads. `convert.py` only parses JSON, plain text, and the CAVP `.rsp` files
(read from inside the zips with `zipfile`, never extracted). Nothing downloaded is executed. Both
scripts and `validate.py` are stdlib-only.

Pinned upstream revisions (fetched 2026-12-07):

| Source | Revision | URL |
|---|---|---|
| C2SP/Wycheproof `testvectors_v1/` | `c0cfeee0654850a5f407628a00381e6e685227cd` | https://github.com/C2SP/wycheproof/tree/c0cfeee0654850a5f407628a00381e6e685227cd/testvectors_v1 |
| NIST ACVP-Server `gen-val/json-files/*/internalProjection.json` | `c719d09ba78c58c8a2083f0967c23fafb2e088bc` | https://github.com/usnistgov/ACVP-Server/tree/c719d09ba78c58c8a2083f0967c23fafb2e088bc/gen-val/json-files |
| NIST CAVP GCM | `gcmtestvectors.zip` | https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/mac/gcmtestvectors.zip |
| NIST CAVP SHA (byte-oriented) | `shabytetestvectors.zip` | https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/shs/shabytetestvectors.zip |
| RFC 5869, 7748, 8032, 8439 | text | https://www.rfc-editor.org/rfc/rfcNNNN.txt |
| draft-irtf-cfrg-aegis-aead-18 (latest) | text | https://www.ietf.org/archive/id/draft-irtf-cfrg-aegis-aead-18.txt |
| draft-irtf-cfrg-concrete-hybrid-kems-04 | text + repo tag `draft-irtf-cfrg-concrete-hybrid-kems-04` | https://www.ietf.org/archive/id/draft-irtf-cfrg-concrete-hybrid-kems-04.txt, https://github.com/cfrg/draft-irtf-cfrg-concrete-hybrid-kems/blob/draft-irtf-cfrg-concrete-hybrid-kems-04/test-vectors.json |

## Per algorithm

### kem.json

| alg | count | sources |
|---|---|---|
| X25519 | 7 | RFC 7748 §6.1 (Alice and Bob sides, 2); Wycheproof `x25519_jwk_test.json` (5 `valid`: normal + edge cases) |
| X448 | 7 | RFC 7748 §6.2 (2); Wycheproof `x448_jwk_test.json` (5) |
| P-256 / P-384 / P-521 | 6 each | Wycheproof `ecdh_secp{256,384,521}r1_webcrypto_test.json` (`valid` only: normal case, shared-secret and ephemeral-key edge cases) |
| ML-KEM-768 / ML-KEM-1024 | 11 each | ACVP `ML-KEM-encapDecap-FIPS203`: 4 encapsulation AFT (`sk`=dk, `pk`=ek, `ct`, `ss`, `eseed`=m) + 2 decapsulation VAL with `testPassed: true`; Wycheproof `mlkem_{768,1024}_test.json`: 3 "FIPS 203" vectors + 1 CCTV strcmp + 1 implicit-rejection (modified ciphertext) vector (`seed`=d‖z, `pk`, `ct`, `ss`) |
| MLKEM768-P256 / MLKEM768-X25519 / MLKEM1024-P384 | 10 each | draft-irtf-cfrg-concrete-hybrid-kems-04 Appendix B.1/B.2/B.3 (all vectors) |

### sig.json

| alg | count | sources |
|---|---|---|
| Ed25519 | 9 (4 invalid) | RFC 8032 §7.1 TEST 1, 2, 3, 1024, SHA(abc) (with `sk`); Wycheproof `ed25519_test.json` tcId 10, 62, 67, 85 (special r/s values, all bits of R flipped, s + 2^253, S just above L) |
| Ed448 | 12 (4 invalid) | RFC 8032 §7.4, all pure Ed448 vectors except "1 octet (with context)" (the SPEC uses an empty context); Wycheproof `ed448_test.json` tcId 10, 69, 74, 80 (the last is RFC 8032's with-context signature, which must fail when verified with an empty context) |
| P-256 / P-384 / P-521 | 8 each (4 invalid) | Wycheproof `ecdsa_secp256r1_sha256_p1363_test.json`, `ecdsa_secp384r1_sha384_p1363_test.json`, `ecdsa_secp521r1_sha512_p1363_test.json` (verify-only, no `sk`) |
| ML-DSA-44 | 12 (5 invalid) | Wycheproof `mldsa_44_sign_seed_test.json` (5 with `seed`: 4 deterministic, 1 randomized); ACVP `ML-DSA-sigGen-FIPS204` (1 deterministic + 1 hedged, with `sk`); ACVP `ML-DSA-sigVer-FIPS204` (2); Wycheproof `mldsa_44_verify_test.json` (3 invalid) |
| ML-DSA-65 / ML-DSA-87 | 11 each (4 invalid) | Same sources as ML-DSA-44, with 1 sigVer case each |

### aead.json

| alg | count | sources |
|---|---|---|
| AES-128-GCM | 12 (3 invalid) | Wycheproof `aes_gcm_test.json` (96-bit IV, 128-bit tag); CAVP `gcmEncryptExtIV128.rsp` (4), `gcmDecrypt128.rsp` (1 valid, 2 FAIL) |
| AES-256-GCM | 11 (3 invalid) | Same, 256-bit key files |
| ChaCha20-Poly1305 | 8 (3 invalid) | RFC 8439 §2.8.2 and Appendix A.5; Wycheproof `chacha20_poly1305_test.json` (3 valid, 3 ModifiedTag) |
| AEGIS-128L / AEGIS-256 | 12 each (5 invalid) | draft-irtf-cfrg-aegis-aead-18 A.2/A.3 test vectors 1–9 (4 "verification failed" cases); Wycheproof `aegis128L_test.json` / `aegis256_test.json` (2 longer valid messages, 1 ModifiedTag) |
| AEGIS-128X2 / -128X4 / -256X2 / -256X4 | 2 each | draft-irtf-cfrg-aegis-aead-18 A.4–A.7 test vectors 1–2 |

### hash.json

| alg | count | sources |
|---|---|---|
| SHA-256 / SHA-384 / SHA-512 | 6 / 9 / 9 | CAVP `SHA{256,384,512}ShortMsg.rsp` (0, 3, 55, 56, 64, 111, 112, 128 bytes where present) + the first `LongMsg.rsp` entry |
| SHA3-256 / SHA3-384 / SHA3-512 | 6 / 6 / 7 | ACVP `SHA3-{256,384,512}-2.0` AFT, byte-aligned messages from 0 to 681 bytes |

### kdf.json

| alg | count | sources |
|---|---|---|
| HKDF-SHA256 | 6 | RFC 5869 A.1–A.3; Wycheproof `hkdf_sha256_test.json` (3 more, not duplicates of the RFC cases) |
| HKDF-SHA384 | 7 | Wycheproof `hkdf_sha384_test.json` (empty/non-empty salt and info, L ≤ 128) |
| SHAKE128 / SHAKE256 | 8 / 7 | ACVP `SHAKE-128-1.0` / `SHAKE-256-1.0`: AFT (16-byte / 32-byte output, various message lengths) + VOT (longer outputs up to 512 bytes) |

## Conversions

- **ECDH (P-curves):** these come from the Wycheproof *webcrypto* (JWK) files, not the SPKI DER
  files. The JWK private key includes its own public key (`x`, `y`), which the `pk` field requires;
  the DER and ecpoint files give only the peer key. `pk` and `ct` are built as `04 ‖ x ‖ y` (SEC1
  uncompressed, fixed length), and `sk` is the JWK `d` left-padded to the field size (32/48/66
  bytes). These files contain no compressed points.
- **X25519 / X448:** these come from the Wycheproof JWK files for the same reason (they carry the
  own public key). Only `result: valid` cases are included. Wycheproof's `acceptable` cases (twist
  points, low-order points, non-canonical points) are left out because the KEM schema has no
  `result` field.
- **ECDSA:** the P1363 files already give `r‖s`. `pk` is Wycheproof's `publicKey.uncompressed`.
  Invalid cases are only taken where the signature has the correct fixed length.
- **EdDSA / ML-DSA invalid cases:** only correct-length signatures (and correct-length public keys)
  are included, so every backend can parse them. The EdDSA invalid cases are picked so that every
  RFC 8032-conformant verifier must reject them. Wycheproof's "accepted only by verifiers that…"
  cases (such as R-bit flips and s + L) are excluded.
- **ML-DSA:** only external-interface, pure ML-DSA cases with an empty context string are used (no
  `ctx` in Wycheproof, `context == ""` in ACVP). Wycheproof sign vectors without `rnd` are
  deterministic (rnd = 0^32), per Wycheproof's `doc/mldsa.md`. The one with `rnd` is marked
  `deterministic: false` and is only usable for verification.
- **AEGIS:** only the 16-byte `tag128` from the draft is used. The draft's "MUST return verification
  failed" vectors give no plaintext, so their `pt` is `""`. The same applies to CAVP GCM `FAIL`
  records.
- **ChaCha20-Poly1305:** the RFC 8439 §2.8.2 nonce is the 32-bit fixed part `07000000` followed by
  the 64-bit IV. `convert.py` checks that this vector matches Wycheproof's "RFC 7539" test case
  exactly.
- **Hybrid KEMs:** taken from the draft repo's `test-vectors.json` at tag
  `draft-irtf-cfrg-concrete-hybrid-kems-04`. `convert.py` checks that every value matches the hex in
  the -04 draft text itself. `seed` = `seed` (32 B); `pk` = `encapsulation_key`; `ct` =
  `ciphertext`; `ss` = `shared_secret`; `eseed` = `randomness`, which is the full encapsulation
  randomness: 160 B for MLKEM768-P256, 64 B for MLKEM768-X25519, and 80 B for MLKEM1024-P384. The
  draft's `decapsulation_key` is identical to `seed`, so no `sk` is emitted. The draft's
  `decapsulation_key_pq` and `decapsulation_key_t` are not carried because the SPEC schema has no
  field for them.

## Gaps and caveats

- **AEGIS-128X2, AEGIS-128X4, AEGIS-256X2, AEGIS-256X4:** the AEGIS draft has only 2 vectors for
  each (an empty message, and a 120-byte message with 8-byte AD), all valid. The draft's referenced
  vector repo (cfrg/draft-irtf-cfrg-aegis-aead@d3ef9984 `test-vectors/`) has the same two vectors.
  Wycheproof has no X2/X4 files. So these four algorithms have only 2 vectors each and no invalid
  (tag-tampering) cases.
- **ML-KEM:** no authoritative source gives `seed`, `eseed`, and `ct` for the same vector. ACVP
  encapDecap vectors have `sk`/`pk`/`ct`/`ss` plus `eseed` (m) but no seed. Wycheproof
  (FIPS 203-derived) vectors have `seed` (d‖z) but no m. ACVP keyGen (seed → ek, dk) has no ct/ss,
  so it doesn't fit the schema and is not included. There are no "invalid" ML-KEM vectors because
  decapsulation never fails. The implicit-rejection cases are included as ordinary vectors whose
  `ss` is the rejection key.
- **ML-DSA:** ACVP sigGen gives the expanded `sk` but no seed, and Wycheproof gives `seed` but no
  expanded sk. No vector has both. ACVP keyGen (seed → pk, sk) has no message or signature, so it is
  not included.
- **ECDSA:** Wycheproof's P1363 files are verify-only and give no private keys, so there are no
  `sk` values and no deterministic-signing checks for P-256/384/521.
- **Hybrid KEMs:** the draft has only valid encapsulation vectors (no invalid or decapsulation-only
  cases).
- **HKDF-SHA384:** RFC 5869 has no SHA-384 vectors, so this uses Wycheproof only.
- **AES-GCM:** the ACVP-Server `ACVP-AES-GCM-1.0` internalProjection is only a small AES-128 sample,
  mostly with non-96-bit IVs or short tags. The classic CAVP GCM response files are used instead.
- **SHA-2:** the ACVP-Server SHA2 AFT sets have only messages of 215 bytes or more. The CAVP
  byte-oriented ShortMsg/LongMsg files are used instead.
- **Sample sets:** the ACVP `ML-KEM-encapDecap-FIPS203` and `SHAKE-*` internalProjection files are
  marked `isSample: true`. They are NIST-published expected results for sample sessions, not results
  from a validated implementation.

## What validate.py checks

`validate.py` checks the following:

- The schema: required and optional fields, with no unknown fields.
- Every byte string is lowercase, even-length hex.
- Every id is unique across all files.
- The expected byte lengths for each algorithm.

It also recomputes the following with the stdlib:

- SHA-2/SHA-3 digests and SHAKE outputs (`hashlib`).
- HKDF (`hmac`).
- X25519/X448 (`pk = X(sk, base)`, `ss = X(sk, ct)`), using a pure-integer RFC 7748 ladder.
- P-curve ECDH (`pk = sk·G`, `ss = x(sk·ct)`, points on the curve).
- ECDSA verification: valid vectors must verify, and invalid ones must fail.
- ML-KEM `dk` embeds `ek` and `H(ek) = SHA3-256(ek)`.
- ML-DSA `sk` starts with `pk`'s ρ and has `tr = SHAKE256(pk, 64)`.

It does not compute AEAD outputs, EdDSA, ML-KEM/ML-DSA operations, or the hybrid KEMs.
