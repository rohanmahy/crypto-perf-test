//! RustCrypto backend: RustCrypto crates + x25519-dalek/ed25519-dalek + the `aegis` crate.
//! Pure Rust except `aegis` on native targets, which uses its bundled libaegis C code
//! (wasm32 builds use aegis's `pure-rust` feature).

#![allow(deprecated)] // ML-KEM / ML-DSA expanded-key import is deprecated upstream, but needed for vectors.

use crate::api::*;
use getrandom::{rand_core::UnwrapErr, SysRng};

pub struct RustCrypto;

fn rng() -> UnwrapErr<SysRng> {
    UnwrapErr(SysRng)
}

const NA: &[Na] = &[na(
    "sig",
    "P-256",
    "batch-verify",
    "p256/ecdsa crate has no batch verification API",
),
na("sig", "P-384", "batch-verify", "p384/ecdsa crate has no batch verification API"),
na("sig", "P-521", "batch-verify", "p521/ecdsa crate has no batch verification API"),
na("sig", "Ed448", "batch-verify", "ed448-goldilocks has no batch verification API"),
na("sig", "ML-DSA-44", "batch-verify", "ml-dsa crate has no batch verification API"),
na("sig", "ML-DSA-65", "batch-verify", "ml-dsa crate has no batch verification API"),
na("sig", "ML-DSA-87", "batch-verify", "ml-dsa crate has no batch verification API")];

macro_rules! ver {
    ($c:literal) => {
        concat!($c, " ", env!(concat!("CPT_VER_", $c)))
    };
}

fn crate_for(alg: &str) -> &'static str {
    match alg {
        "X25519" => concat!("x25519-dalek ", env!("CPT_VER_X25519_DALEK")),
        "Ed25519" => concat!("ed25519-dalek ", env!("CPT_VER_ED25519_DALEK")),
        "X448" => concat!("x448 ", env!("CPT_VER_X448")),
        "Ed448" => concat!("ed448-goldilocks ", env!("CPT_VER_ED448_GOLDILOCKS")),
        "P-256" => concat!("p256 ", env!("CPT_VER_P256")),
        "P-384" => concat!("p384 ", env!("CPT_VER_P384")),
        "P-521" => concat!("p521 ", env!("CPT_VER_P521")),
        "ML-KEM-768" | "ML-KEM-1024" => concat!("ml-kem ", env!("CPT_VER_ML_KEM")),
        "MLKEM768-P256" => concat!("ml-kem ", env!("CPT_VER_ML_KEM"), " + p256 ", env!("CPT_VER_P256"), " + sha3 ", env!("CPT_VER_SHA3")),
        "MLKEM768-X25519" => concat!("ml-kem ", env!("CPT_VER_ML_KEM"), " + x25519-dalek ", env!("CPT_VER_X25519_DALEK"), " + sha3 ", env!("CPT_VER_SHA3")),
        "MLKEM1024-P384" => concat!("ml-kem ", env!("CPT_VER_ML_KEM"), " + p384 ", env!("CPT_VER_P384"), " + sha3 ", env!("CPT_VER_SHA3")),
        "ML-DSA-44" | "ML-DSA-65" | "ML-DSA-87" => concat!("ml-dsa ", env!("CPT_VER_ML_DSA")),
        "AES-128-GCM" | "AES-256-GCM" => concat!("aes-gcm ", env!("CPT_VER_AES_GCM")),
        "ChaCha20-Poly1305" => concat!("chacha20poly1305 ", env!("CPT_VER_CHACHA20POLY1305")),
        a if a.starts_with("AEGIS") => concat!("aegis ", env!("CPT_VER_AEGIS")),
        "SHA-256" | "SHA-384" | "SHA-512" => concat!("sha2 ", env!("CPT_VER_SHA2")),
        "SHA3-256" | "SHA3-384" | "SHA3-512" => concat!("sha3 ", env!("CPT_VER_SHA3")),
        "HKDF-SHA256" | "HKDF-SHA384" => concat!("hkdf ", env!("CPT_VER_HKDF")),
        "SHAKE128" | "SHAKE256" => concat!("shake ", env!("CPT_VER_SHAKE")),
        _ => "unknown",
    }
}

const AEGIS_IMPL: &str = if cfg!(target_arch = "wasm32") { "pure-rust feature" } else { "bundled libaegis C" };

impl Backend for RustCrypto {
    fn name(&self) -> &'static str {
        "rustcrypto"
    }
    fn library_version(&self, alg: &str) -> String {
        crate_for(alg).to_string()
    }
    fn details(&self) -> Vec<String> {
        vec![
            format!(
                "crates: {}, {}, {}, {}, {}, {}, {}, {}, {}, {}",
                ver!("AES_GCM"),
                ver!("CHACHA20POLY1305"),
                ver!("SHA2"),
                ver!("SHA3"),
                ver!("SHAKE"),
                ver!("HKDF"),
                ver!("P256"),
                ver!("P384"),
                ver!("P521"),
                ver!("ML_KEM"),
            )
            .replace('_', "-")
            .to_lowercase(),
            format!(
                "crates: {}, {}, {}, {}, {}, {}",
                ver!("ML_DSA"),
                ver!("ED448_GOLDILOCKS"),
                ver!("X448"),
                ver!("X25519_DALEK"),
                ver!("ED25519_DALEK"),
                ver!("AEGIS"),
            )
            .replace('_', "-")
            .to_lowercase(),
            format!("aegis implementation: {AEGIS_IMPL}"),
            "RNG: getrandom SysRng (OS randomness per call)".into(),
            "ECDSA signing: RFC 6979 with added randomness (RandomizedSigner); ML-DSA signing: hedged".into(),
        ]
    }
    fn unsupported(&self) -> &'static [Na] {
        NA
    }
    fn import_notes(&self) -> &'static [&'static str] {
        &[]
    }

    fn kem(&self, alg: &str) -> R<Box<dyn Kem>> {
        Ok(match alg {
            "X25519" => Box::new(X25519Kem),
            "X448" => Box::new(X448Kem),
            "P-256" => Box::new(ecdh::P256Kem),
            "P-384" => Box::new(ecdh::P384Kem),
            "P-521" => Box::new(ecdh::P521Kem),
            "ML-KEM-768" => Box::new(mlkem::MlKem::<ml_kem::MlKem768>::default()),
            "ML-KEM-1024" => Box::new(mlkem::MlKem::<ml_kem::MlKem1024>::default()),
            _ => return unsupported(format!("unknown KEM {alg}")),
        })
    }

    fn sig(&self, alg: &str) -> R<Box<dyn Sig>> {
        Ok(match alg {
            "Ed25519" => Box::new(ed25519::Ed25519),
            "Ed448" => Box::new(ed448::Ed448),
            "P-256" => Box::new(ecdsa::P256Sig),
            "P-384" => Box::new(ecdsa::P384Sig),
            "P-521" => Box::new(ecdsa::P521Sig),
            "ML-DSA-44" => Box::new(mldsa::MlDsa::<ml_dsa::MlDsa44>::default()),
            "ML-DSA-65" => Box::new(mldsa::MlDsa::<ml_dsa::MlDsa65>::default()),
            "ML-DSA-87" => Box::new(mldsa::MlDsa::<ml_dsa::MlDsa87>::default()),
            _ => return unsupported(format!("unknown signature {alg}")),
        })
    }

    fn aead(&self, alg: &str) -> R<Box<dyn Aead>> {
        aead::get(alg)
    }

    fn hash(&self, alg: &str) -> R<Box<dyn Hash>> {
        use sha2::Digest;
        fn h<D: Digest + 'static>() -> Box<dyn Hash> {
            struct H<D>(std::marker::PhantomData<D>);
            impl<D: Digest> Hash for H<D> {
                fn hash(&self, msg: &[u8], out: &mut [u8]) -> R<()> {
                    out.copy_from_slice(&D::digest(msg));
                    Ok(())
                }
            }
            Box::new(H::<D>(std::marker::PhantomData))
        }
        Ok(match alg {
            "SHA-256" => h::<sha2::Sha256>(),
            "SHA-384" => h::<sha2::Sha384>(),
            "SHA-512" => h::<sha2::Sha512>(),
            "SHA3-256" => h::<sha3::Sha3_256>(),
            "SHA3-384" => h::<sha3::Sha3_384>(),
            "SHA3-512" => h::<sha3::Sha3_512>(),
            _ => return unsupported(format!("unknown hash {alg}")),
        })
    }

    fn hkdf(&self, alg: &str) -> R<Box<dyn Hkdf>> {
        struct K<D>(std::marker::PhantomData<D>);
        macro_rules! imp {
            ($d:ty) => {
                impl Hkdf for K<$d> {
                    fn derive(&self, salt: &[u8], ikm: &[u8], info: &[u8], out: &mut [u8]) -> R<()> {
                        hkdf::Hkdf::<$d>::new(Some(salt), ikm).expand(info, out).or_fail("hkdf expand")
                    }
                }
            };
        }
        imp!(sha2::Sha256);
        imp!(sha2::Sha384);
        Ok(match alg {
            "HKDF-SHA256" => Box::new(K::<sha2::Sha256>(std::marker::PhantomData)),
            "HKDF-SHA384" => Box::new(K::<sha2::Sha384>(std::marker::PhantomData)),
            _ => return unsupported(format!("unknown KDF {alg}")),
        })
    }

    fn xof(&self, alg: &str) -> R<Box<dyn Xof>> {
        use digest::{ExtendableOutput, Update};
        struct X<D>(std::marker::PhantomData<D>);
        impl<D: Default + Update + ExtendableOutput> Xof for X<D> {
            fn xof(&self, msg: &[u8], out: &mut [u8]) -> R<()> {
                let mut h = D::default();
                h.update(msg);
                h.finalize_xof_into(out);
                Ok(())
            }
        }
        Ok(match alg {
            "SHAKE128" => Box::new(X::<shake::Shake128>(std::marker::PhantomData)),
            "SHAKE256" => Box::new(X::<shake::Shake256>(std::marker::PhantomData)),
            _ => return unsupported(format!("unknown XOF {alg}")),
        })
    }
}

fn arr<const N: usize>(b: &[u8], what: &str) -> R<[u8; N]> {
    b.try_into().map_err(|_| Error::Failed(format!("{what}: expected {N} bytes, got {}", b.len())))
}

// ------------------------------------------------------------------ X25519 / X448

struct X25519Kem;
/// Private keys carry their public key, computed at creation (keygen produces a key pair).
struct X25519Priv(x25519_dalek::StaticSecret, [u8; 32]);
impl X25519Priv {
    fn new(s: x25519_dalek::StaticSecret) -> Self {
        let p = x25519_dalek::PublicKey::from(&s).to_bytes();
        X25519Priv(s, p)
    }
}
struct X25519Pub(x25519_dalek::PublicKey);

impl Kem for X25519Kem {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        Ok(Box::new(X25519Priv::new(x25519_dalek::StaticSecret::random_from_rng(&mut rng()))))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        Ok(Box::new(X25519Priv::new(x25519_dalek::StaticSecret::from(arr::<32>(sk, "X25519 sk")?))))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        Ok(Box::new(X25519Pub(x25519_dalek::PublicKey::from(arr::<32>(pk, "X25519 pk")?))))
    }
}

impl KemPrivate for X25519Priv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.1.to_vec())
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        let p = x25519_dalek::PublicKey::from(arr::<32>(ct, "X25519 ct")?);
        Ok(self.0.diffie_hellman(&p).to_bytes().to_vec())
    }
}

impl KemPublic for X25519Pub {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        let e = x25519_dalek::EphemeralSecret::random_from_rng(&mut rng());
        let ct = x25519_dalek::PublicKey::from(&e).to_bytes().to_vec();
        let ss = e.diffie_hellman(&self.0).to_bytes().to_vec();
        Ok((ct, ss))
    }
}

struct X448Kem;
struct X448Priv(x448::StaticSecret, [u8; 56]);
impl X448Priv {
    fn new(s: x448::StaticSecret) -> Self {
        let p = *x448::PublicKey::from(&s).as_bytes();
        X448Priv(s, p)
    }
}
struct X448Pub(x448::PublicKey);

impl Kem for X448Kem {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        Ok(Box::new(X448Priv::new(x448::StaticSecret::random_from_rng(&mut rng()))))
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        Ok(Box::new(X448Priv::new(x448::StaticSecret::from(arr::<56>(sk, "X448 sk")?))))
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        Ok(Box::new(X448Pub(x448::PublicKey::from_bytes(pk).or_fail("X448 pk rejected")?)))
    }
}

impl KemPrivate for X448Priv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.1.to_vec())
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        let p = x448::PublicKey::from_bytes(ct).or_fail("X448 ct rejected")?;
        Ok(self.0.diffie_hellman(&p).as_bytes().to_vec())
    }
}

impl KemPublic for X448Pub {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        let e = x448::StaticSecret::random_from_rng(&mut rng());
        let ct = x448::PublicKey::from(&e).as_bytes().to_vec();
        let ss = e.diffie_hellman(&self.0).as_bytes().to_vec();
        Ok((ct, ss))
    }
}

// ------------------------------------------------------------------ ECDH (P-curves)

mod ecdh {
    use super::*;

    macro_rules! ecdh_kem {
        ($kem:ident, $c:ident) => {
            pub struct $kem;
            struct Priv($c::SecretKey, Vec<u8>);
            impl Priv {
                fn new(s: $c::SecretKey) -> Self {
                    let p = enc(&s.public_key());
                    Priv(s, p)
                }
            }
            struct Pub($c::PublicKey);

            fn enc(p: &$c::PublicKey) -> Vec<u8> {
                use $c::elliptic_curve::sec1::ToSec1Point;
                p.to_sec1_point(false).as_bytes().to_vec()
            }

            impl Kem for $kem {
                fn keygen(&self) -> R<Box<dyn KemPrivate>> {
                    Ok(Box::new(Priv::new($c::SecretKey::random(&mut rng()))))
                }
                fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
                    Ok(Box::new(Priv::new($c::SecretKey::from_slice(sk).or_fail("scalar rejected")?)))
                }
                fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
                    Ok(Box::new(Pub($c::PublicKey::from_sec1_bytes(pk).or_fail("point rejected")?)))
                }
            }

            impl KemPrivate for Priv {
                fn public_bytes(&self) -> R<Vec<u8>> {
                    Ok(self.1.clone())
                }
                fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
                    let p = $c::PublicKey::from_sec1_bytes(ct).or_fail("point rejected")?;
                    let ss = $c::elliptic_curve::ecdh::diffie_hellman(self.0.to_nonzero_scalar(), p.as_affine());
                    Ok(ss.raw_secret_bytes().to_vec())
                }
            }

            impl KemPublic for Pub {
                fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
                    let e = $c::ecdh::EphemeralSecret::random(&mut rng());
                    let ct = enc(&e.public_key());
                    let ss = e.diffie_hellman(&self.0).raw_secret_bytes().to_vec();
                    Ok((ct, ss))
                }
            }
        };
    }

    mod p256m {
        use super::*;
        ecdh_kem!(P256Kem, p256);
    }
    mod p384m {
        use super::*;
        ecdh_kem!(P384Kem, p384);
    }
    mod p521m {
        use super::*;
        ecdh_kem!(P521Kem, p521);
    }
    pub use p256m::P256Kem;
    pub use p384m::P384Kem;
    pub use p521m::P521Kem;
}

// ------------------------------------------------------------------ ML-KEM

mod mlkem {
    use super::*;
    use ml_kem::{
        kem::{Decapsulate, Encapsulate, KeyExport},
        DecapsulationKey, EncapsulationKey, ExpandedKeyEncoding,
    };

    pub struct MlKem<P>(std::marker::PhantomData<P>);
    impl<P> Default for MlKem<P> {
        fn default() -> Self {
            MlKem(std::marker::PhantomData)
        }
    }

    macro_rules! imp {
        ($m:ident, $p:ty) => {
          mod $m {
            use super::*;
            struct Priv(DecapsulationKey<$p>);
            struct Pub(EncapsulationKey<$p>);
            impl Kem for MlKem<$p> {
                fn keygen(&self) -> R<Box<dyn KemPrivate>> {
                    use ml_kem::kem::Generate;
                    Ok(Box::new(Priv(DecapsulationKey::<$p>::generate_from_rng(&mut rng()))))
                }
                fn from_seed(&self, seed: &[u8]) -> R<Box<dyn KemPrivate>> {
                    let s = ml_kem::Seed::try_from(seed).or_fail("ML-KEM seed must be 64 bytes")?;
                    Ok(Box::new(Priv(DecapsulationKey::<$p>::from_seed(s))))
                }
                fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
                    let a = sk.try_into().or_fail("ML-KEM expanded dk length")?;
                    Ok(Box::new(Priv(DecapsulationKey::<$p>::from_expanded_bytes(&a).or_fail("expanded dk rejected")?)))
                }
                fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
                    let a = pk.try_into().or_fail("ML-KEM ek length")?;
                    Ok(Box::new(Pub(EncapsulationKey::<$p>::new(&a).or_fail("ek rejected")?)))
                }
            }

            impl KemPrivate for Priv {
                fn public_bytes(&self) -> R<Vec<u8>> {
                    Ok(self.0.encapsulation_key().to_bytes().to_vec())
                }
                fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
                    Ok(self.0.decapsulate_slice(ct).or_fail("ML-KEM ct length")?.to_vec())
                }
            }

            impl KemPublic for Pub {
                fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
                    let (ct, ss) = self.0.encapsulate_with_rng(&mut rng());
                    Ok((ct.to_vec(), ss.to_vec()))
                }
                fn encap_derand(&self, m: &[u8]) -> R<(Vec<u8>, Vec<u8>)> {
                    let m = ml_kem::B32::try_from(m).or_fail("ML-KEM m must be 32 bytes")?;
                    let (ct, ss) = self.0.encapsulate_deterministic(&m);
                    Ok((ct.to_vec(), ss.to_vec()))
                }
            }
          }
        };
    }
    imp!(k768, ml_kem::MlKem768);
    imp!(k1024, ml_kem::MlKem1024);
}

// ------------------------------------------------------------------ Ed25519

mod ed25519 {
    use super::*;
    use ed25519_dalek::{Signer, Verifier};

    pub struct Ed25519;
    struct Priv(ed25519_dalek::SigningKey);
    struct Pub(ed25519_dalek::VerifyingKey);
    struct Batch {
        msgs: Vec<Vec<u8>>,
        sigs: Vec<ed25519_dalek::Signature>,
        keys: Vec<ed25519_dalek::VerifyingKey>,
    }

    impl Sig for Ed25519 {
        fn keygen(&self) -> R<Box<dyn SigPrivate>> {
            Ok(Box::new(Priv(ed25519_dalek::SigningKey::generate(&mut rng()))))
        }
        fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
            Ok(Box::new(Priv(ed25519_dalek::SigningKey::from_bytes(&arr::<32>(sk, "Ed25519 sk")?))))
        }
        fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
            Ok(Box::new(Pub(ed25519_dalek::VerifyingKey::from_bytes(&arr::<32>(pk, "Ed25519 pk")?).or_fail("pk rejected")?)))
        }
        fn batch(&self, items: &[(Vec<u8>, Vec<u8>, Vec<u8>)]) -> R<Box<dyn SigBatch>> {
            let mut b = Batch { msgs: vec![], sigs: vec![], keys: vec![] };
            for (pk, m, s) in items {
                b.keys.push(ed25519_dalek::VerifyingKey::from_bytes(&arr::<32>(pk, "pk")?).or_fail("pk rejected")?);
                b.sigs.push(ed25519_dalek::Signature::from_bytes(&arr::<64>(s, "sig")?));
                b.msgs.push(m.clone());
            }
            Ok(Box::new(b))
        }
    }

    impl SigPrivate for Priv {
        fn public_bytes(&self) -> R<Vec<u8>> {
            Ok(self.0.verifying_key().to_bytes().to_vec())
        }
        fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
            Ok(self.0.sign(msg).to_bytes().to_vec())
        }
        fn sign_deterministic(&self, msg: &[u8]) -> R<Vec<u8>> {
            self.sign(msg)
        }
    }

    impl SigPublic for Pub {
        fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
            let s = ed25519_dalek::Signature::from_bytes(&arr::<64>(sig, "Ed25519 sig")?);
            Ok(self.0.verify(msg, &s).is_ok())
        }
    }

    impl SigBatch for Batch {
        fn verify(&self) -> R<bool> {
            let msgs: Vec<&[u8]> = self.msgs.iter().map(|m| m.as_slice()).collect();
            Ok(ed25519_dalek::verify_batch(&msgs, &self.sigs, &self.keys).is_ok())
        }
        fn len(&self) -> usize {
            self.sigs.len()
        }
    }
}

// ------------------------------------------------------------------ Ed448

mod ed448 {
    use super::*;
    use ed448_goldilocks::signature::{Signer, Verifier};
    use ed448_goldilocks::{Signature, SigningKey, VerifyingKey};

    pub struct Ed448;
    struct Priv(SigningKey);
    struct Pub(VerifyingKey);

    impl Sig for Ed448 {
        fn keygen(&self) -> R<Box<dyn SigPrivate>> {
            let mut sk = [0u8; 57];
            getrandom::fill(&mut sk).or_fail("getrandom")?;
            self.from_sk(&sk)
        }
        fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
            Ok(Box::new(Priv(SigningKey::try_from(sk).or_fail("Ed448 sk")?)))
        }
        fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
            let a = pk.try_into().or_fail("Ed448 pk length")?;
            Ok(Box::new(Pub(VerifyingKey::from_bytes(&a).or_fail("pk rejected")?)))
        }
    }

    impl SigPrivate for Priv {
        fn public_bytes(&self) -> R<Vec<u8>> {
            Ok(self.0.verifying_key().to_bytes().to_vec())
        }
        fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
            let s: Signature = self.0.try_sign(msg).or_fail("sign")?;
            Ok(s.to_bytes().to_vec())
        }
        fn sign_deterministic(&self, msg: &[u8]) -> R<Vec<u8>> {
            self.sign(msg)
        }
    }

    impl SigPublic for Pub {
        fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
            let Ok(s) = Signature::try_from(sig) else { return Ok(false) };
            Ok(self.0.verify(msg, &s).is_ok())
        }
    }
}

// ------------------------------------------------------------------ ECDSA

mod ecdsa {
    use super::*;

    macro_rules! ecdsa_sig {
        ($name:ident, $c:ident) => {
            pub struct $name;
            struct Priv($c::ecdsa::SigningKey);
            struct Pub($c::ecdsa::VerifyingKey);

            impl Sig for $name {
                fn keygen(&self) -> R<Box<dyn SigPrivate>> {
                    Ok(Box::new(Priv($c::ecdsa::SigningKey::random(&mut rng()))))
                }
                fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
                    Ok(Box::new(Priv($c::ecdsa::SigningKey::from_slice(sk).or_fail("scalar rejected")?)))
                }
                fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
                    Ok(Box::new(Pub($c::ecdsa::VerifyingKey::from_sec1_bytes(pk).or_fail("point rejected")?)))
                }
            }

            impl SigPrivate for Priv {
                fn public_bytes(&self) -> R<Vec<u8>> {
                    Ok(self.0.verifying_key().to_sec1_point(false).as_bytes().to_vec())
                }
                fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
                    use $c::ecdsa::signature::RandomizedSigner;
                    let s: $c::ecdsa::Signature = self.0.try_sign_with_rng(&mut rng(), msg).or_fail("sign")?;
                    Ok(s.to_bytes().to_vec())
                }
                fn sign_deterministic(&self, msg: &[u8]) -> R<Vec<u8>> {
                    use $c::ecdsa::signature::Signer;
                    let s: $c::ecdsa::Signature = self.0.try_sign(msg).or_fail("sign")?;
                    Ok(s.to_bytes().to_vec())
                }
            }

            impl SigPublic for Pub {
                fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
                    use $c::ecdsa::signature::Verifier;
                    let Ok(s) = $c::ecdsa::Signature::from_slice(sig) else { return Ok(false) };
                    Ok(self.0.verify(msg, &s).is_ok())
                }
            }
        };
    }

    mod p256m {
        use super::*;
        ecdsa_sig!(P256Sig, p256);
    }
    mod p384m {
        use super::*;
        ecdsa_sig!(P384Sig, p384);
    }
    mod p521m {
        use super::*;
        ecdsa_sig!(P521Sig, p521);
    }
    pub use p256m::P256Sig;
    pub use p384m::P384Sig;
    pub use p521m::P521Sig;
}

// ------------------------------------------------------------------ ML-DSA

mod mldsa {
    use super::*;
    use ml_dsa::{ExpandedSigningKey, MlDsaParams, Signature, VerifyingKey};

    pub struct MlDsa<P>(std::marker::PhantomData<P>);
    impl<P> Default for MlDsa<P> {
        fn default() -> Self {
            MlDsa(std::marker::PhantomData)
        }
    }
    struct Priv<P: MlDsaParams>(ExpandedSigningKey<P>);
    struct Pub<P: MlDsaParams>(VerifyingKey<P>);

    impl<P: MlDsaParams + 'static> Sig for MlDsa<P> {
        fn keygen(&self) -> R<Box<dyn SigPrivate>> {
            let mut seed = [0u8; 32];
            getrandom::fill(&mut seed).or_fail("getrandom")?;
            self.from_seed(&seed)
        }
        fn from_seed(&self, seed: &[u8]) -> R<Box<dyn SigPrivate>> {
            let s = ml_dsa::Seed::try_from(seed).or_fail("ML-DSA seed must be 32 bytes")?;
            Ok(Box::new(Priv(ExpandedSigningKey::<P>::from_seed(&s))))
        }
        fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
            let a = sk.try_into().or_fail("ML-DSA expanded sk length")?;
            Ok(Box::new(Priv(ExpandedSigningKey::<P>::from_expanded(&a))))
        }
        fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
            let a = pk.try_into().or_fail("ML-DSA pk length")?;
            Ok(Box::new(Pub(VerifyingKey::<P>::decode(&a))))
        }
    }

    impl<P: MlDsaParams> SigPrivate for Priv<P> {
        fn public_bytes(&self) -> R<Vec<u8>> {
            Ok(self.0.verifying_key().encode().to_vec())
        }
        fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
            Ok(self.0.sign_randomized(msg, &[], &mut rng()).or_fail("sign")?.encode().to_vec())
        }
        fn sign_deterministic(&self, msg: &[u8]) -> R<Vec<u8>> {
            Ok(self.0.sign_deterministic(msg, &[]).or_fail("sign")?.encode().to_vec())
        }
    }

    impl<P: MlDsaParams> SigPublic for Pub<P> {
        fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
            let Ok(s) = Signature::<P>::try_from(sig) else { return Ok(false) };
            Ok(self.0.verify_with_context(msg, &[], &s))
        }
    }
}

// ------------------------------------------------------------------ AEAD

mod aead {
    use super::*;
    use aes_gcm::aead::{inout::InOutBuf, AeadCore, AeadInOut, KeyInit};

    struct RcAead<A>(std::marker::PhantomData<A>);
    struct RcKey<A>(A);

    impl<A: KeyInit + AeadInOut + 'static> Aead for RcAead<A> {
        fn key(&self, key: &[u8]) -> R<Box<dyn AeadKey>> {
            Ok(Box::new(RcKey(A::new_from_slice(key).or_fail("key length")?)))
        }
    }

    impl<A: AeadInOut> AeadKey for RcKey<A> {
        fn seal(&self, nonce: &[u8], aad: &[u8], pt: &[u8], ct: &mut [u8], tag: &mut [u8]) -> R<()> {
            let n = aes_gcm::aead::Nonce::<A>::try_from(nonce).or_fail("nonce length")?;
            let buf = InOutBuf::new(pt, ct).or_fail("buffer length")?;
            let t = self.0.encrypt_inout_detached(&n, aad, buf).or_fail("encrypt")?;
            tag.copy_from_slice(&t);
            Ok(())
        }
        fn open(&self, nonce: &[u8], aad: &[u8], ct: &[u8], tag: &[u8], pt: &mut [u8]) -> R<bool> {
            let n = aes_gcm::aead::Nonce::<A>::try_from(nonce).or_fail("nonce length")?;
            let t = aes_gcm::aead::Tag::<A>::try_from(tag).or_fail("tag length")?;
            let buf = InOutBuf::new(ct, pt).or_fail("buffer length")?;
            Ok(self.0.decrypt_inout_detached(&n, aad, buf, &t).is_ok())
        }
    }

    fn _assert_core<A: AeadCore>() {}

    macro_rules! aegis_impl {
        ($name:ident, $m:ident, $t:ident, $kl:literal, $nl:literal) => {
            struct $name([u8; $kl]);
            impl AeadKey for $name {
                fn seal(&self, nonce: &[u8], aad: &[u8], pt: &[u8], ct: &mut [u8], tag: &mut [u8]) -> R<()> {
                    let n: [u8; $nl] = arr(nonce, "AEGIS nonce")?;
                    ct.copy_from_slice(pt);
                    let t = aegis::$m::$t::<16>::new(&self.0, &n).encrypt_in_place(ct, aad);
                    tag.copy_from_slice(&t);
                    Ok(())
                }
                fn open(&self, nonce: &[u8], aad: &[u8], ct: &[u8], tag: &[u8], pt: &mut [u8]) -> R<bool> {
                    let n: [u8; $nl] = arr(nonce, "AEGIS nonce")?;
                    let t: [u8; 16] = arr(tag, "AEGIS tag")?;
                    pt.copy_from_slice(ct);
                    Ok(aegis::$m::$t::<16>::new(&self.0, &n).decrypt_in_place(pt, &t, aad).is_ok())
                }
            }
        };
    }
    aegis_impl!(A128L, aegis128l, Aegis128L, 16, 16);
    aegis_impl!(A128X2, aegis128x2, Aegis128X2, 16, 16);
    aegis_impl!(A128X4, aegis128x4, Aegis128X4, 16, 16);
    aegis_impl!(A256, aegis256, Aegis256, 32, 32);
    aegis_impl!(A256X2, aegis256x2, Aegis256X2, 32, 32);
    aegis_impl!(A256X4, aegis256x4, Aegis256X4, 32, 32);

    struct AegisAead(&'static str);
    impl Aead for AegisAead {
        fn key(&self, key: &[u8]) -> R<Box<dyn AeadKey>> {
            Ok(match self.0 {
                "AEGIS-128L" => Box::new(A128L(arr(key, "key")?)),
                "AEGIS-128X2" => Box::new(A128X2(arr(key, "key")?)),
                "AEGIS-128X4" => Box::new(A128X4(arr(key, "key")?)),
                "AEGIS-256" => Box::new(A256(arr(key, "key")?)),
                "AEGIS-256X2" => Box::new(A256X2(arr(key, "key")?)),
                "AEGIS-256X4" => Box::new(A256X4(arr(key, "key")?)),
                _ => return unsupported("unknown AEGIS variant"),
            })
        }
    }

    pub fn get(alg: &str) -> R<Box<dyn Aead>> {
        Ok(match alg {
            "AES-128-GCM" => Box::new(RcAead::<aes_gcm::Aes128Gcm>(std::marker::PhantomData)),
            "AES-256-GCM" => Box::new(RcAead::<aes_gcm::Aes256Gcm>(std::marker::PhantomData)),
            "ChaCha20-Poly1305" => Box::new(RcAead::<chacha20poly1305::ChaCha20Poly1305>(std::marker::PhantomData)),
            "AEGIS-128L" => Box::new(AegisAead("AEGIS-128L")),
            "AEGIS-128X2" => Box::new(AegisAead("AEGIS-128X2")),
            "AEGIS-128X4" => Box::new(AegisAead("AEGIS-128X4")),
            "AEGIS-256" => Box::new(AegisAead("AEGIS-256")),
            "AEGIS-256X2" => Box::new(AegisAead("AEGIS-256X2")),
            "AEGIS-256X4" => Box::new(AegisAead("AEGIS-256X4")),
            _ => return unsupported(format!("unknown AEAD {alg}")),
        })
    }
}
