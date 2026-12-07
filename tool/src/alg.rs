//! Algorithm identifiers (SPEC.md), their categories, operations and parameters.

use crate::api::{Backend, Na};
use crate::hybrid;

pub const CATEGORIES: &[&str] = &["kem", "sig", "aead", "hash", "kdf"];

pub const KEM_ALGS: &[&str] = &[
    "X25519", "X448", "P-256", "P-384", "P-521", "ML-KEM-768", "ML-KEM-1024", "MLKEM768-P256",
    "MLKEM768-X25519", "MLKEM1024-P384",
];
pub const SIG_ALGS: &[&str] =
    &["Ed25519", "Ed448", "P-256", "P-384", "P-521", "ML-DSA-44", "ML-DSA-65", "ML-DSA-87"];
pub const AEAD_ALGS: &[&str] = &[
    "AES-128-GCM", "AES-256-GCM", "ChaCha20-Poly1305", "AEGIS-128L", "AEGIS-256", "AEGIS-128X2",
    "AEGIS-128X4", "AEGIS-256X2", "AEGIS-256X4",
];
pub const HASH_ALGS: &[&str] = &["SHA-256", "SHA-384", "SHA-512", "SHA3-256", "SHA3-384", "SHA3-512"];
pub const KDF_ALGS: &[&str] = &["HKDF-SHA256", "HKDF-SHA384", "SHAKE128", "SHAKE256"];

pub const KEM_OPS: &[&str] = &["keygen", "encap", "decap"];
pub const SIG_OPS: &[&str] = &["keygen", "sign", "verify", "batch-verify"];
pub const AEAD_OPS: &[&str] = &["encrypt", "decrypt"];
pub const HASH_OPS: &[&str] = &["hash"];
pub const KDF_OPS: &[&str] = &["derive"];

pub fn algs(category: &str) -> &'static [&'static str] {
    match category {
        "kem" => KEM_ALGS,
        "sig" => SIG_ALGS,
        "aead" => AEAD_ALGS,
        "hash" => HASH_ALGS,
        "kdf" => KDF_ALGS,
        _ => &[],
    }
}

pub fn ops(category: &str) -> &'static [&'static str] {
    match category {
        "kem" => KEM_OPS,
        "sig" => SIG_OPS,
        "aead" => AEAD_OPS,
        "hash" => HASH_OPS,
        "kdf" => KDF_OPS,
        _ => &[],
    }
}

pub fn is_hybrid(alg: &str) -> bool {
    matches!(alg, "MLKEM768-P256" | "MLKEM768-X25519" | "MLKEM1024-P384")
}

/// AEAD (key length, nonce length). Tags are always 16 bytes.
pub fn aead_params(alg: &str) -> (usize, usize) {
    match alg {
        "AES-128-GCM" => (16, 12),
        "AES-256-GCM" | "ChaCha20-Poly1305" => (32, 12),
        "AEGIS-128L" | "AEGIS-128X2" | "AEGIS-128X4" => (16, 16),
        "AEGIS-256" | "AEGIS-256X2" | "AEGIS-256X4" => (32, 32),
        _ => (0, 0),
    }
}

pub const TAG_LEN: usize = 16;

pub fn hash_len(alg: &str) -> usize {
    match alg {
        "SHA-256" | "SHA3-256" => 32,
        "SHA-384" | "SHA3-384" => 48,
        "SHA-512" | "SHA3-512" => 64,
        _ => 0,
    }
}

/// Support status of (alg, op) for a backend: `None` = supported, `Some(reason)` = N/A.
pub fn support(b: &dyn Backend, category: &str, alg: &str, op: &str) -> Option<String> {
    if let Some(r) = declared(b.unsupported(), category, alg, op) {
        return Some(r.to_string());
    }
    if category == "kem" && is_hybrid(alg) {
        return hybrid::derived_support(b, alg, op);
    }
    None
}

/// Look up an explicit N/A declaration.
pub fn declared(table: &'static [Na], category: &str, alg: &str, op: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|n| n.category == category && n.alg == alg && (n.op == op || n.op == "*"))
        .map(|n| n.reason)
}
