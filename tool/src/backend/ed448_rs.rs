//! ed448-rs backend: https://github.com/rohanmahy/ed448-rs (pinned git rev, see Cargo.toml).
//!
//! A single-purpose, `no_std`, allocation-free Ed448 (RFC 8032) + X448 (RFC 7748) library.
//! Randomness is supplied by the caller; this backend draws it from the OS with `getrandom`
//! (same source as the RustCrypto backend) **inside** every timed keygen / encap call.
//!
//! - KEM `X448` = raw-DH "nominal group" KEM (SPEC.md): keygen = 56 random bytes as the private
//!   key + `hazmat::x448_base` (fixed-base comb on edwards448 mapped through the 4-isogeny);
//!   encap = ephemeral keygen + `hazmat::x448`; decap = `hazmat::x448` (Montgomery ladder).
//!   An all-zero shared secret (small-order peer key) is rejected, as RFC 7748 recommends and
//!   as the crate's own DHKEM does; the check is a 56-byte compare. The crate's RFC 9180 DHKEM
//!   (`x448_kem::*`, adds HKDF-SHA512) is NOT used.
//! - Signature `Ed448` = pure Ed448, empty context. keygen = 57 random bytes +
//!   `ed448::SigningKey::from_bytes` (SHAKE256 expansion + base-point multiplication; this is
//!   exactly what `ed448::keygen` does). sign = `SigningKey::sign` (deterministic), verify =
//!   `VerifyingKey::verify` (decoded point cached, like other libraries' parsed public keys).

use crate::api::*;
use ed448_rs::{ed448, hazmat};

pub struct Ed448Rs;

const ONLY: &str = "ed448-rs implements only Ed448 and X448";
const NO_HYBRID: &str = "ed448-rs has no ML-KEM (SPEC.md forbids mixing in another library's primitive)";
const NO_SYM: &str = "ed448-rs is an Ed448/X448-only library (its SHAKE256/SHA-512/HKDF-SHA512 are internal building blocks exposed under hazmat for testing; out of scope)";

const NA: &[Na] = &[
    na("kem", "X25519", "*", ONLY),
    na("kem", "P-256", "*", ONLY),
    na("kem", "P-384", "*", ONLY),
    na("kem", "P-521", "*", ONLY),
    na("kem", "ML-KEM-768", "*", ONLY),
    na("kem", "ML-KEM-1024", "*", ONLY),
    na("kem", "MLKEM768-P256", "*", NO_HYBRID),
    na("kem", "MLKEM768-X25519", "*", NO_HYBRID),
    na("kem", "MLKEM1024-P384", "*", NO_HYBRID),
    na("sig", "Ed25519", "*", ONLY),
    na("sig", "Ed448", "batch-verify", "ed448-rs has no batch verification API"),
    na("sig", "P-256", "*", ONLY),
    na("sig", "P-384", "*", ONLY),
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

const X_LEN: usize = 56;
const ED_SK_LEN: usize = ed448::SECRET_KEY_LENGTH;
const ED_PK_LEN: usize = ed448::PUBLIC_KEY_LENGTH;
const ED_SIG_LEN: usize = ed448::SIGNATURE_LENGTH;

fn ef<T>(r: Result<T, ed448_rs::Error>, what: &str) -> R<T> {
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

/// Field-arithmetic backend compiled in. ed448-rs has no runtime query, so this mirrors the
/// crate's `cfg` selection in `src/field/mod.rs` (this backend never enables `force-portable`).
pub fn field_backend() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "aarch64-asm"
    } else if cfg!(target_arch = "x86_64") {
        "x86_64-asm (baseline mul/adc only; the crate has no BMI2/ADX path)"
    } else if cfg!(all(target_arch = "wasm32", target_feature = "simd128")) {
        "wasm32-simd128"
    } else {
        "portable"
    }
}

impl Backend for Ed448Rs {
    fn name(&self) -> &'static str {
        "ed448-rs"
    }
    fn library_version(&self, _alg: &str) -> String {
        format!("{} ({})", env!("CPT_VER_ED448_RS"), env!("CPT_REV_ED448_RS"))
    }
    fn details(&self) -> Vec<String> {
        vec![
            format!(
                "crate: ed448-rs {} (git rev {}, feature hazmat; https://github.com/rohanmahy/ed448-rs)",
                env!("CPT_VER_ED448_RS"),
                env!("CPT_REV_ED448_RS")
            ),
            format!("field backend: {}", field_backend()),
            "RNG: getrandom (OS) inside every timed keygen/encap call (the crate takes caller-supplied randomness)".into(),
            "KEM X448: raw X448 via hazmat (56 random bytes + hazmat::x448_base; hazmat::x448 with all-zero output rejected), not the crate's RFC 9180 DHKEM".into(),
            "Ed448: pure, empty context; keygen = 57 random bytes + SigningKey::from_bytes; SigningKey::sign (deterministic); VerifyingKey::verify (cached decoded point)".into(),
        ]
    }
    fn unsupported(&self) -> &'static [Na] {
        NA
    }

    fn kem(&self, alg: &str) -> R<Box<dyn Kem>> {
        match alg {
            "X448" => Ok(Box::new(X448)),
            _ => unsupported(ONLY),
        }
    }
    fn sig(&self, alg: &str) -> R<Box<dyn Sig>> {
        match alg {
            "Ed448" => Ok(Box::new(Ed448)),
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

// ------------------------------------------------------------------ X448 as KEM

struct X448;
struct X448Priv {
    sk: [u8; X_LEN],
    pk: [u8; X_LEN],
}
struct X448Pub([u8; X_LEN]);

fn x448_keypair() -> R<([u8; X_LEN], [u8; X_LEN])> {
    let sk = os_random::<X_LEN>()?;
    let mut pk = [0u8; X_LEN];
    hazmat::x448_base(&sk, &mut pk);
    Ok((sk, pk))
}

fn dh(sk: &[u8; X_LEN], peer: &[u8; X_LEN]) -> R<Vec<u8>> {
    let mut ss = [0u8; X_LEN];
    hazmat::x448(sk, peer, &mut ss);
    if ss.iter().fold(0u8, |a, &b| a | b) == 0 {
        return failed("X448 shared secret is all zero (small-order peer key)");
    }
    Ok(ss.to_vec())
}

impl Kem for X448 {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        let (sk, pk) = x448_keypair()?;
        Ok(Box::new(X448Priv { sk, pk }))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        let sk = arr::<X_LEN>(sk, "X448 sk")?;
        let mut pk = [0u8; X_LEN];
        hazmat::x448_base(&sk, &mut pk);
        Ok(Box::new(X448Priv { sk, pk }))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        Ok(Box::new(X448Pub(arr::<X_LEN>(pk, "X448 pk")?)))
    }
}

impl KemPrivate for X448Priv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.pk.to_vec())
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        dh(&self.sk, &arr::<X_LEN>(ct, "X448 ct")?)
    }
}

impl KemPublic for X448Pub {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        let (esk, epk) = x448_keypair()?;
        let ss = dh(&esk, &self.0)?;
        Ok((epk.to_vec(), ss))
    }
}

// ------------------------------------------------------------------ Ed448

struct Ed448;
struct Ed448Priv(ed448::SigningKey);
struct Ed448Pub(ed448::VerifyingKey);

impl Sig for Ed448 {
    fn keygen(&self) -> R<Box<dyn SigPrivate>> {
        let seed = os_random::<ED_SK_LEN>()?;
        Ok(Box::new(Ed448Priv(ed448::SigningKey::from_bytes(&seed))))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        Ok(Box::new(Ed448Priv(ed448::SigningKey::from_bytes(&arr::<ED_SK_LEN>(sk, "Ed448 sk")?))))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
        let pk = arr::<ED_PK_LEN>(pk, "Ed448 pk")?;
        Ok(Box::new(Ed448Pub(ef(ed448::VerifyingKey::from_bytes(&pk), "public key rejected")?)))
    }
}

impl SigPrivate for Ed448Priv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.0.public_key().to_vec())
    }
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
        let mut sig = [0u8; ED_SIG_LEN];
        ef(self.0.sign(msg, &[], &mut sig), "sign")?;
        Ok(sig.to_vec())
    }
    fn sign_deterministic(&self, msg: &[u8]) -> R<Vec<u8>> {
        self.sign(msg)
    }
}

impl SigPublic for Ed448Pub {
    fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
        let Ok(sig) = <&[u8; ED_SIG_LEN]>::try_from(sig) else { return Ok(false) };
        Ok(self.0.verify(msg, &[], sig).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x448_and_ed448_roundtrip() {
        let kem = Ed448Rs.kem("X448").unwrap();
        let sk = kem.keygen().unwrap();
        let pk = kem.public(&sk.public_bytes().unwrap()).unwrap();
        let (ct, ss) = pk.encap().unwrap();
        assert_eq!((ct.len(), ss.len()), (56, 56));
        assert_eq!(sk.decap(&ct).unwrap(), ss);
        // Small-order peer key (u = 0) is rejected.
        assert!(sk.decap(&[0u8; 56]).is_err());

        let sig = Ed448Rs.sig("Ed448").unwrap();
        let k = sig.keygen().unwrap();
        let s = k.sign(b"m").unwrap();
        assert_eq!(s, k.sign(b"m").unwrap(), "Ed448 is deterministic");
        let p = sig.public(&k.public_bytes().unwrap()).unwrap();
        assert!(p.verify(b"m", &s).unwrap());
        assert!(!p.verify(b"x", &s).unwrap());
    }

    #[test]
    fn library_version_has_rev() {
        assert_eq!(Ed448Rs.library_version("Ed448"), "0.1.0 (63c5fe6)");
    }
}
