//! p384-rs backend: https://github.com/rohanmahy/p384-rs (pinned git rev, see Cargo.toml).
//!
//! A single-purpose, `no_std`, allocation-free P-384 library: ECDSA with SHA-384 (r||s) and
//! P-384 Diffie-Hellman. All randomness is supplied by the caller; this backend draws it from the
//! OS with `getrandom` (same source as the RustCrypto backend) **inside** every timed
//! keygen / sign / encap call, so the cost is comparable with libraries that generate randomness
//! internally.
//!
//! - KEM `P-384` = raw-DH "nominal group" KEM (SPEC.md): keygen = 48 random bytes as the scalar
//!   (rejection of 0 / >= n, probability ~2^-190) + `hazmat::mul_base`; encap = ephemeral keygen +
//!   `hazmat::ecdh`; decap = `hazmat::ecdh`. Ciphertext = SEC1 uncompressed point, shared secret =
//!   48-byte x-coordinate. The crate's RFC 9180 DHKEM (`kem::*`, adds HKDF) is NOT used.
//! - Signature `P-384` = `ecdsa::keygen` (64 random bytes reduced to a scalar + base-point
//!   multiplication), `ecdsa::SigningKey::sign` with 64 fresh random bytes for the nonce
//!   (FIPS 186-5 "extra random bits"), and `ecdsa::VerifyingKey::verify`. Key objects are
//!   built outside the timed loop like every other backend's parsed key objects. Note that
//!   p384-rs's `VerifyingKey` also precomputes wNAF tables for Q and 2^192*Q (~6 KiB), which
//!   other libraries' parsed public keys do not; see results notes for the one-shot
//!   `ecdsa::verify(&pk_bytes, ..)` cost (`cargo run --example oneshot`).

use crate::api::*;
use p384_rs::{ecdsa, hazmat};
use std::cell::OnceCell;

pub struct P384Rs;

const ONLY: &str = "p384-rs implements only P-384 (ECDSA-SHA384 and ECDH)";
const NO_HYBRID: &str = "p384-rs has no ML-KEM (SPEC.md forbids mixing in another library's primitive)";
const NO_SYM: &str = "p384-rs is a P-384-only library (its SHA-384/HMAC/HKDF are internal building blocks; hazmat::sha384 exists but is out of scope)";

const NA: &[Na] = &[
    na("kem", "X25519", "*", ONLY),
    na("kem", "X448", "*", ONLY),
    na("kem", "P-256", "*", ONLY),
    na("kem", "P-521", "*", ONLY),
    na("kem", "ML-KEM-768", "*", ONLY),
    na("kem", "ML-KEM-1024", "*", ONLY),
    na("kem", "MLKEM768-P256", "*", NO_HYBRID),
    na("kem", "MLKEM768-X25519", "*", NO_HYBRID),
    na("kem", "MLKEM1024-P384", "*", NO_HYBRID),
    na("sig", "Ed25519", "*", ONLY),
    na("sig", "Ed448", "*", ONLY),
    na("sig", "P-256", "*", ONLY),
    na("sig", "P-384", "batch-verify", "p384-rs has no batch verification API"),
    na("sig", "P-521", "*", ONLY),
    na("sig", "ML-DSA-44", "*", ONLY),
    na("sig", "ML-DSA-65", "*", ONLY),
    na("sig", "ML-DSA-87", "*", ONLY),
    na("aead", "AES-128-GCM", "*", NO_SYM),
    na("aead", "AES-256-GCM", "*", NO_SYM),
    na("aead", "ChaCha20-Poly1305", "*", NO_SYM),
    na("aead", "AEGIS-128L", "*", NO_SYM),
    na("aead", "AEGIS-256", "*", NO_SYM),
    na("aead", "AEGIS-128X2", "*", NO_SYM),
    na("aead", "AEGIS-128X4", "*", NO_SYM),
    na("aead", "AEGIS-256X2", "*", NO_SYM),
    na("aead", "AEGIS-256X4", "*", NO_SYM),
    na("hash", "SHA-256", "*", NO_SYM),
    na("hash", "SHA-384", "*", NO_SYM),
    na("hash", "SHA-512", "*", NO_SYM),
    na("hash", "SHA3-256", "*", NO_SYM),
    na("hash", "SHA3-384", "*", NO_SYM),
    na("hash", "SHA3-512", "*", NO_SYM),
    na("kdf", "HKDF-SHA256", "*", NO_SYM),
    na("kdf", "HKDF-SHA384", "*", NO_SYM),
    na("kdf", "SHAKE128", "*", NO_SYM),
    na("kdf", "SHAKE256", "*", NO_SYM),
];

const SK_LEN: usize = p384_rs::SECRET_KEY_LEN;
const PK_LEN: usize = p384_rs::PUBLIC_KEY_LEN;
const SIG_LEN: usize = p384_rs::SIGNATURE_LEN;

fn pf<T>(r: Result<T, p384_rs::Error>, what: &str) -> R<T> {
    r.map_err(|e| Error::Failed(format!("{what}: {e:?}")))
}

fn os_random<const N: usize>() -> R<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).or_fail("getrandom")?;
    Ok(b)
}

fn arr<const N: usize>(b: &[u8], what: &str) -> R<[u8; N]> {
    b.try_into().map_err(|_| Error::Failed(format!("{what}: expected {N} bytes, got {}", b.len())))
}

/// Field-arithmetic backend actually compiled in (and, on x86_64, whether the BMI2+ADX MULX
/// path is taken at run time: the crate checks CPUID once and caches the result).
pub fn field_backend() -> String {
    let b = hazmat::backend();
    #[cfg(target_arch = "x86_64")]
    {
        if b == "x86_64-asm" {
            let compile_time = cfg!(all(target_feature = "bmi2", target_feature = "adx"));
            let adx = std::arch::is_x86_feature_detected!("bmi2") && std::arch::is_x86_feature_detected!("adx");
            return format!(
                "{b} ({})",
                if compile_time {
                    "BMI2+ADX MULX path selected at compile time"
                } else if adx {
                    "BMI2+ADX MULX path selected at run time (CPUID)"
                } else {
                    "baseline mul/adc path: CPU has no BMI2+ADX (e.g. Rosetta 2)"
                }
            );
        }
    }
    b.to_string()
}

impl Backend for P384Rs {
    fn name(&self) -> &'static str {
        "p384-rs"
    }
    fn library_version(&self, _alg: &str) -> String {
        format!("{} ({})", env!("CPT_VER_P384_RS"), env!("CPT_REV_P384_RS"))
    }
    fn details(&self) -> Vec<String> {
        vec![
            format!(
                "crate: p384-rs {} (git rev {}, features hazmat+std; https://github.com/rohanmahy/p384-rs)",
                env!("CPT_VER_P384_RS"),
                env!("CPT_REV_P384_RS")
            ),
            format!("field backend: {}", field_backend()),
            "RNG: getrandom (OS) inside every timed keygen/sign/encap call (the crate takes caller-supplied randomness)".into(),
            "KEM P-384: raw ECDH via hazmat (random 48-byte scalar + hazmat::mul_base; hazmat::ecdh), not the crate's RFC 9180 DHKEM".into(),
            "ECDSA P-384: ecdsa::keygen (64 random bytes); SigningKey::sign with 64 fresh random bytes (FIPS 186-5 extra random bits, no RFC 6979); VerifyingKey::verify (cached key incl. precomputed wNAF tables for Q and 2^192*Q)".into(),
        ]
    }
    fn unsupported(&self) -> &'static [Na] {
        NA
    }
    fn import_notes(&self) -> &'static [&'static str] {
        &["ECDSA: no deterministic (RFC 6979) signing API; vectors are verify-only plus sk->pk and sign->verify"]
    }

    fn kem(&self, alg: &str) -> R<Box<dyn Kem>> {
        match alg {
            "P-384" => Ok(Box::new(Ecdh)),
            _ => unsupported(ONLY),
        }
    }
    fn sig(&self, alg: &str) -> R<Box<dyn Sig>> {
        match alg {
            "P-384" => Ok(Box::new(Ecdsa)),
            _ => unsupported(ONLY),
        }
    }
    fn aead(&self, _alg: &str) -> R<Box<dyn Aead>> {
        unsupported(NO_SYM)
    }
    fn hash(&self, _alg: &str) -> R<Box<dyn Hash>> {
        unsupported(NO_SYM)
    }
    fn hkdf(&self, _alg: &str) -> R<Box<dyn Hkdf>> {
        unsupported(NO_SYM)
    }
    fn xof(&self, _alg: &str) -> R<Box<dyn Xof>> {
        unsupported(NO_SYM)
    }
}

// ------------------------------------------------------------------ ECDH as KEM

struct Ecdh;
struct EcdhPriv {
    sk: [u8; SK_LEN],
    pk: [u8; PK_LEN],
}
struct EcdhPub([u8; PK_LEN]);

/// Random scalar in [1, n-1] (48 OS random bytes, rejected if 0 or >= n) and its public key.
fn ecdh_keypair() -> R<([u8; SK_LEN], [u8; PK_LEN])> {
    loop {
        let sk = os_random::<SK_LEN>()?;
        let mut pk = [0u8; PK_LEN];
        match hazmat::mul_base(&sk, &mut pk) {
            Ok(()) => return Ok((sk, pk)),
            Err(p384_rs::Error::InvalidSecretKey) => continue,
            Err(e) => return failed(format!("mul_base: {e:?}")),
        }
    }
}

impl Kem for Ecdh {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        let (sk, pk) = ecdh_keypair()?;
        Ok(Box::new(EcdhPriv { sk, pk }))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        let sk = arr::<SK_LEN>(sk, "P-384 sk")?;
        let mut pk = [0u8; PK_LEN];
        pf(hazmat::mul_base(&sk, &mut pk), "scalar rejected")?;
        Ok(Box::new(EcdhPriv { sk, pk }))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        let pk = arr::<PK_LEN>(pk, "P-384 pk")?;
        // The crate has no parsed-point type for ECDH: validate once here (full SEC1 decode and
        // on-curve check), then hazmat::ecdh re-decodes the 97 bytes on every encap.
        pf(ecdsa::VerifyingKey::from_bytes(&pk), "point rejected")?;
        Ok(Box::new(EcdhPub(pk)))
    }
}

impl KemPrivate for EcdhPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.pk.to_vec())
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        let ct = arr::<PK_LEN>(ct, "P-384 ct")?;
        let mut ss = [0u8; 48];
        pf(hazmat::ecdh(&self.sk, &ct, &mut ss), "ecdh")?;
        Ok(ss.to_vec())
    }
}

impl KemPublic for EcdhPub {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        let (esk, epk) = ecdh_keypair()?;
        let mut ss = [0u8; 48];
        pf(hazmat::ecdh(&esk, &self.0, &mut ss), "ecdh")?;
        Ok((epk.to_vec(), ss.to_vec()))
    }
}

// ------------------------------------------------------------------ ECDSA

struct Ecdsa;

/// `keygen` produces the raw key pair only (what `ecdsa::keygen` returns); the cached
/// `SigningKey` (which re-derives Q and precomputes verification tables) is built on first use,
/// i.e. by the untimed setup call before a sign benchmark, never inside the timed keygen.
struct EcdsaPriv {
    sk: [u8; SK_LEN],
    pk: [u8; PK_LEN],
    key: OnceCell<ecdsa::SigningKey>,
}
struct EcdsaPub(ecdsa::VerifyingKey);

impl EcdsaPriv {
    fn key(&self) -> R<&ecdsa::SigningKey> {
        if let Some(k) = self.key.get() {
            return Ok(k);
        }
        let k = pf(ecdsa::SigningKey::from_bytes(&self.sk), "scalar rejected")?;
        Ok(self.key.get_or_init(|| k))
    }
}

impl Sig for Ecdsa {
    fn keygen(&self) -> R<Box<dyn SigPrivate>> {
        let rand = os_random::<{ ecdsa::RANDOM_LEN }>()?;
        let (mut sk, mut pk) = ([0u8; SK_LEN], [0u8; PK_LEN]);
        ecdsa::keygen(&rand, &mut sk, &mut pk);
        Ok(Box::new(EcdsaPriv { sk, pk, key: OnceCell::new() }))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        let sk = arr::<SK_LEN>(sk, "P-384 sk")?;
        let key = pf(ecdsa::SigningKey::from_bytes(&sk), "scalar rejected")?;
        let mut pk = [0u8; PK_LEN];
        key.verifying_key().to_bytes(&mut pk);
        Ok(Box::new(EcdsaPriv { sk, pk, key: OnceCell::from(key) }))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
        let pk = arr::<PK_LEN>(pk, "P-384 pk")?;
        Ok(Box::new(EcdsaPub(pf(ecdsa::VerifyingKey::from_bytes(&pk), "point rejected")?)))
    }
}

impl SigPrivate for EcdsaPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.pk.to_vec())
    }
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
        let key = self.key()?;
        let rand = os_random::<{ ecdsa::RANDOM_LEN }>()?;
        let mut sig = [0u8; SIG_LEN];
        pf(key.sign(msg, &rand, &mut sig), "sign")?;
        Ok(sig.to_vec())
    }
}

impl SigPublic for EcdsaPub {
    fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
        let Ok(sig) = <&[u8; SIG_LEN]>::try_from(sig) else { return Ok(false) };
        Ok(self.0.verify(msg, sig).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecdh_and_ecdsa_roundtrip() {
        let kem = P384Rs.kem("P-384").unwrap();
        let sk = kem.keygen().unwrap();
        let pk = kem.public(&sk.public_bytes().unwrap()).unwrap();
        let (ct, ss) = pk.encap().unwrap();
        assert_eq!(ct.len(), 97);
        assert_eq!(ct[0], 4);
        assert_eq!(ss.len(), 48);
        assert_eq!(sk.decap(&ct).unwrap(), ss);

        let sig = P384Rs.sig("P-384").unwrap();
        let k = sig.keygen().unwrap();
        let s1 = k.sign(b"m").unwrap();
        let s2 = k.sign(b"m").unwrap();
        assert_ne!(s1, s2, "ECDSA nonce must be fresh per signature");
        let p = sig.public(&k.public_bytes().unwrap()).unwrap();
        assert!(p.verify(b"m", &s1).unwrap());
        assert!(!p.verify(b"x", &s1).unwrap());
    }

    #[test]
    fn library_version_has_rev() {
        assert_eq!(P384Rs.library_version("P-384"), "0.1.0 (eca0be4)");
    }
}
