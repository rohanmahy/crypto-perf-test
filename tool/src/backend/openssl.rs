//! OpenSSL backend: the libcrypto found through `OPENSSL_DIR` (one build per OpenSSL version).
//!
//! The `openssl`/`openssl-sys` crates provide linking, initialisation and error-queue access;
//! all crypto goes through the provider-era EVP APIs, declared directly below with opaque
//! pointers (the crates do not wrap ML-KEM/ML-DSA, EVP_PKEY_encapsulate/decapsulate,
//! OSSL_PARAM key import, EVP_PKEY_sign_message_init, or SHAKE output lengths).
//!
//! Fetch costs are kept out of the timed region: EVP_MD / EVP_CIPHER / EVP_KDF / EVP_SIGNATURE
//! objects are fetched explicitly once per algorithm object, and EVP_PKEY_CTX / EVP_MD_CTX /
//! EVP_CIPHER_CTX objects are created and initialised once per key object and reused.

#![allow(clippy::upper_case_acronyms)]

use crate::api::*;
use crate::util::ecdsa_sig;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
use std::ptr::{null, null_mut};

pub struct OpenSsl;

type P = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct OsslParam {
    key: *const c_char,
    data_type: c_uint,
    data: *mut c_void,
    data_size: usize,
    return_size: usize,
}

const OSSL_PARAM_INTEGER: c_uint = 1;
const OSSL_PARAM_UTF8_STRING: c_uint = 4;
const OSSL_PARAM_OCTET_STRING: c_uint = 5;
const OSSL_PARAM_UNMODIFIED: usize = usize::MAX;

const EVP_PKEY_PUBLIC_KEY: c_int = 0x86;
const EVP_PKEY_KEYPAIR: c_int = 0x87;

const EVP_CTRL_AEAD_GET_TAG: c_int = 0x10;
const EVP_CTRL_AEAD_SET_TAG: c_int = 0x11;
const OPENSSL_VERSION_STRING: c_int = 6;

#[allow(clashing_extern_declarations)]
extern "C" {
    fn OpenSSL_version(t: c_int) -> *const c_char;

    fn EVP_PKEY_free(k: P);
    fn EVP_PKEY_CTX_free(c: P);
    fn EVP_PKEY_CTX_new_from_name(lib: P, name: *const c_char, propq: *const c_char) -> P;
    fn EVP_PKEY_CTX_new_from_pkey(lib: P, k: P, propq: *const c_char) -> P;
    fn EVP_PKEY_CTX_set_params(c: P, params: *const OsslParam) -> c_int;
    fn EVP_PKEY_fromdata_init(c: P) -> c_int;
    fn EVP_PKEY_fromdata(c: P, k: *mut P, selection: c_int, params: *const OsslParam) -> c_int;
    fn EVP_PKEY_keygen_init(c: P) -> c_int;
    fn EVP_PKEY_generate(c: P, k: *mut P) -> c_int;
    fn EVP_PKEY_get_octet_string_param(k: P, name: *const c_char, buf: *mut u8, max: usize, out: *mut usize) -> c_int;
    fn EVP_PKEY_new_raw_private_key_ex(lib: P, name: *const c_char, propq: *const c_char, k: *const u8, l: usize) -> P;
    fn EVP_PKEY_new_raw_public_key_ex(lib: P, name: *const c_char, propq: *const c_char, k: *const u8, l: usize) -> P;
    fn EVP_PKEY_get_size(k: P) -> c_int;

    fn EVP_PKEY_derive_init(c: P) -> c_int;
    fn EVP_PKEY_derive_set_peer(c: P, peer: P) -> c_int;
    fn EVP_PKEY_derive(c: P, out: *mut u8, len: *mut usize) -> c_int;

    fn EVP_PKEY_encapsulate_init(c: P, params: *const OsslParam) -> c_int;
    fn EVP_PKEY_encapsulate(c: P, wrapped: *mut u8, wlen: *mut usize, gen: *mut u8, glen: *mut usize) -> c_int;
    fn EVP_PKEY_decapsulate_init(c: P, params: *const OsslParam) -> c_int;
    fn EVP_PKEY_decapsulate(c: P, out: *mut u8, olen: *mut usize, wrapped: *const u8, wlen: usize) -> c_int;

    fn EVP_SIGNATURE_fetch(lib: P, alg: *const c_char, propq: *const c_char) -> P;
    fn EVP_SIGNATURE_free(s: P);
    fn EVP_PKEY_sign_message_init(c: P, alg: P, params: *const OsslParam) -> c_int;
    fn EVP_PKEY_sign(c: P, sig: *mut u8, siglen: *mut usize, tbs: *const u8, tbslen: usize) -> c_int;
    fn EVP_PKEY_verify_message_init(c: P, alg: P, params: *const OsslParam) -> c_int;
    fn EVP_PKEY_verify(c: P, sig: *const u8, siglen: usize, tbs: *const u8, tbslen: usize) -> c_int;

    fn EVP_MD_fetch(lib: P, alg: *const c_char, propq: *const c_char) -> P;
    fn EVP_MD_free(m: P);
    fn EVP_MD_CTX_new() -> P;
    fn EVP_MD_CTX_free(c: P);
    fn EVP_DigestInit_ex2(c: P, md: P, params: *const OsslParam) -> c_int;
    fn EVP_DigestUpdate(c: P, d: *const c_void, n: usize) -> c_int;
    fn EVP_DigestFinal_ex(c: P, out: *mut u8, n: *mut c_uint) -> c_int;
    fn EVP_DigestFinalXOF(c: P, out: *mut u8, n: usize) -> c_int;

    fn EVP_CIPHER_fetch(lib: P, alg: *const c_char, propq: *const c_char) -> P;
    fn EVP_CIPHER_free(c: P);
    fn EVP_CIPHER_CTX_new() -> P;
    fn EVP_CIPHER_CTX_free(c: P);
    fn EVP_CIPHER_CTX_ctrl(c: P, t: c_int, arg: c_int, ptr: *mut c_void) -> c_int;
    fn EVP_EncryptInit_ex2(c: P, ci: P, key: *const u8, iv: *const u8, params: *const OsslParam) -> c_int;
    fn EVP_EncryptUpdate(c: P, out: *mut u8, outl: *mut c_int, inp: *const u8, inl: c_int) -> c_int;
    fn EVP_EncryptFinal_ex(c: P, out: *mut u8, outl: *mut c_int) -> c_int;
    fn EVP_DecryptInit_ex2(c: P, ci: P, key: *const u8, iv: *const u8, params: *const OsslParam) -> c_int;
    fn EVP_DecryptUpdate(c: P, out: *mut u8, outl: *mut c_int, inp: *const u8, inl: c_int) -> c_int;
    fn EVP_DecryptFinal_ex(c: P, out: *mut u8, outl: *mut c_int) -> c_int;

    fn EVP_KDF_fetch(lib: P, alg: *const c_char, propq: *const c_char) -> P;
    fn EVP_KDF_free(k: P);
    fn EVP_KDF_CTX_new(k: P) -> P;
    fn EVP_KDF_CTX_free(c: P);
    fn EVP_KDF_CTX_set_params(c: P, params: *const OsslParam) -> c_int;
    fn EVP_KDF_derive(c: P, out: *mut u8, n: usize, params: *const OsslParam) -> c_int;

    fn EC_GROUP_new_by_curve_name(nid: c_int) -> P;
    fn EC_GROUP_free(g: P);
    fn EC_POINT_new(g: P) -> P;
    fn EC_POINT_free(p: P);
    fn EC_POINT_mul(g: P, r: P, n: P, q: P, m: P, ctx: P) -> c_int;
    fn EC_POINT_point2oct(g: P, p: P, form: c_int, buf: *mut u8, len: usize, ctx: P) -> usize;
    fn BN_bin2bn(s: *const u8, len: c_int, ret: P) -> P;
    fn BN_free(b: P);
}

// ------------------------------------------------------------------ helpers

fn ossl_err(what: &str) -> Error {
    let st = openssl::error::ErrorStack::get();
    Error::Failed(format!("{what}: {st}"))
}

fn ok(rc: c_int, what: &str) -> R<()> {
    if rc > 0 {
        Ok(())
    } else {
        Err(ossl_err(what))
    }
}

fn nn(p: P, what: &str) -> R<P> {
    if p.is_null() {
        Err(ossl_err(what))
    } else {
        Ok(p)
    }
}

fn clear_errors() {
    let _ = openssl::error::ErrorStack::get();
}

fn p_octet(key: &'static CStr, data: &[u8]) -> OsslParam {
    OsslParam {
        key: key.as_ptr(),
        data_type: OSSL_PARAM_OCTET_STRING,
        data: data.as_ptr() as *mut c_void,
        data_size: data.len(),
        return_size: OSSL_PARAM_UNMODIFIED,
    }
}

fn p_utf8(key: &'static CStr, s: &'static CStr) -> OsslParam {
    OsslParam {
        key: key.as_ptr(),
        data_type: OSSL_PARAM_UTF8_STRING,
        data: s.as_ptr() as *mut c_void,
        data_size: s.to_bytes().len(),
        return_size: OSSL_PARAM_UNMODIFIED,
    }
}

fn p_int(key: &'static CStr, v: &c_int) -> OsslParam {
    OsslParam {
        key: key.as_ptr(),
        data_type: OSSL_PARAM_INTEGER,
        data: v as *const c_int as *mut c_void,
        data_size: std::mem::size_of::<c_int>(),
        return_size: OSSL_PARAM_UNMODIFIED,
    }
}

const P_END: OsslParam =
    OsslParam { key: null(), data_type: 0, data: null_mut(), data_size: 0, return_size: 0 };

macro_rules! owned {
    ($name:ident, $free:ident) => {
        struct $name(P);
        impl Drop for $name {
            fn drop(&mut self) {
                unsafe { $free(self.0) }
            }
        }
    };
}
owned!(Pkey, EVP_PKEY_free);
owned!(PkeyCtx, EVP_PKEY_CTX_free);
owned!(SigAlg, EVP_SIGNATURE_free);
owned!(Md, EVP_MD_free);
owned!(MdCtx, EVP_MD_CTX_free);
owned!(Cipher, EVP_CIPHER_free);
owned!(CipherCtx, EVP_CIPHER_CTX_free);
owned!(Kdf, EVP_KDF_free);
owned!(KdfCtx, EVP_KDF_CTX_free);

impl Pkey {
    fn octet(&self, name: &'static CStr) -> R<Vec<u8>> {
        let mut len = 0usize;
        unsafe {
            ok(EVP_PKEY_get_octet_string_param(self.0, name.as_ptr(), null_mut(), 0, &mut len), "get param size")?;
            let mut v = vec![0u8; len];
            ok(EVP_PKEY_get_octet_string_param(self.0, name.as_ptr(), v.as_mut_ptr(), len, &mut len), "get param")?;
            v.truncate(len);
            Ok(v)
        }
    }
    fn ctx(&self) -> R<PkeyCtx> {
        Ok(PkeyCtx(nn(unsafe { EVP_PKEY_CTX_new_from_pkey(null_mut(), self.0, null()) }, "EVP_PKEY_CTX_new_from_pkey")?))
    }
    fn public(&self) -> R<Vec<u8>> {
        self.octet(c"pub")
    }
}

fn fromdata(name: &CStr, selection: c_int, params: &[OsslParam]) -> R<Pkey> {
    unsafe {
        let ctx = PkeyCtx(nn(EVP_PKEY_CTX_new_from_name(null_mut(), name.as_ptr(), null()), "EVP_PKEY_CTX_new_from_name")?);
        ok(EVP_PKEY_fromdata_init(ctx.0), "EVP_PKEY_fromdata_init")?;
        let mut k: P = null_mut();
        ok(EVP_PKEY_fromdata(ctx.0, &mut k, selection, params.as_ptr()), "EVP_PKEY_fromdata")?;
        Ok(Pkey(nn(k, "EVP_PKEY_fromdata")?))
    }
}

/// A key-generation context initialised once (name + optional EC group).
struct KeyGen(PkeyCtx);

impl KeyGen {
    fn new(name: &CStr, group: Option<&'static CStr>) -> R<KeyGen> {
        unsafe {
            let ctx = PkeyCtx(nn(EVP_PKEY_CTX_new_from_name(null_mut(), name.as_ptr(), null()), "EVP_PKEY_CTX_new_from_name")?);
            ok(EVP_PKEY_keygen_init(ctx.0), "EVP_PKEY_keygen_init")?;
            if let Some(g) = group {
                let ps = [p_utf8(c"group", g), P_END];
                ok(EVP_PKEY_CTX_set_params(ctx.0, ps.as_ptr()), "set group")?;
            }
            Ok(KeyGen(ctx))
        }
    }
    fn generate(&self) -> R<Pkey> {
        let mut k: P = null_mut();
        unsafe { ok(EVP_PKEY_generate(self.0 .0, &mut k), "EVP_PKEY_generate")? };
        Ok(Pkey(k))
    }
}

fn version_string() -> String {
    unsafe {
        let p = OpenSSL_version(OPENSSL_VERSION_STRING);
        if p.is_null() {
            return "unknown".into();
        }
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

fn full_version() -> String {
    unsafe {
        let p = OpenSSL_version(0);
        if p.is_null() {
            return "unknown".into();
        }
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

// ------------------------------------------------------------------ backend

const NA: &[Na] = &[
    na("aead", "AEGIS-128L", "*", "OpenSSL has no AEGIS implementation"),
    na("aead", "AEGIS-256", "*", "OpenSSL has no AEGIS implementation"),
    na("aead", "AEGIS-128X2", "*", "OpenSSL has no AEGIS implementation"),
    na("aead", "AEGIS-128X4", "*", "OpenSSL has no AEGIS implementation"),
    na("aead", "AEGIS-256X2", "*", "OpenSSL has no AEGIS implementation"),
    na("aead", "AEGIS-256X4", "*", "OpenSSL has no AEGIS implementation"),
    na("sig", "Ed25519", "batch-verify", "OpenSSL has no batch signature verification API"),
    na("sig", "Ed448", "batch-verify", "OpenSSL has no batch signature verification API"),
    na("sig", "P-256", "batch-verify", "OpenSSL has no batch signature verification API"),
    na("sig", "P-384", "batch-verify", "OpenSSL has no batch signature verification API"),
    na("sig", "P-521", "batch-verify", "OpenSSL has no batch signature verification API"),
    na("sig", "ML-DSA-44", "batch-verify", "OpenSSL has no batch signature verification API"),
    na("sig", "ML-DSA-65", "batch-verify", "OpenSSL has no batch signature verification API"),
    na("sig", "ML-DSA-87", "batch-verify", "OpenSSL has no batch signature verification API"),
];

impl Backend for OpenSsl {
    fn name(&self) -> &'static str {
        "openssl"
    }
    fn library_version(&self, _alg: &str) -> String {
        version_string()
    }
    fn details(&self) -> Vec<String> {
        openssl_sys::init();
        vec![
            format!("runtime library: {} (OpenSSL_version)", full_version()),
            format!(
                "crates: openssl {}, openssl-sys {} (+ direct EVP FFI)",
                env!("CPT_VER_OPENSSL"),
                env!("CPT_VER_OPENSSL_SYS")
            ),
            "algorithms fetched explicitly once (EVP_MD/CIPHER/KDF/SIGNATURE_fetch); PKEY/MD/CIPHER contexts \
             created once per key and reused; sign/verify re-run EVP_PKEY_{sign,verify}_message_init per message"
                .into(),
            "ECDSA/ML-DSA signing: library default (random k / hedged); ML-DSA deterministic signing via the \
             \"deterministic\" param; ML-KEM deterministic encapsulation via the \"ikme\" param"
                .into(),
            "EC private-key import: EVP_PKEY_fromdata(group, priv, pub) with pub = priv*G computed via EC_POINT_mul"
                .into(),
        ]
    }
    fn unsupported(&self) -> &'static [Na] {
        NA
    }

    fn kem(&self, alg: &str) -> R<Box<dyn Kem>> {
        openssl_sys::init();
        Ok(match alg {
            "X25519" => Box::new(Ecdh::new(Curve::X(c"X25519"))?),
            "X448" => Box::new(Ecdh::new(Curve::X(c"X448"))?),
            "P-256" => Box::new(Ecdh::new(Curve::Ec(c"P-256", NID_P256, 32))?),
            "P-384" => Box::new(Ecdh::new(Curve::Ec(c"P-384", NID_P384, 48))?),
            "P-521" => Box::new(Ecdh::new(Curve::Ec(c"P-521", NID_P521, 66))?),
            "ML-KEM-768" => Box::new(MlKem::new(c"ML-KEM-768")?),
            "ML-KEM-1024" => Box::new(MlKem::new(c"ML-KEM-1024")?),
            _ => return unsupported(format!("unknown KEM {alg}")),
        })
    }

    fn sig(&self, alg: &str) -> R<Box<dyn Sig>> {
        openssl_sys::init();
        let (kt, sa, kind) = match alg {
            "Ed25519" => (Curve::X(c"ED25519"), c"ED25519", SigKind::Ed),
            "Ed448" => (Curve::X(c"ED448"), c"ED448", SigKind::Ed),
            "P-256" => (Curve::Ec(c"P-256", NID_P256, 32), c"ECDSA-SHA256", SigKind::Ecdsa(32)),
            "P-384" => (Curve::Ec(c"P-384", NID_P384, 48), c"ECDSA-SHA384", SigKind::Ecdsa(48)),
            "P-521" => (Curve::Ec(c"P-521", NID_P521, 66), c"ECDSA-SHA512", SigKind::Ecdsa(66)),
            "ML-DSA-44" => (Curve::X(c"ML-DSA-44"), c"ML-DSA-44", SigKind::MlDsa),
            "ML-DSA-65" => (Curve::X(c"ML-DSA-65"), c"ML-DSA-65", SigKind::MlDsa),
            "ML-DSA-87" => (Curve::X(c"ML-DSA-87"), c"ML-DSA-87", SigKind::MlDsa),
            _ => return unsupported(format!("unknown signature {alg}")),
        };
        Ok(Box::new(Signer::new(kt, sa, kind)?))
    }

    fn aead(&self, alg: &str) -> R<Box<dyn Aead>> {
        openssl_sys::init();
        let name = match alg {
            "AES-128-GCM" => c"AES-128-GCM",
            "AES-256-GCM" => c"AES-256-GCM",
            "ChaCha20-Poly1305" => c"ChaCha20-Poly1305",
            _ => return unsupported("OpenSSL has no AEGIS implementation"),
        };
        let c = Cipher(nn(unsafe { EVP_CIPHER_fetch(null_mut(), name.as_ptr(), null()) }, "EVP_CIPHER_fetch")?);
        Ok(Box::new(OsslAead(std::rc::Rc::new(c))))
    }

    fn hash(&self, alg: &str) -> R<Box<dyn Hash>> {
        openssl_sys::init();
        let name = match alg {
            "SHA-256" => c"SHA256",
            "SHA-384" => c"SHA384",
            "SHA-512" => c"SHA512",
            "SHA3-256" => c"SHA3-256",
            "SHA3-384" => c"SHA3-384",
            "SHA3-512" => c"SHA3-512",
            _ => return unsupported(format!("unknown hash {alg}")),
        };
        Ok(Box::new(Digest::new(name, false)?))
    }

    fn hkdf(&self, alg: &str) -> R<Box<dyn Hkdf>> {
        openssl_sys::init();
        let md = match alg {
            "HKDF-SHA256" => c"SHA256",
            "HKDF-SHA384" => c"SHA384",
            _ => return unsupported(format!("unknown KDF {alg}")),
        };
        unsafe {
            let k = Kdf(nn(EVP_KDF_fetch(null_mut(), c"HKDF".as_ptr(), null()), "EVP_KDF_fetch")?);
            let ctx = KdfCtx(nn(EVP_KDF_CTX_new(k.0), "EVP_KDF_CTX_new")?);
            let ps = [p_utf8(c"digest", md), P_END];
            ok(EVP_KDF_CTX_set_params(ctx.0, ps.as_ptr()), "set HKDF digest")?;
            Ok(Box::new(OsslHkdf { _k: k, ctx }))
        }
    }

    fn xof(&self, alg: &str) -> R<Box<dyn Xof>> {
        openssl_sys::init();
        let name = match alg {
            "SHAKE128" => c"SHAKE128",
            "SHAKE256" => c"SHAKE256",
            _ => return unsupported(format!("unknown XOF {alg}")),
        };
        Ok(Box::new(Digest::new(name, true)?))
    }
}

// ------------------------------------------------------------------ hash / XOF / HKDF

struct Digest {
    md: Md,
    ctx: MdCtx,
    xof: bool,
}

impl Digest {
    fn new(name: &CStr, xof: bool) -> R<Digest> {
        unsafe {
            let md = Md(nn(EVP_MD_fetch(null_mut(), name.as_ptr(), null()), "EVP_MD_fetch")?);
            let ctx = MdCtx(nn(EVP_MD_CTX_new(), "EVP_MD_CTX_new")?);
            Ok(Digest { md, ctx, xof })
        }
    }
    fn run(&self, msg: &[u8], out: &mut [u8]) -> R<()> {
        unsafe {
            ok(EVP_DigestInit_ex2(self.ctx.0, self.md.0, null()), "EVP_DigestInit_ex2")?;
            ok(EVP_DigestUpdate(self.ctx.0, msg.as_ptr() as *const c_void, msg.len()), "EVP_DigestUpdate")?;
            if self.xof {
                ok(EVP_DigestFinalXOF(self.ctx.0, out.as_mut_ptr(), out.len()), "EVP_DigestFinalXOF")
            } else {
                let mut n: c_uint = 0;
                ok(EVP_DigestFinal_ex(self.ctx.0, out.as_mut_ptr(), &mut n), "EVP_DigestFinal_ex")?;
                if n as usize != out.len() {
                    return failed("digest length mismatch");
                }
                Ok(())
            }
        }
    }
}

impl Hash for Digest {
    fn hash(&self, msg: &[u8], out: &mut [u8]) -> R<()> {
        self.run(msg, out)
    }
}

impl Xof for Digest {
    fn xof(&self, msg: &[u8], out: &mut [u8]) -> R<()> {
        self.run(msg, out)
    }
}

struct OsslHkdf {
    _k: Kdf,
    ctx: KdfCtx,
}

impl Hkdf for OsslHkdf {
    fn derive(&self, salt: &[u8], ikm: &[u8], info: &[u8], out: &mut [u8]) -> R<()> {
        // salt/key/info are replaced on every call; the digest was set once at creation.
        let ps = [p_octet(c"salt", salt), p_octet(c"key", ikm), p_octet(c"info", info), P_END];
        unsafe { ok(EVP_KDF_derive(self.ctx.0, out.as_mut_ptr(), out.len(), ps.as_ptr()), "EVP_KDF_derive") }
    }
}

// ------------------------------------------------------------------ AEAD

struct OsslAead(std::rc::Rc<Cipher>);

struct OsslAeadKey {
    _c: std::rc::Rc<Cipher>,
    enc: CipherCtx,
    dec: CipherCtx,
}

impl Aead for OsslAead {
    fn key(&self, key: &[u8]) -> R<Box<dyn AeadKey>> {
        unsafe {
            let enc = CipherCtx(nn(EVP_CIPHER_CTX_new(), "EVP_CIPHER_CTX_new")?);
            let dec = CipherCtx(nn(EVP_CIPHER_CTX_new(), "EVP_CIPHER_CTX_new")?);
            // Key schedule once; each message then only sets the IV.
            ok(EVP_EncryptInit_ex2(enc.0, self.0 .0, key.as_ptr(), null(), null()), "EVP_EncryptInit_ex2")?;
            ok(EVP_DecryptInit_ex2(dec.0, self.0 .0, key.as_ptr(), null(), null()), "EVP_DecryptInit_ex2")?;
            Ok(Box::new(OsslAeadKey { _c: self.0.clone(), enc, dec }))
        }
    }
}

impl AeadKey for OsslAeadKey {
    fn seal(&self, nonce: &[u8], aad: &[u8], pt: &[u8], ct: &mut [u8], tag: &mut [u8]) -> R<()> {
        if nonce.len() != 12 {
            return failed("nonce must be 12 bytes");
        }
        unsafe {
            let c = self.enc.0;
            ok(EVP_EncryptInit_ex2(c, null_mut(), null(), nonce.as_ptr(), null()), "EncryptInit iv")?;
            let mut n: c_int = 0;
            if !aad.is_empty() {
                ok(EVP_EncryptUpdate(c, null_mut(), &mut n, aad.as_ptr(), aad.len() as c_int), "aad")?;
            }
            let mut off = 0;
            if !pt.is_empty() {
                ok(EVP_EncryptUpdate(c, ct.as_mut_ptr(), &mut n, pt.as_ptr(), pt.len() as c_int), "EncryptUpdate")?;
                off = n as usize;
            }
            ok(EVP_EncryptFinal_ex(c, ct.as_mut_ptr().add(off), &mut n), "EncryptFinal")?;
            ok(EVP_CIPHER_CTX_ctrl(c, EVP_CTRL_AEAD_GET_TAG, tag.len() as c_int, tag.as_mut_ptr() as *mut c_void), "get tag")
        }
    }

    fn open(&self, nonce: &[u8], aad: &[u8], ct: &[u8], tag: &[u8], pt: &mut [u8]) -> R<bool> {
        if nonce.len() != 12 {
            return failed("nonce must be 12 bytes");
        }
        unsafe {
            let c = self.dec.0;
            ok(EVP_DecryptInit_ex2(c, null_mut(), null(), nonce.as_ptr(), null()), "DecryptInit iv")?;
            let mut n: c_int = 0;
            if !aad.is_empty() {
                ok(EVP_DecryptUpdate(c, null_mut(), &mut n, aad.as_ptr(), aad.len() as c_int), "aad")?;
            }
            let mut off = 0;
            if !ct.is_empty() {
                ok(EVP_DecryptUpdate(c, pt.as_mut_ptr(), &mut n, ct.as_ptr(), ct.len() as c_int), "DecryptUpdate")?;
                off = n as usize;
            }
            ok(EVP_CIPHER_CTX_ctrl(c, EVP_CTRL_AEAD_SET_TAG, tag.len() as c_int, tag.as_ptr() as *mut c_void), "set tag")?;
            let rc = EVP_DecryptFinal_ex(c, pt.as_mut_ptr().add(off), &mut n);
            if rc > 0 {
                Ok(true)
            } else {
                clear_errors();
                Ok(false)
            }
        }
    }
}

// ------------------------------------------------------------------ key types shared by KEM/sig

const NID_P256: c_int = 415; // NID_X9_62_prime256v1
const NID_P384: c_int = 715; // NID_secp384r1
const NID_P521: c_int = 716; // NID_secp521r1
const POINT_CONVERSION_UNCOMPRESSED: c_int = 4;

#[derive(Clone, Copy)]
enum Curve {
    /// Raw-key algorithms (X25519/X448/Ed25519/Ed448) and ML-DSA: key type name.
    X(&'static CStr),
    /// NIST curve: group name, NID, scalar length.
    Ec(&'static CStr, c_int, usize),
}

impl Curve {
    fn keygen(&self) -> R<KeyGen> {
        match *self {
            Curve::X(n) => KeyGen::new(n, None),
            Curve::Ec(g, _, _) => KeyGen::new(c"EC", Some(g)),
        }
    }

    /// Public key from its encoding (raw for X/Ed, SEC1 for EC, FIPS encoding for ML-*).
    fn public(&self, pk: &[u8]) -> R<Pkey> {
        match *self {
            Curve::X(n) if n.to_bytes().starts_with(b"ML-") => {
                fromdata(n, EVP_PKEY_PUBLIC_KEY, &[p_octet(c"pub", pk), P_END])
            }
            Curve::X(n) => Ok(Pkey(nn(
                unsafe { EVP_PKEY_new_raw_public_key_ex(null_mut(), n.as_ptr(), null(), pk.as_ptr(), pk.len()) },
                "EVP_PKEY_new_raw_public_key_ex",
            )?)),
            Curve::Ec(g, _, _) => fromdata(c"EC", EVP_PKEY_PUBLIC_KEY, &[p_utf8(c"group", g), p_octet(c"pub", pk), P_END]),
        }
    }

    /// Private key from raw bytes (X/Ed raw key, EC big-endian scalar).
    fn private(&self, sk: &[u8]) -> R<Pkey> {
        match *self {
            Curve::X(n) => Ok(Pkey(nn(
                unsafe { EVP_PKEY_new_raw_private_key_ex(null_mut(), n.as_ptr(), null(), sk.as_ptr(), sk.len()) },
                "EVP_PKEY_new_raw_private_key_ex",
            )?)),
            Curve::Ec(g, nid, n) => {
                if sk.len() != n {
                    return failed(format!("EC scalar must be {n} bytes"));
                }
                let pubk = ec_mul_base(nid, sk)?;
                // OSSL_PARAM BIGNUMs are native-endian unsigned integers.
                let mut le = sk.to_vec();
                if cfg!(target_endian = "little") {
                    le.reverse();
                }
                let priv_p = OsslParam {
                    key: c"priv".as_ptr(),
                    data_type: 2, // OSSL_PARAM_UNSIGNED_INTEGER
                    data: le.as_ptr() as *mut c_void,
                    data_size: le.len(),
                    return_size: OSSL_PARAM_UNMODIFIED,
                };
                fromdata(c"EC", EVP_PKEY_KEYPAIR, &[p_utf8(c"group", g), priv_p, p_octet(c"pub", &pubk), P_END])
            }
        }
    }
}

/// priv*G as an uncompressed SEC1 point (EC_GROUP/EC_POINT/BIGNUM APIs; not deprecated).
fn ec_mul_base(nid: c_int, sk: &[u8]) -> R<Vec<u8>> {
    unsafe {
        let g = nn(EC_GROUP_new_by_curve_name(nid), "EC_GROUP_new_by_curve_name")?;
        let p = EC_POINT_new(g);
        let bn = BN_bin2bn(sk.as_ptr(), sk.len() as c_int, null_mut());
        let res = (|| {
            nn(p, "EC_POINT_new")?;
            nn(bn, "BN_bin2bn")?;
            ok(EC_POINT_mul(g, p, bn, null_mut(), null_mut(), null_mut()), "EC_POINT_mul")?;
            let len = EC_POINT_point2oct(g, p, POINT_CONVERSION_UNCOMPRESSED, null_mut(), 0, null_mut());
            if len == 0 {
                return Err(ossl_err("EC_POINT_point2oct"));
            }
            let mut v = vec![0u8; len];
            EC_POINT_point2oct(g, p, POINT_CONVERSION_UNCOMPRESSED, v.as_mut_ptr(), len, null_mut());
            Ok(v)
        })();
        if !bn.is_null() {
            BN_free(bn);
        }
        if !p.is_null() {
            EC_POINT_free(p);
        }
        EC_GROUP_free(g);
        res
    }
}

// ------------------------------------------------------------------ ECDH as KEM

struct Ecdh {
    curve: Curve,
    kg: std::rc::Rc<KeyGen>,
}

impl Ecdh {
    fn new(curve: Curve) -> R<Ecdh> {
        Ok(Ecdh { curve, kg: std::rc::Rc::new(curve.keygen()?) })
    }
}

struct EcdhPriv {
    curve: Curve,
    _key: Pkey,
    pubk: Vec<u8>,
    dctx: PkeyCtx,
}

struct EcdhPub {
    peer: Pkey,
    kg: std::rc::Rc<KeyGen>,
}

fn derive_with(ctx: P, peer: &Pkey) -> R<Vec<u8>> {
    unsafe {
        ok(EVP_PKEY_derive_set_peer(ctx, peer.0), "EVP_PKEY_derive_set_peer")?;
        let mut len = 0usize;
        ok(EVP_PKEY_derive(ctx, null_mut(), &mut len), "EVP_PKEY_derive(len)")?;
        let mut v = vec![0u8; len];
        ok(EVP_PKEY_derive(ctx, v.as_mut_ptr(), &mut len), "EVP_PKEY_derive")?;
        v.truncate(len);
        Ok(v)
    }
}

fn ecdh_priv(curve: Curve, key: Pkey) -> R<Box<dyn KemPrivate>> {
    let dctx = key.ctx()?;
    unsafe { ok(EVP_PKEY_derive_init(dctx.0), "EVP_PKEY_derive_init")? };
    let pubk = key.public()?;
    Ok(Box::new(EcdhPriv { curve, _key: key, pubk, dctx }))
}

impl Kem for Ecdh {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        ecdh_priv(self.curve, self.kg.generate()?)
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        ecdh_priv(self.curve, self.curve.private(sk)?)
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        Ok(Box::new(EcdhPub { peer: self.curve.public(pk)?, kg: self.kg.clone() }))
    }
}

impl KemPrivate for EcdhPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.pubk.clone())
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        let peer = self.curve.public(ct)?;
        derive_with(self.dctx.0, &peer)
    }
}

impl KemPublic for EcdhPub {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        let eph = self.kg.generate()?;
        let ctx = eph.ctx()?;
        unsafe { ok(EVP_PKEY_derive_init(ctx.0), "EVP_PKEY_derive_init")? };
        let ss = derive_with(ctx.0, &self.peer)?;
        Ok((eph.public()?, ss))
    }
}

// ------------------------------------------------------------------ ML-KEM

struct MlKem {
    name: &'static CStr,
    kg: KeyGen,
}

impl MlKem {
    fn new(name: &'static CStr) -> R<MlKem> {
        Ok(MlKem { name, kg: KeyGen::new(name, None)? })
    }
}

struct MlKemPriv {
    _key: Pkey,
    pubk: Vec<u8>,
    ctx: PkeyCtx,
}

struct MlKemPub {
    key: Pkey,
    ctx: PkeyCtx,
}

fn mlkem_priv(key: Pkey) -> R<Box<dyn KemPrivate>> {
    let ctx = key.ctx()?;
    unsafe { ok(EVP_PKEY_decapsulate_init(ctx.0, null()), "EVP_PKEY_decapsulate_init")? };
    let pubk = key.public()?;
    Ok(Box::new(MlKemPriv { _key: key, pubk, ctx }))
}

impl Kem for MlKem {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        mlkem_priv(self.kg.generate()?)
    }
    fn from_seed(&self, seed: &[u8]) -> R<Box<dyn KemPrivate>> {
        mlkem_priv(fromdata(self.name, EVP_PKEY_KEYPAIR, &[p_octet(c"seed", seed), P_END])?)
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn KemPrivate>> {
        mlkem_priv(fromdata(self.name, EVP_PKEY_KEYPAIR, &[p_octet(c"priv", sk), P_END])?)
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn KemPublic>> {
        let key = fromdata(self.name, EVP_PKEY_PUBLIC_KEY, &[p_octet(c"pub", pk), P_END])?;
        let ctx = key.ctx()?;
        unsafe { ok(EVP_PKEY_encapsulate_init(ctx.0, null()), "EVP_PKEY_encapsulate_init")? };
        Ok(Box::new(MlKemPub { key, ctx }))
    }
}

impl KemPrivate for MlKemPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.pubk.clone())
    }
    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        let mut ss = vec![0u8; 32];
        let mut n = ss.len();
        unsafe { ok(EVP_PKEY_decapsulate(self.ctx.0, ss.as_mut_ptr(), &mut n, ct.as_ptr(), ct.len()), "EVP_PKEY_decapsulate")? };
        ss.truncate(n);
        Ok(ss)
    }
}

fn encapsulate(ctx: P) -> R<(Vec<u8>, Vec<u8>)> {
    unsafe {
        let (mut cl, mut sl) = (0usize, 0usize);
        ok(EVP_PKEY_encapsulate(ctx, null_mut(), &mut cl, null_mut(), &mut sl), "EVP_PKEY_encapsulate(len)")?;
        let mut ct = vec![0u8; cl];
        let mut ss = vec![0u8; sl];
        ok(EVP_PKEY_encapsulate(ctx, ct.as_mut_ptr(), &mut cl, ss.as_mut_ptr(), &mut sl), "EVP_PKEY_encapsulate")?;
        ct.truncate(cl);
        ss.truncate(sl);
        Ok((ct, ss))
    }
}

impl KemPublic for MlKemPub {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        encapsulate(self.ctx.0)
    }
    fn encap_derand(&self, m: &[u8]) -> R<(Vec<u8>, Vec<u8>)> {
        let ctx = self.key.ctx()?;
        let ps = [p_octet(c"ikme", m), P_END];
        unsafe { ok(EVP_PKEY_encapsulate_init(ctx.0, ps.as_ptr()), "EVP_PKEY_encapsulate_init(ikme)")? };
        encapsulate(ctx.0)
    }
}

// ------------------------------------------------------------------ signatures

#[derive(Clone, Copy)]
enum SigKind {
    Ed,
    Ecdsa(usize),
    MlDsa,
}

struct Signer {
    curve: Curve,
    kind: SigKind,
    alg: std::rc::Rc<SigAlg>,
    kg: KeyGen,
}

impl Signer {
    fn new(curve: Curve, sigalg: &CStr, kind: SigKind) -> R<Signer> {
        let alg = SigAlg(nn(unsafe { EVP_SIGNATURE_fetch(null_mut(), sigalg.as_ptr(), null()) }, "EVP_SIGNATURE_fetch")?);
        Ok(Signer { curve, kind, alg: std::rc::Rc::new(alg), kg: curve.keygen()? })
    }
    fn wrap(&self, key: Pkey) -> R<Box<dyn SigPrivate>> {
        let ctx = key.ctx()?;
        let max = unsafe { EVP_PKEY_get_size(key.0) }.max(0) as usize;
        let pubk = key.public()?;
        Ok(Box::new(SigPriv { kind: self.kind, alg: self.alg.clone(), _key: key, pubk, ctx, max }))
    }
    fn ml_name(&self) -> &'static CStr {
        match self.curve {
            Curve::X(n) => n,
            Curve::Ec(..) => c"EC",
        }
    }
}

struct SigPriv {
    kind: SigKind,
    alg: std::rc::Rc<SigAlg>,
    _key: Pkey,
    pubk: Vec<u8>,
    ctx: PkeyCtx,
    max: usize,
}

struct SigPub {
    kind: SigKind,
    alg: std::rc::Rc<SigAlg>,
    _key: Pkey,
    ctx: PkeyCtx,
}

impl Sig for Signer {
    fn keygen(&self) -> R<Box<dyn SigPrivate>> {
        self.wrap(self.kg.generate()?)
    }
    fn from_seed(&self, seed: &[u8]) -> R<Box<dyn SigPrivate>> {
        match self.kind {
            SigKind::MlDsa => self.wrap(fromdata(self.ml_name(), EVP_PKEY_KEYPAIR, &[p_octet(c"seed", seed), P_END])?),
            _ => unsupported("no seed form"),
        }
    }
    fn from_sk(&self, sk: &[u8]) -> R<Box<dyn SigPrivate>> {
        match self.kind {
            SigKind::MlDsa => self.wrap(fromdata(self.ml_name(), EVP_PKEY_KEYPAIR, &[p_octet(c"priv", sk), P_END])?),
            _ => self.wrap(self.curve.private(sk)?),
        }
    }
    fn public(&self, pk: &[u8]) -> R<Box<dyn SigPublic>> {
        let key = self.curve.public(pk)?;
        let ctx = key.ctx()?;
        Ok(Box::new(SigPub { kind: self.kind, alg: self.alg.clone(), _key: key, ctx }))
    }
}

impl SigPriv {
    fn sign_with(&self, msg: &[u8], deterministic: bool) -> R<Vec<u8>> {
        let one: c_int = 1;
        let ps = [p_int(c"deterministic", &one), P_END];
        let params = if deterministic { ps.as_ptr() } else { null() };
        let mut sig = vec![0u8; self.max];
        let mut n = sig.len();
        unsafe {
            ok(EVP_PKEY_sign_message_init(self.ctx.0, self.alg.0, params), "EVP_PKEY_sign_message_init")?;
            ok(EVP_PKEY_sign(self.ctx.0, sig.as_mut_ptr(), &mut n, msg.as_ptr(), msg.len()), "EVP_PKEY_sign")?;
        }
        sig.truncate(n);
        match self.kind {
            SigKind::Ecdsa(n) => ecdsa_sig::der_to_p1363(&sig, n).ok_or_else(|| Error::Failed("bad DER signature".into())),
            _ => Ok(sig),
        }
    }
}

impl SigPrivate for SigPriv {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.pubk.clone())
    }
    fn sign(&self, msg: &[u8]) -> R<Vec<u8>> {
        self.sign_with(msg, false)
    }
    fn sign_deterministic(&self, msg: &[u8]) -> R<Vec<u8>> {
        match self.kind {
            SigKind::Ed => self.sign_with(msg, false),
            SigKind::MlDsa => self.sign_with(msg, true),
            // OpenSSL supports RFC 6979 via "nonce-type", but no ECDSA vector carries a private key.
            SigKind::Ecdsa(_) => unsupported("ECDSA deterministic signing not wired (no ECDSA sk vectors)"),
        }
    }
}

impl SigPublic for SigPub {
    fn verify(&self, msg: &[u8], sig: &[u8]) -> R<bool> {
        let der;
        let s = match self.kind {
            SigKind::Ecdsa(n) => {
                if sig.len() != 2 * n {
                    return Ok(false);
                }
                der = ecdsa_sig::p1363_to_der(sig).ok_or_else(|| Error::Failed("bad r||s".into()))?;
                &der[..]
            }
            _ => sig,
        };
        unsafe {
            ok(EVP_PKEY_verify_message_init(self.ctx.0, self.alg.0, null()), "EVP_PKEY_verify_message_init")?;
            let rc = EVP_PKEY_verify(self.ctx.0, s.as_ptr(), s.len(), msg.as_ptr(), msg.len());
            if rc == 1 {
                Ok(true)
            } else {
                clear_errors();
                Ok(false)
            }
        }
    }
}
