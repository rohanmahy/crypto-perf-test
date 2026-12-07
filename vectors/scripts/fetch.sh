#!/bin/sh
# Download the upstream test-vector sources used by convert.py into a scratch
# directory (NOT the repo). Downloaded data is treated as untrusted input:
# nothing downloaded is executed; convert.py only parses it (run with python3 -I).
#
# usage: vectors/scripts/fetch.sh /tmp/some-empty-dir
set -eu
OUT=${1:?usage: fetch.sh OUTDIR}
mkdir -p "$OUT/wp" "$OUT/acvp" "$OUT/rfc" "$OUT/hyb" "$OUT/cavp"

# Pinned upstream revisions (as fetched 2026-12-07)
WYCHEPROOF_REV=c0cfeee0654850a5f407628a00381e6e685227cd   # github.com/C2SP/wycheproof
ACVP_REV=c719d09ba78c58c8a2083f0967c23fafb2e088bc         # github.com/usnistgov/ACVP-Server
HYBRID_REV=draft-irtf-cfrg-concrete-hybrid-kems-04        # git tag in github.com/cfrg/draft-irtf-cfrg-concrete-hybrid-kems

W=https://raw.githubusercontent.com/C2SP/wycheproof/$WYCHEPROOF_REV/testvectors_v1
for f in \
  x25519_jwk_test x448_jwk_test \
  ecdh_secp256r1_webcrypto_test ecdh_secp384r1_webcrypto_test ecdh_secp521r1_webcrypto_test \
  ecdsa_secp256r1_sha256_p1363_test ecdsa_secp384r1_sha384_p1363_test ecdsa_secp521r1_sha512_p1363_test \
  ed25519_test ed448_test \
  mlkem_768_test mlkem_1024_test \
  mldsa_44_sign_seed_test mldsa_65_sign_seed_test mldsa_87_sign_seed_test \
  mldsa_44_verify_test mldsa_65_verify_test mldsa_87_verify_test \
  aes_gcm_test chacha20_poly1305_test aegis128L_test aegis256_test \
  hkdf_sha256_test hkdf_sha384_test
do
  curl -sSfL -o "$OUT/wp/$f.json" "$W/$f.json"
done

A=https://raw.githubusercontent.com/usnistgov/ACVP-Server/$ACVP_REV/gen-val/json-files
for d in \
  ML-KEM-encapDecap-FIPS203 ML-DSA-sigGen-FIPS204 ML-DSA-sigVer-FIPS204 \
  SHA3-256-2.0 SHA3-384-2.0 SHA3-512-2.0 \
  SHAKE-128-1.0 SHAKE-256-1.0
do
  curl -sSfL -o "$OUT/acvp/$d.json" "$A/$d/internalProjection.json"
done

# NIST CAVP (classic) response files; zips are only read by convert.py's zipfile, never extracted
C=https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents
curl -sSfL -o "$OUT/cavp/gcmtestvectors.zip" "$C/mac/gcmtestvectors.zip"
curl -sSfL -o "$OUT/cavp/shabytetestvectors.zip" "$C/shs/shabytetestvectors.zip"

for n in 5869 7748 8032 8439; do
  curl -sSfL -o "$OUT/rfc/rfc$n.txt" "https://www.rfc-editor.org/rfc/rfc$n.txt"
done
curl -sSfL -o "$OUT/rfc/draft-irtf-cfrg-aegis-aead-18.txt" \
  https://www.ietf.org/archive/id/draft-irtf-cfrg-aegis-aead-18.txt
curl -sSfL -o "$OUT/rfc/draft-irtf-cfrg-concrete-hybrid-kems-04.txt" \
  https://www.ietf.org/archive/id/draft-irtf-cfrg-concrete-hybrid-kems-04.txt
curl -sSfL -o "$OUT/hyb/test-vectors.json" \
  https://raw.githubusercontent.com/cfrg/draft-irtf-cfrg-concrete-hybrid-kems/$HYBRID_REV/test-vectors.json
echo "fetched into $OUT"
