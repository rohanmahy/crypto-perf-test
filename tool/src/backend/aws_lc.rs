//! aws-lc-rs backend: the `aws-lc-rs` crate's native API (not the ring-compat API).
//!
//! What the crate's public API does not offer is declared N/A (or reported as an import skip):
//! X448, Ed448, AEGIS, SHAKE (and therefore the hybrids), ML-KEM seed import / deterministic
//! encapsulation, deterministic ML-DSA signing, batch verification.

use crate::api::*;
use aws_lc_rs::{aead, agreement, digest, hkdf, kem, signature};
use aws_lc_rs::signature::KeyPair as _;

pub struct AwsLc;

const NO_SHAKE: &str = "aws-lc-rs exposes no SHAKE/XOF API (AWS-LC has EVP_shake128/256, but only via aws-lc-sys FFI)";
const NO_MLKEM_SEED: &str =
    "aws-lc-rs has no ML-KEM DeriveKeyPair(seed) import (only expanded-dk import) and no SHAKE256 API, both needed by the draft's seed expansion";

const NA: &[Na] = &[
    na("kem", "X448", "*", "aws-lc-rs has no X448"),
    na("kem", "MLKEM768-P256", "*", NO_MLKEM_SEED),
    na("kem", "MLKEM768-X25519", "*", NO_MLKEM_SEED),
    na("kem", "MLKEM1024-P384", "*", NO_MLKEM_SEED),
    na("sig", "Ed448", "*", "aws-lc-rs has no Ed448"),
    na("sig", "Ed25519", "batch-verify", "aws-lc-rs has no batch verification API"),
    na("sig", "P-256", "batch-verify", "aws-lc-rs has no batch verification API"),
    na("sig", "P-384", "batch-verify", "aws-lc-rs has no batch verification API"),
    na("sig", "P-521", "batch-verify", "aws-lc-rs has no batch verification API"),
    na("sig", "ML-DSA-44", "batch-verify", "aws-lc-rs has no batch verification API"),
    na("sig", "ML-DSA-65", "batch-verify", "aws-lc-rs has no batch verification API"),
    na("sig", "ML-DSA-87", "batch-verify", "aws-lc-rs has no batch verification API"),
    na("aead", "AEGIS-128L", "*", "aws-lc-rs has no AEGIS"),
    na("aead", "AEGIS-256", "*", "aws-lc-rs has no AEGIS"),
    na("aead", "AEGIS-128X2", "*", "aws-lc-rs has no AEGIS"),
    na("aead", "AEGIS-128X4", "*", "aws-lc-rs has no AEGIS"),
    na("aead", "AEGIS-256X2", "*", "aws-lc-rs has no AEGIS"),
    na("aead", "AEGIS-256X4", "*", "aws-lc-rs has no AEGIS"),
    na("kdf", "SHAKE128", "*", NO_SHAKE),
    na("kdf", "SHAKE256", "*", NO_SHAKE),
];

impl Backend for AwsLc {
    fn name(&self) -> &'static str {
        "aws-lc-rs"
    }
    fn library_version(&self, _alg: &str) -> String {
        format!("{} (AWS-LC {})", env!("CPT_VER_AWS_LC_RS"), aws_lc_rs::awslc_version())
    }
    fn details(&self) -> Vec<String> {
        vec![
            format!(
                "crates: aws-lc-rs {}, aws-lc-sys {}; runtime library: AWS-LC {}",
                env!("CPT_VER_AWS_LC_RS"),
                env!("CPT_VER_AWS_LC_SYS"),
                aws_lc_rs::awslc_version()
            ),
            "native aws-lc-rs API; RNG: AWS-LC internal DRBG".into(),
            "ECDSA signing: AWS-LC default (random nonce); ML-DSA signing: AWS-LC default (hedged)".into(),
        ]
    }
    fn unsupported(&self) -> &'static [Na] {
        NA
    }
    fn import_notes(&self) -> &'static [&'static str] {
        &[
            "ML-KEM: no seed (d||z) import and no deterministic encapsulation; expanded-dk import works but does not yield the encapsulation key",
            "ML-DSA: no deterministic signing API (seed and expanded-sk import work)",
        ]
    }

    fn kem(&self, alg: &str) -> R<Box<dyn Kem>> {
        Ok(match alg {
            "X25519" => Box::new(Ecdh(&agreement::X25519)),
            "P-256" => Box::new(Ecdh(&agreement::ECDH_P256)),
            "P-384" => Box::new(Ecdh(&agreement::ECDH_P384)),
            "P-521" => Box::new(Ecdh(&agreement::ECDH_P521)),
            "ML-KEM-768" => Box::new(MlKem(&kem::ML_KEM_768)),
            "ML-KEM-1024" => Box::new(MlKem(&kem::ML_KEM_1024)),
            _ => return unsupported(format!("aws-lc-rs: no KEM {alg}")),
        })
    }

    fn sig(&self, alg: &str) -> R<Box<dyn Sig>> {
        Ok(match alg {
            "Ed25519" => Box::new(Ed25519),
            "P-256" => Box::new(Ecdsa {
                sign: &signature::ECDSA_P256_SHA256_FIXED_SIGNING,
                verify: &signature::ECDSA_P256_SHA256_FIXED,
                ecdh: &agreement::ECDH_P256,
            }),
            "P-384" => Box::new(Ecdsa {
                sign: &signature::ECDSA_P384_SHA384_FIXED_SIGNING,
                verify: &signature::ECDSA_P384_SHA384_FIXED,
                ecdh: &agreement::ECDH_P384,
            }),
            "P-521" => Box::new(Ecdsa {
                sign: &signature::ECDSA_P521_SHA512_FIXED_SIGNING,
                verify: &signature::ECDSA_P521_SHA512_FIXED,
                ecdh: &agreement::ECDH_P521,
            }),
            "ML-DSA-44" => Box::new(MlDsa(&signature::ML_DSA_44_SIGNING, &signature::ML_DSA_44)),
            "ML-DSA-65" => Box::new(MlDsa(&signature::ML_DSA_65_SIGNING, &signature::ML_DSA_65)),
            "ML-DSA-87" => Box::new(MlDsa(&signature::ML_DSA_87_SIGNING, &signature::ML_DSA_87)),
            _ => return unsupported(format!("aws-lc-rs: no signature {alg}")),
        })
    }

    fn aead(&self, alg: &str) -> R<Box<dyn Aead>> {
        Ok(match alg {
            "AES-128-GCM" => Box::new(AeadAlg(&aead::AES_128_GCM)),
            "AES-256-GCM" => Box::new(AeadAlg(&aead::AES_256_GCM)),
            "ChaCha20-Poly1305" => Box::new(AeadAlg(&aead::CHACHA20_POLY1305)),
            _ => return unsupported(format!("aws-lc-rs: no AEAD {alg}")),
        })
    }

    fn hash(&self, alg: &str) -> R<Box<dyn Hash>> {
        Ok(Box::new(HashAlg(match alg {
            "SHA-256" => &digest::SHA256,
            "SHA-384" => &digest::SHA384,
            "SHA-512" => &digest::SHA512,
            "SHA3-256" => &digest::SHA3_256,
            "SHA3-384" => &digest::SHA3_384,
            "SHA3-512" => &digest::SHA3_512,
            _ => return unsupported(format!("aws-lc-rs: no hash {alg}")),
        })))
    }

    fn hkdf(&self, alg: &str) -> R<Box<dyn Hkdf>> {
        Ok(Box::new(HkdfAlg(match alg {
            "HKDF-SHA256" => hkdf::HKDF_SHA256,
            "HKDF-SHA384" => hkdf::HKDF_SHA384,
            _ => return unsupported(format!("aws-lc-rs: no KDF {alg}")),
        })))
    }

    fn xof(&self, _alg: &str) -> R<Box<dyn Xof>> {
        unsupported(NO_SHAKE)
    }
}

// ------------------------------------------------------------------ ECDH

struct Ecdh(&'static agreement::Algorithm);
struct EcdhPriv(agreement::PrivateKey, Vec<u8>);

fn ecdh_priv(sk: agreement::PrivateKey) -> R<Box<dyn KemPrivate>> {
    // Keygen/import computes and caches the public key (comparable keygen timings).
    let pk = sk.compute_public_key().or_fail("public key")?.as_ref().to_vec();
    Ok(Box::new(EcdhPriv(sk, pk)))
}
struct EcdhPub(agreement::ParsedPublicKey);

fn dh(sk: &agreement::PrivateKey, peer: impl TryInto<agreement::ParsedPublicKey>) -> R<Vec<u8>> {
    agreement::agree(sk, peer, Error::Failed("ECDH failed (peer key rejected)".into()), |k| Ok(k.to_vec()))
}

impl Kem for Ecdh {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        ecdh_priv(agreement::PrivateKey::generate(self.0).or_fail("keygen")?)
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        ecdh_priv(agreement::PrivateKey::from_private_key(self.0, sk).or_fail("private key rejected")?)
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        let u = agreement::UnparsedPublicKey::new(self.0, pk);
        Ok(Box::new(EcdhPub(agreement::ParsedPublicKey::try_from(&u).or_fail("public key rejected")?)))
    }
}

impl KemPrivate for EcdhPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.1.clone())
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        dh(&self.0, agreement::UnparsedPublicKey::new(self.0.algorithm(), ct))
    }
}

impl KemPublic for EcdhPub {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        let e = agreement::PrivateKey::generate(self.0.alg()).or_fail("keygen")?;
        let ct = e.compute_public_key().or_fail("public key")?.as_ref().to_vec();
        let ss = dh(&e, self.0.clone())?;
        Ok((ct, ss))
    }
}

// ------------------------------------------------------------------ ML-KEM

struct MlKem(&'static kem::Algorithm);
struct MlKemPriv {
    dk: kem::DecapsulationKey,
    ek: Option<Vec<u8>>,
}
struct MlKemPub(kem::EncapsulationKey);

impl Kem for MlKem {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        let dk = kem::DecapsulationKey::generate(self.0).or_fail("keygen")?;
        let ek = dk.encapsulation_key().or_fail("ek")?.key_bytes().or_fail("ek bytes")?.as_ref().to_vec();
        Ok(Box::new(MlKemPriv { dk, ek: Some(ek) }))
    }
    fn from_seed(&self, _seed: &[u8]) -> R<Box<dyn KemPrivate>> {
        unsupported("aws-lc-rs has no ML-KEM seed (d||z) import")
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        let dk = kem::DecapsulationKey::new(self.0, sk).or_fail("expanded dk rejected")?;
        Ok(Box::new(MlKemPriv { dk, ek: None }))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        Ok(Box::new(MlKemPub(kem::EncapsulationKey::new(self.0, pk).or_fail("ek rejected")?)))
    }
}

impl KemPrivate for MlKemPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        match &self.ek {
            Some(ek) => Ok(ek.clone()),
            None => unsupported("aws-lc-rs DecapsulationKey::new (expanded dk) does not expose the encapsulation key"),
        }
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        Ok(self.dk.decapsulate(kem::Ciphertext::from(ct)).or_fail("decapsulate")?.as_ref().to_vec())
    }
}

impl KemPublic for MlKemPub {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        let (ct, ss) = self.0.encapsulate().or_fail("encapsulate")?;
        Ok((ct.as_ref().to_vec(), ss.as_ref().to_vec()))
    }
    fn encap_derand(&self, _m: &[u8]) -> R<(Vec<u8>, Vec<u8>)> {
        unsupported("aws-lc-rs has no deterministic ML-KEM encapsulation API")
    }
}

// ------------------------------------------------------------------ signatures

struct SigPub(signature::ParsedPublicKey);

impl SigPublic for SigPub {
    fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
        Ok(self.0.verify_sig(msg, sig).is_ok())
    }
}

fn parsed(alg: &'static dyn signature::VerificationAlgorithm, pk: &[u8]) -> R<Box<dyn SigPublic>> {
    Ok(Box::new(SigPub(signature::ParsedPublicKey::new(alg, pk).or_fail("public key rejected")?)))
}

struct Ed25519;
struct Ed25519Priv(signature::Ed25519KeyPair);

impl Sig for Ed25519 {
    fn keygen(&self) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(Ed25519Priv(signature::Ed25519KeyPair::generate().or_fail("keygen")?)))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(Ed25519Priv(signature::Ed25519KeyPair::from_seed_unchecked(sk).or_fail("seed rejected")?)))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
        parsed(&signature::ED25519, pk)
    }
}

impl SigPrivate for Ed25519Priv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.0.public_key().as_ref().to_vec())
    }
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
        Ok(self.0.try_sign(msg).or_fail("sign")?.as_ref().to_vec())
    }
    fn sign_deterministic(&self, msg: &[u8]) -> R<Vec<u8>> {
        self.sign(msg)
    }
}

struct Ecdsa {
    sign: &'static signature::EcdsaSigningAlgorithm,
    verify: &'static signature::EcdsaVerificationAlgorithm,
    ecdh: &'static agreement::Algorithm,
}
struct EcdsaPriv(signature::EcdsaKeyPair);

impl Sig for Ecdsa {
    fn keygen(&self) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(EcdsaPriv(signature::EcdsaKeyPair::generate(self.sign).or_fail("keygen")?)))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        // EcdsaKeyPair needs the public key too; derive it with aws-lc-rs's own ECDH key type.
        let pk = agreement::PrivateKey::from_private_key(self.ecdh, sk)
            .or_fail("scalar rejected")?
            .compute_public_key()
            .or_fail("public key")?;
        Ok(Box::new(EcdsaPriv(
            signature::EcdsaKeyPair::from_private_key_and_public_key(self.sign, sk, pk.as_ref()).or_fail("key rejected")?,
        )))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
        parsed(self.verify, pk)
    }
}

impl SigPrivate for EcdsaPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.0.public_key().as_ref().to_vec())
    }
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
        let rng = aws_lc_rs::rand::SystemRandom::new();
        Ok(self.0.sign(&rng, msg).or_fail("sign")?.as_ref().to_vec())
    }
}

struct MlDsa(&'static signature::PqdsaSigningAlgorithm, &'static signature::PqdsaVerificationAlgorithm);
struct MlDsaPriv(signature::PqdsaKeyPair);

impl Sig for MlDsa {
    fn keygen(&self) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(MlDsaPriv(signature::PqdsaKeyPair::generate(self.0).or_fail("keygen")?)))
    }
    fn from_seed(&self, seed: &[u8]) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(MlDsaPriv(signature::PqdsaKeyPair::from_seed(self.0, seed).or_fail("seed rejected")?)))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(MlDsaPriv(signature::PqdsaKeyPair::from_raw_private_key(self.0, sk).or_fail("sk rejected")?)))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
        parsed(self.1, pk)
    }
}

impl SigPrivate for MlDsaPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.0.public_key().as_ref().to_vec())
    }
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
        let mut out = vec![0u8; self.0.algorithm().signature_len()];
        let n = self.0.sign(msg, &mut out).or_fail("sign")?;
        out.truncate(n);
        Ok(out)
    }
    fn sign_deterministic(&self, _msg: &[u8]) -> R<Vec<u8>> {
        unsupported("aws-lc-rs has no deterministic ML-DSA signing API")
    }
}

// ------------------------------------------------------------------ AEAD

struct AeadAlg(&'static aead::Algorithm);
struct AeadKeyImpl(aead::LessSafeKey);

impl Aead for AeadAlg {
    fn key(&self, key: &[u8]) -> R<Box<dyn AeadKey>> {
        Ok(Box::new(AeadKeyImpl(aead::LessSafeKey::new(aead::UnboundKey::new(self.0, key).or_fail("key rejected")?))))
    }
}

impl AeadKey for AeadKeyImpl {
    fn seal(&self, nonce: &[u8], aad: &[u8], pt: &[u8], ct: &mut [u8], tag: &mut [u8]) -> R<()> {
        let n = aead::Nonce::try_assume_unique_for_key(nonce).or_fail("nonce length")?;
        self.0.seal_out_of_place_scatter(n, aead::Aad::from(aad), pt, ct, &[], tag).or_fail("seal")
    }
    fn open(&self, nonce: &[u8], aad: &[u8], ct: &[u8], tag: &[u8], pt: &mut [u8]) -> R<bool> {
        let n = aead::Nonce::try_assume_unique_for_key(nonce).or_fail("nonce length")?;
        Ok(self.0.open_separate_gather(n, aead::Aad::from(aad), ct, tag, pt).is_ok())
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

struct HkdfAlg(hkdf::Algorithm);
struct Len(usize);
impl hkdf::KeyType for Len {
    fn len(&self) -> usize {
        self.0
    }
}

impl Hkdf for HkdfAlg {
    fn derive(&self, salt: &[u8], ikm: &[u8], info: &[u8], out: &mut [u8]) -> R<()> {
        let prk = hkdf::Salt::new(self.0, salt).extract(ikm);
        let info = [info];
        prk.expand(&info, Len(out.len())).or_fail("hkdf expand")?.fill(out).or_fail("hkdf fill")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Documents that aws-lc-rs ML-DSA signing is hedged (randomized) and ECDSA uses random k.
    #[test]
    fn signing_is_randomized() {
        for alg in ["ML-DSA-44", "P-256"] {
            let s = AwsLc.sig(alg).unwrap();
            let k = s.keygen().unwrap();
            assert_ne!(k.sign(b"m").unwrap(), k.sign(b"m").unwrap(), "{alg}");
        }
    }
}
