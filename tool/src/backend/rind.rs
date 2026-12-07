//! rind backend: the `rind` crate's own `rind::` API (pure Rust, s2n-bignum-derived assembly on
//! aarch64/x86_64).
//!
//! rind has no X448, Ed448, AEGIS or public SHAKE API; the hybrids therefore are N/A (they need
//! SHAKE256 for the draft's seed expansion). rind does have a native X-Wing KEM
//! (= MLKEM768-X25519), but SPEC.md requires hybrids to go through the generic `hybrid.rs`.

use crate::api::*;
use rind::{aead, agreement, digest, ecdsa, ed25519, hkdf, kem, ml_dsa};

pub struct Rind;

const NO_SHAKE: &str = "rind has no public SHAKE/XOF API (SHAKE is internal to its ML-KEM/ML-DSA)";
const NO_HYBRID: &str = "needs SHAKE256 (PRG), which rind does not expose; rind's native X-Wing is not used because SPEC.md requires the generic hybrid construction";
const NO_BATCH: &str = "rind has no batch verification API";

const NA: &[Na] = &[
    na("kem", "X448", "*", "rind has no X448"),
    na("kem", "MLKEM768-P256", "*", NO_HYBRID),
    na("kem", "MLKEM768-X25519", "*", NO_HYBRID),
    na("kem", "MLKEM1024-P384", "*", NO_HYBRID),
    na("sig", "Ed448", "*", "rind has no Ed448"),
    na("sig", "Ed25519", "batch-verify", NO_BATCH),
    na("sig", "P-256", "batch-verify", NO_BATCH),
    na("sig", "P-384", "batch-verify", NO_BATCH),
    na("sig", "P-521", "batch-verify", NO_BATCH),
    na("sig", "ML-DSA-44", "batch-verify", NO_BATCH),
    na("sig", "ML-DSA-65", "batch-verify", NO_BATCH),
    na("sig", "ML-DSA-87", "batch-verify", NO_BATCH),
    na("aead", "AEGIS-128L", "*", "rind has no AEGIS"),
    na("aead", "AEGIS-256", "*", "rind has no AEGIS"),
    na("aead", "AEGIS-128X2", "*", "rind has no AEGIS"),
    na("aead", "AEGIS-128X4", "*", "rind has no AEGIS"),
    na("aead", "AEGIS-256X2", "*", "rind has no AEGIS"),
    na("aead", "AEGIS-256X4", "*", "rind has no AEGIS"),
    na("kdf", "SHAKE128", "*", NO_SHAKE),
    na("kdf", "SHAKE256", "*", NO_SHAKE),
];

fn rf<T>(r: Result<T, rind::Error>, what: &str) -> R<T> {
    r.map_err(|e| Error::Failed(format!("{what}: {e:?}")))
}

impl Backend for Rind {
    fn name(&self) -> &'static str {
        "rind"
    }
    fn library_version(&self, _alg: &str) -> String {
        env!("CPT_VER_RIND").to_string()
    }
    fn details(&self) -> Vec<String> {
        vec![
            format!("crate: rind {} (native rind:: API, default features ml-dsa + slh-dsa)", env!("CPT_VER_RIND")),
            format!("AES hardware: {}", rind::cpu::has_aes_hardware()),
            "rind toggles aarch64 DIT on entry/exit of every secret-handling call (~45-60 ns per call on Apple M1/M4 per its README; not held across the benchmark loop)".into(),
            "RNG: rind's system random source; ECDSA: fresh random nonce; ML-DSA signing: hedged (fresh randomness)".into(),
            "AEAD API is in-place only: seal/open copy the input into the output buffer first".into(),
        ]
    }
    fn unsupported(&self) -> &'static [Na] {
        NA
    }
    fn import_notes(&self) -> &'static [&'static str] {
        &[
            "ML-DSA: no deterministic signing API; expanded-sk import goes through rind's PKCS#8 (RFC 9881 expandedKey) parser",
        ]
    }

    fn kem(&self, alg: &str) -> R<Box<dyn Kem>> {
        Ok(match alg {
            "X25519" => Box::new(Ecdh(&agreement::X25519)),
            "P-256" => Box::new(Ecdh(&agreement::ECDH_P256)),
            "P-384" => Box::new(Ecdh(&agreement::ECDH_P384)),
            "P-521" => Box::new(Ecdh(&agreement::ECDH_P521)),
            "ML-KEM-768" => Box::new(MlKem::<kem::MlKem768>(std::marker::PhantomData)),
            "ML-KEM-1024" => Box::new(MlKem::<kem::MlKem1024>(std::marker::PhantomData)),
            _ => return unsupported(format!("rind: no KEM {alg}")),
        })
    }

    fn sig(&self, alg: &str) -> R<Box<dyn Sig>> {
        Ok(match alg {
            "Ed25519" => Box::new(Ed25519),
            "P-256" => Box::new(Ecdsa {
                sign: &ecdsa::sign::P256_SHA256_FIXED,
                verify: &ecdsa::verify::P256_SHA256_FIXED,
                ecdh: &agreement::ECDH_P256,
            }),
            "P-384" => Box::new(Ecdsa {
                sign: &ecdsa::sign::P384_SHA384_FIXED,
                verify: &ecdsa::verify::P384_SHA384_FIXED,
                ecdh: &agreement::ECDH_P384,
            }),
            "P-521" => Box::new(Ecdsa {
                sign: &ecdsa::sign::P521_SHA512_FIXED,
                verify: &ecdsa::verify::P521_SHA512_FIXED,
                ecdh: &agreement::ECDH_P521,
            }),
            "ML-DSA-44" => Box::new(MlDsa::<ml_dsa::MlDsa44>(std::marker::PhantomData, 0x11)),
            "ML-DSA-65" => Box::new(MlDsa::<ml_dsa::MlDsa65>(std::marker::PhantomData, 0x12)),
            "ML-DSA-87" => Box::new(MlDsa::<ml_dsa::MlDsa87>(std::marker::PhantomData, 0x13)),
            _ => return unsupported(format!("rind: no signature {alg}")),
        })
    }

    fn aead(&self, alg: &str) -> R<Box<dyn Aead>> {
        Ok(Box::new(AeadAlg(match alg {
            "AES-128-GCM" => &aead::AES_128_GCM,
            "AES-256-GCM" => &aead::AES_256_GCM,
            "ChaCha20-Poly1305" => &aead::CHACHA20_POLY1305,
            _ => return unsupported(format!("rind: no AEAD {alg}")),
        })))
    }

    fn hash(&self, alg: &str) -> R<Box<dyn Hash>> {
        Ok(Box::new(HashAlg(match alg {
            "SHA-256" => &digest::SHA256,
            "SHA-384" => &digest::SHA384,
            "SHA-512" => &digest::SHA512,
            "SHA3-256" => &digest::SHA3_256,
            "SHA3-384" => &digest::SHA3_384,
            "SHA3-512" => &digest::SHA3_512,
            _ => return unsupported(format!("rind: no hash {alg}")),
        })))
    }

    fn hkdf(&self, alg: &str) -> R<Box<dyn Hkdf>> {
        Ok(Box::new(HkdfAlg(match alg {
            "HKDF-SHA256" => &hkdf::HKDF_SHA256,
            "HKDF-SHA384" => &hkdf::HKDF_SHA384,
            _ => return unsupported(format!("rind: no KDF {alg}")),
        })))
    }

    fn xof(&self, _alg: &str) -> R<Box<dyn Xof>> {
        unsupported(NO_SHAKE)
    }
}

// ------------------------------------------------------------------ ECDH

struct Ecdh(&'static agreement::Algorithm);
struct EcdhPriv(agreement::PrivateKey);
struct EcdhPub(agreement::PublicKey);

impl Kem for Ecdh {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        // rind's PrivateKey computes and holds its public key at generation.
        Ok(Box::new(EcdhPriv(rf(agreement::PrivateKey::generate(self.0), "keygen")?)))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        Ok(Box::new(EcdhPriv(rf(agreement::PrivateKey::from_scalar(self.0, sk), "scalar rejected")?)))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        Ok(Box::new(EcdhPub(rf(agreement::PublicKey::new(self.0, pk), "public key rejected")?)))
    }
}

impl KemPrivate for EcdhPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.0.public_key().as_ref().to_vec())
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        Ok(rf(self.0.agree(ct), "agree")?.as_ref().to_vec())
    }
}

impl KemPublic for EcdhPub {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        let e = rf(agreement::PrivateKey::generate(self.0.algorithm()), "keygen")?;
        let ss = rf(e.agree(self.0.as_ref()), "agree")?.as_ref().to_vec();
        Ok((e.public_key().as_ref().to_vec(), ss))
    }
}

// ------------------------------------------------------------------ ML-KEM

struct MlKem<A>(std::marker::PhantomData<A>);
struct MlKemPriv<A: kem::Algorithm>(kem::DecapsulationKey<A>);
struct MlKemPub<A: kem::Algorithm>(kem::EncapsulationKey<A>);

impl<A: kem::MlKem + 'static> Kem for MlKem<A> {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        Ok(Box::new(MlKemPriv(rf(kem::DecapsulationKey::<A>::generate(), "keygen")?)))
    }
    fn from_seed(&self, seed: &[u8]) -> R<Box<dyn KemPrivate>> {
        Ok(Box::new(MlKemPriv(rf(kem::DecapsulationKey::<A>::from_seed(seed), "seed rejected")?)))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        Ok(Box::new(MlKemPriv(rf(kem::DecapsulationKey::<A>::new(sk), "expanded dk rejected")?)))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        Ok(Box::new(MlKemPub(rf(kem::EncapsulationKey::<A>::new(pk), "ek rejected")?)))
    }
}

impl<A: kem::MlKem> KemPrivate for MlKemPriv<A> {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.0.public_key().as_ref().to_vec())
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        let c = rf(kem::Ciphertext::<A>::new(ct), "ciphertext length")?;
        Ok(self.0.decapsulate(&c).as_ref().to_vec())
    }
}

impl<A: kem::MlKem> KemPublic for MlKemPub<A> {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        let (ct, ss) = rf(self.0.encapsulate(), "encapsulate")?;
        Ok((ct.as_ref().to_vec(), ss.as_ref().to_vec()))
    }
    fn encap_derand(&self, m: &[u8]) -> R<(Vec<u8>, Vec<u8>)> {
        let mut m: [u8; 32] = m.try_into().or_fail("ML-KEM m must be 32 bytes")?;
        let (ct, ss) = kem::Message::from_random_bytes(&mut m).encapsulate(&self.0);
        Ok((ct.as_ref().to_vec(), ss.as_ref().to_vec()))
    }
}

// ------------------------------------------------------------------ Ed25519

struct Ed25519;
struct Ed25519Priv(ed25519::KeyPair);
struct Ed25519Pub(ed25519::PublicKey);

impl Sig for Ed25519 {
    fn keygen(&self) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(Ed25519Priv(rf(ed25519::KeyPair::generate(), "keygen")?)))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(Ed25519Priv(rf(ed25519::KeyPair::from_seed(sk), "seed rejected")?)))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
        Ok(Box::new(Ed25519Pub(rf(ed25519::PublicKey::new(pk), "public key rejected")?)))
    }
}

impl SigPrivate for Ed25519Priv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.0.public_key().as_ref().to_vec())
    }
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
        Ok(self.0.sign(msg).as_ref().to_vec())
    }
    fn sign_deterministic(&self, msg: &[u8]) -> R<Vec<u8>> {
        self.sign(msg)
    }
}

impl SigPublic for Ed25519Pub {
    fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
        Ok(self.0.verify(msg, sig).is_ok())
    }
}

// ------------------------------------------------------------------ ECDSA

struct Ecdsa {
    sign: &'static ecdsa::SigningAlgorithm,
    verify: &'static ecdsa::VerificationAlgorithm,
    ecdh: &'static agreement::Algorithm,
}
struct EcdsaPriv(ecdsa::KeyPair);
struct EcdsaPub(ecdsa::PublicKey);

impl Sig for Ecdsa {
    fn keygen(&self) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(EcdsaPriv(rf(ecdsa::KeyPair::generate(self.sign), "keygen")?)))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        // from_scalar_and_public_key needs the public key; derive it with rind's own ECDH key type.
        let pk = rf(agreement::PrivateKey::from_scalar(self.ecdh, sk), "scalar rejected")?;
        let kp = rf(ecdsa::KeyPair::from_scalar_and_public_key(self.sign, sk, pk.public_key().as_ref()), "key rejected")?;
        Ok(Box::new(EcdsaPriv(kp)))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
        Ok(Box::new(EcdsaPub(rf(ecdsa::PublicKey::new(self.verify, pk), "public key rejected")?)))
    }
}

impl SigPrivate for EcdsaPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.0.public_key().as_ref().to_vec())
    }
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
        Ok(rf(self.0.sign(msg), "sign")?.as_ref().to_vec())
    }
}

impl SigPublic for EcdsaPub {
    fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
        Ok(self.0.verify(msg, sig).is_ok())
    }
}

// ------------------------------------------------------------------ ML-DSA

/// Parameter set marker and the last OID byte (2.16.840.1.101.3.4.3.{17,18,19}).
struct MlDsa<P>(std::marker::PhantomData<P>, u8);
struct MlDsaPriv<P: ml_dsa::ParameterSet>(ml_dsa::KeyPair<P>);
struct MlDsaPub<P: ml_dsa::ParameterSet>(ml_dsa::PublicKey<P>);

fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut v = vec![tag];
    let n = body.len();
    if n < 0x80 {
        v.push(n as u8);
    } else if n < 0x100 {
        v.extend([0x81, n as u8]);
    } else {
        v.extend([0x82, (n >> 8) as u8, n as u8]);
    }
    v.extend_from_slice(body);
    v
}

/// RFC 9881 PKCS#8 OneAsymmetricKey carrying only the expanded private key.
fn mldsa_pkcs8_expanded(oid_last: u8, sk: &[u8]) -> Vec<u8> {
    let oid = [0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, oid_last];
    let mut body = vec![0x02, 0x01, 0x00];
    body.extend(der(0x30, &oid));
    body.extend(der(0x04, &der(0x04, sk)));
    der(0x30, &body)
}

impl<P: ml_dsa::ParameterSet + 'static> Sig for MlDsa<P> {
    fn keygen(&self) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(MlDsaPriv(rf(ml_dsa::KeyPair::<P>::generate(), "keygen")?)))
    }
    fn from_seed(&self, seed: &[u8]) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(MlDsaPriv(rf(ml_dsa::KeyPair::<P>::from_seed(seed), "seed rejected")?)))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        let p8 = mldsa_pkcs8_expanded(self.1, sk);
        Ok(Box::new(MlDsaPriv(rf(ml_dsa::KeyPair::<P>::from_pkcs8(&p8), "expanded sk (PKCS#8) rejected")?)))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
        Ok(Box::new(MlDsaPub(rf(ml_dsa::PublicKey::<P>::new(pk), "public key rejected")?)))
    }
}

impl<P: ml_dsa::ParameterSet> SigPrivate for MlDsaPriv<P> {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.0.public_key().as_ref().to_vec())
    }
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
        Ok(rf(self.0.sign(&[], msg), "sign")?.as_ref().to_vec())
    }
    fn sign_deterministic(&self, _msg: &[u8]) -> R<Vec<u8>> {
        unsupported("rind has no deterministic ML-DSA signing API")
    }
}

impl<P: ml_dsa::ParameterSet> SigPublic for MlDsaPub<P> {
    fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
        Ok(self.0.verify(&[], msg, sig).is_ok())
    }
}

// ------------------------------------------------------------------ AEAD

struct AeadAlg(&'static aead::Algorithm);
struct AeadKeyImpl(aead::Key);

impl Aead for AeadAlg {
    fn key(&self, key: &[u8]) -> R<Box<dyn AeadKey>> {
        Ok(Box::new(AeadKeyImpl(rf(aead::Key::new(self.0, key), "key rejected")?)))
    }
}

impl AeadKey for AeadKeyImpl {
    fn seal(&self, nonce: &[u8], aad: &[u8], pt: &[u8], ct: &mut [u8], tag: &mut [u8]) -> R<()> {
        let n = aead::Nonce::assume_unique_for_key(nonce.try_into().or_fail("nonce length")?);
        ct.copy_from_slice(pt);
        let t = rf(self.0.seal_in_place_separate_tag(n, aad, ct), "seal")?;
        tag.copy_from_slice(t.as_ref());
        Ok(())
    }
    fn open(&self, nonce: &[u8], aad: &[u8], ct: &[u8], tag: &[u8], pt: &mut [u8]) -> R<bool> {
        let n = aead::Nonce::assume_unique_for_key(nonce.try_into().or_fail("nonce length")?);
        let t = rf(aead::Tag::try_from(tag), "tag length")?;
        pt.copy_from_slice(ct);
        Ok(self.0.open_in_place_separate_tag(n, aad, t, pt).is_ok())
    }
}

// ------------------------------------------------------------------ hash / HKDF

struct HashAlg(&'static digest::Algorithm);

impl Hash for HashAlg {
    fn hash(&self, msg: &[u8], out: &mut [u8]) -> R<()> {
        out.copy_from_slice(digest::digest(self.0, msg).as_ref());
        Ok(())
    }
}

struct HkdfAlg(&'static hkdf::Algorithm);

impl Hkdf for HkdfAlg {
    fn derive(&self, salt: &[u8], ikm: &[u8], info: &[u8], out: &mut [u8]) -> R<()> {
        let prk = rf(hkdf::Salt::new(self.0, salt).extract(ikm), "hkdf extract")?;
        rf(prk.fill(&[info], out), "hkdf expand")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Documents that rind ML-DSA signing is hedged and ECDSA uses a fresh nonce.
    #[test]
    fn signing_is_randomized() {
        for alg in ["ML-DSA-44", "P-256"] {
            let s = Rind.sig(alg).unwrap();
            let k = s.keygen().unwrap();
            assert_ne!(k.sign(b"m").unwrap(), k.sign(b"m").unwrap(), "{alg}");
        }
    }
}
