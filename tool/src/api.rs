//! Backend-neutral primitive traits.
//!
//! Every backend (library) implements [`Backend`], which hands out per-algorithm objects
//! ([`Kem`], [`Sig`], [`Aead`], [`Hash`], [`Hkdf`], [`Xof`]). Keys are imported or generated
//! once into opaque key objects so that parsing/expansion happens outside the timed region.
//!
//! Unsupported algorithm/operation pairs are declared explicitly in [`Backend::unsupported`]
//! with a human-readable reason; `cpt list` prints them and `cpt bench` skips them.
//! Missing *import* capabilities (e.g. "cannot import an ML-KEM seed") are signalled at runtime
//! with [`Error::Unsupported`] and show up as verify skips with that reason.

use std::fmt;

#[derive(Debug, Clone)]
pub enum Error {
    /// The library cannot do this (reason).
    Unsupported(String),
    /// The library reported an error / the input was rejected.
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported(s) => write!(f, "unsupported: {s}"),
            Error::Failed(s) => write!(f, "error: {s}"),
        }
    }
}

pub type R<T> = Result<T, Error>;

pub fn unsupported<T>(reason: impl Into<String>) -> R<T> {
    Err(Error::Unsupported(reason.into()))
}

pub fn failed<T>(msg: impl Into<String>) -> R<T> {
    Err(Error::Failed(msg.into()))
}

/// Convenience: map any `Debug` error into [`Error::Failed`].
pub trait OrFail<T> {
    fn or_fail(self, what: &str) -> R<T>;
}

impl<T, E: fmt::Debug> OrFail<T> for Result<T, E> {
    fn or_fail(self, what: &str) -> R<T> {
        self.map_err(|e| Error::Failed(format!("{what}: {e:?}")))
    }
}

impl<T> OrFail<T> for Option<T> {
    fn or_fail(self, what: &str) -> R<T> {
        self.ok_or_else(|| Error::Failed(what.to_string()))
    }
}

/// An explicitly declared unsupported (category, algorithm, operation) triple.
/// `op == "*"` means every operation of `alg` in that category.
#[derive(Debug, Clone, Copy)]
pub struct Na {
    pub category: &'static str,
    pub alg: &'static str,
    pub op: &'static str,
    pub reason: &'static str,
}

pub const fn na(category: &'static str, alg: &'static str, op: &'static str, reason: &'static str) -> Na {
    Na { category, alg, op, reason }
}

/// A library backend.
pub trait Backend: Sync {
    /// Backend id as used by `--backend` (`rustcrypto`, `aws-lc-rs`, `openssl`, `rind`).
    fn name(&self) -> &'static str;
    /// Library name for output records (`rustcrypto`, `aws-lc-rs`, `openssl`, `rind`).
    fn library(&self) -> &'static str {
        self.name()
    }
    /// Version string of the code implementing `alg` (runtime-detected where possible).
    fn library_version(&self, alg: &str) -> String;
    /// Free-form lines for `cpt list` (crates, versions, build details).
    fn details(&self) -> Vec<String>;
    /// Explicit N/A declarations.
    fn unsupported(&self) -> &'static [Na];
    /// Notes about key-import limitations that cause verify skips (for `cpt list`).
    fn import_notes(&self) -> &'static [&'static str] {
        &[]
    }

    fn kem(&self, alg: &str) -> R<Box<dyn Kem>>;
    fn sig(&self, alg: &str) -> R<Box<dyn Sig>>;
    fn aead(&self, alg: &str) -> R<Box<dyn Aead>>;
    fn hash(&self, alg: &str) -> R<Box<dyn Hash>>;
    fn hkdf(&self, alg: &str) -> R<Box<dyn Hkdf>>;
    fn xof(&self, alg: &str) -> R<Box<dyn Xof>>;
}

// ---------------------------------------------------------------- KEM

/// A KEM (ML-KEM, ECDH-as-KEM, or a hybrid).
pub trait Kem {
    /// Generate a key pair: the public key must be computed here (not lazily in
    /// `public_bytes`), so keygen timings are comparable across libraries.
    fn keygen(&self) -> R<Box<dyn KemPrivate>>;
    /// ML-KEM: 64-byte d||z. Hybrid: 32-byte seed. ECDH: not applicable.
    fn from_seed(&self, _seed: &[u8]) -> R<Box<dyn KemPrivate>> {
        unsupported("no seed import")
    }
    /// ECDH: raw private scalar/key. ML-KEM: FIPS 203 expanded decapsulation key.
    fn from_sk(&self, _sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        unsupported("no raw private-key import")
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>>;
}

pub trait KemPrivate {
    fn public_bytes(&self) -> R<Vec<u8>>;
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>>;
}

pub trait KemPublic {
    /// Returns `(ct, ss)`.
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)>;
    /// Deterministic encapsulation with explicit randomness (ML-KEM: m, 32 bytes).
    fn encap_derand(&self, _rand: &[u8]) -> R<(Vec<u8>, Vec<u8>)> {
        unsupported("no deterministic encapsulation API")
    }
}

// ---------------------------------------------------------------- signatures

pub trait Sig {
    /// Generate a key pair, including the public key (see `Kem::keygen`).
    fn keygen(&self) -> R<Box<dyn SigPrivate>>;
    /// ML-DSA: 32-byte xi.
    fn from_seed(&self, _seed: &[u8]) -> R<Box<dyn SigPrivate>> {
        unsupported("no seed import")
    }
    /// EdDSA: raw private key. ECDSA: big-endian scalar. ML-DSA: FIPS 204 expanded sk.
    fn from_sk(&self, _sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        unsupported("no raw private-key import")
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>>;
    /// Native batch verification over `(pk, msg, sig)` triples.
    fn batch(&self, _items: &[(Vec<u8>, Vec<u8>, Vec<u8>)]) -> R<Box<dyn SigBatch>> {
        unsupported("no native batch verification API")
    }
}

pub trait SigPrivate {
    fn public_bytes(&self) -> R<Vec<u8>>;
    /// Default signing mode (hedged/randomized for ML-DSA and ECDSA where the library allows;
    /// EdDSA is always deterministic). ECDSA output is fixed-length r||s.
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>>;
    /// Deterministic signing (ML-DSA rnd = 0^32; EdDSA = sign).
    fn sign_deterministic(&self, _msg: &[u8]) -> R<Vec<u8>> {
        unsupported("no deterministic signing API")
    }
}

pub trait SigPublic {
    /// Ok(true) = valid, Ok(false) = invalid signature, Err = could not run.
    fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool>;
}

pub trait SigBatch {
    fn verify(&self) -> R<bool>;
    fn len(&self) -> usize;
}

// ---------------------------------------------------------------- AEAD

pub trait Aead {
    fn key(&self, key: &[u8]) -> R<Box<dyn AeadKey>>;
}

pub trait AeadKey {
    /// Encrypt `pt` into `ct` (same length) and write the 16-byte tag.
    fn seal(&self, nonce: &[u8], aad: &[u8], pt: &[u8], ct: &mut [u8], tag: &mut [u8]) -> R<()>;
    /// Decrypt into `pt`; Ok(false) on authentication failure.
    fn open(&self, nonce: &[u8], aad: &[u8], ct: &[u8], tag: &[u8], pt: &mut [u8]) -> R<bool>;
}

// ---------------------------------------------------------------- hash / KDF

pub trait Hash {
    /// `out.len()` is the digest length.
    fn hash(&self, msg: &[u8], out: &mut [u8]) -> R<()>;
}

pub trait Hkdf {
    /// HKDF extract-then-expand, `out.len()` = L.
    fn derive(&self, salt: &[u8], ikm: &[u8], info: &[u8], out: &mut [u8]) -> R<()>;
}

pub trait Xof {
    /// SHAKE: absorb `msg`, squeeze `out.len()` bytes.
    fn xof(&self, msg: &[u8], out: &mut [u8]) -> R<()>;
}
