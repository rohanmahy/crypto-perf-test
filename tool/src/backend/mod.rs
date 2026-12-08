//! Library backends, one module per library, each behind its cargo feature.

use crate::api::*;

#[cfg(feature = "rustcrypto")]
pub mod rustcrypto;

#[cfg(feature = "aws-lc-rs")]
pub mod aws_lc;

#[cfg(feature = "openssl")]
pub mod openssl;

#[cfg(feature = "rind")]
pub mod rind;

#[cfg(feature = "p384-rs")]
pub mod p384_rs;

#[cfg(feature = "ed448-rs")]
pub mod ed448_rs;

/// All backends compiled into this binary.
pub fn all() -> Vec<&'static dyn Backend> {
    #[allow(unused_mut)]
    let mut v: Vec<&'static dyn Backend> = Vec::new();
    #[cfg(feature = "rustcrypto")]
    v.push(&rustcrypto::RustCrypto);
    #[cfg(feature = "aws-lc-rs")]
    v.push(&aws_lc::AwsLc);
    #[cfg(feature = "openssl")]
    v.push(&openssl::OpenSsl);
    #[cfg(feature = "rind")]
    v.push(&rind::Rind);
    #[cfg(feature = "p384-rs")]
    v.push(&p384_rs::P384Rs);
    #[cfg(feature = "ed448-rs")]
    v.push(&ed448_rs::Ed448Rs);
    v
}

pub fn find(name: &str) -> Option<&'static dyn Backend> {
    all().into_iter().find(|b| b.name() == name)
}

/// KEM factory: hybrids are built generically from the backend's primitives (`hybrid.rs`);
/// everything else comes from the backend itself.
pub fn kem(b: &dyn Backend, alg: &str) -> R<Box<dyn Kem>> {
    if crate::alg::is_hybrid(alg) {
        if let Some(r) = crate::alg::support(b, "kem", alg, "keygen") {
            return unsupported(r);
        }
        crate::hybrid::new(b, alg)
    } else {
        b.kem(alg)
    }
}
