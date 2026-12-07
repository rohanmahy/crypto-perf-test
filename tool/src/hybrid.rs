//! Generic hybrid KEMs per draft-irtf-cfrg-concrete-hybrid-kems-04 (CG framework of
//! draft-irtf-cfrg-hybrid-kems-12, Section 5.5): ML-KEM + nominal group, SHAKE256 as PRG,
//! SHA3-256 as KDF, C2PRI combiner.
//!
//! Built only on the backend's own primitives: its ML-KEM (`Kem::from_seed` = DeriveKeyPair,
//! `KemPublic::encap`/`encap_derand`, `KemPrivate::decap`), its ECDH-as-KEM for the nominal
//! group (`Kem::from_sk` with a raw scalar gives Exp(g, sk) as `public_bytes` and Exp(P, sk) +
//! ElementToSharedSecret as `decap`), its SHA3-256 (`Hash`) and SHAKE256 (`Xof`).
//!
//! The decapsulation key is the 32-byte seed. `from_seed` runs expandDecapsKeyG once and keeps
//! the expanded component keys in the private-key object, so `decap` does not re-expand the seed
//! on every call (an implementation choice that does not change any output; it matches how the
//! component KEMs are benchmarked, with keys imported outside the timed region).

use crate::api::*;
use crate::util::random_bytes;
use std::rc::Rc;

/// Static description of one concrete hybrid KEM.
#[derive(Debug, Clone, Copy)]
pub struct Params {
    pub name: &'static str,
    pub pq: &'static str,
    pub group: &'static str,
    pub label: &'static [u8],
    /// ML-KEM sizes.
    pub pq_nek: usize,
    pub pq_nct: usize,
    pub pq_nseed: usize,
    pub pq_nrandom: usize,
    /// Nominal-group sizes.
    pub g_nseed: usize,
    pub g_nscalar: usize,
    pub g_nelem: usize,
    /// Big-endian group order for rejection sampling (None = identity RandomScalar, X25519).
    pub g_order: Option<&'static [u8]>,
}

const P256_ORDER: [u8; 32] = hex32("ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551");
const P384_ORDER: [u8; 48] = hex48(
    "ffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973",
);

pub const MLKEM768_P256: Params = Params {
    name: "MLKEM768-P256",
    pq: "ML-KEM-768",
    group: "P-256",
    label: b"MLKEM768-P256",
    pq_nek: 1184,
    pq_nct: 1088,
    pq_nseed: 64,
    pq_nrandom: 32,
    g_nseed: 128,
    g_nscalar: 32,
    g_nelem: 65,
    g_order: Some(&P256_ORDER),
};

pub const MLKEM768_X25519: Params = Params {
    name: "MLKEM768-X25519",
    pq: "ML-KEM-768",
    group: "X25519",
    label: b"\\.//^\\",
    pq_nek: 1184,
    pq_nct: 1088,
    pq_nseed: 64,
    pq_nrandom: 32,
    g_nseed: 32,
    g_nscalar: 32,
    g_nelem: 32,
    g_order: None,
};

pub const MLKEM1024_P384: Params = Params {
    name: "MLKEM1024-P384",
    pq: "ML-KEM-1024",
    group: "P-384",
    label: b"MLKEM1024-P384",
    pq_nek: 1568,
    pq_nct: 1568,
    pq_nseed: 64,
    pq_nrandom: 32,
    g_nseed: 48,
    g_nscalar: 48,
    g_nelem: 97,
    g_order: Some(&P384_ORDER),
};

pub fn params(alg: &str) -> Option<Params> {
    match alg {
        "MLKEM768-P256" => Some(MLKEM768_P256),
        "MLKEM768-X25519" => Some(MLKEM768_X25519),
        "MLKEM1024-P384" => Some(MLKEM1024_P384),
        _ => None,
    }
}

/// Hybrid seed length (Nseed) for all three instances.
pub const NSEED: usize = 32;

/// N/A reason for a hybrid derived from its components' declared support.
pub fn derived_support(b: &dyn Backend, alg: &str, op: &str) -> Option<String> {
    let p = params(alg)?;
    let need: [(&str, &str, &str, &str); 4] = [
        ("kem", p.pq, op, "ML-KEM"),
        ("kem", p.group, op, "nominal group"),
        ("hash", "SHA3-256", "hash", "KDF"),
        ("kdf", "SHAKE256", "derive", "PRG"),
    ];
    for (cat, a, o, role) in need {
        if let Some(r) = crate::alg::declared(b.unsupported(), cat, a, o) {
            return Some(format!("needs {a} ({role}), which is N/A: {r}"));
        }
    }
    None
}

/// RandomScalar(seed) from the draft. For P-curves: rejection sampling over Nscalar-byte
/// big-endian chunks; for X25519: identity.
pub fn random_scalar(p: &Params, seed: &[u8]) -> R<Vec<u8>> {
    if seed.len() != p.g_nseed {
        return failed(format!("{}: group seed must be {} bytes", p.name, p.g_nseed));
    }
    let Some(order) = p.g_order else {
        return Ok(seed.to_vec());
    };
    let n = p.g_nscalar;
    let mut start = 0;
    while start + n <= seed.len() {
        let sk = &seed[start..start + n];
        if !sk.iter().all(|&b| b == 0) && sk < order {
            // Byte-slice comparison of equal-length big-endian strings == integer comparison.
            return Ok(sk.to_vec());
        }
        start += n;
    }
    failed("Rejection sampling failed")
}

/// C2PRICombiner(ss_PQ, ss_T, ct_T, ek_T, label) = SHA3-256(concat(...)).
pub fn combiner(sha3: &dyn Hash, ss_pq: &[u8], ss_t: &[u8], ct_t: &[u8], ek_t: &[u8], label: &[u8]) -> R<Vec<u8>> {
    let mut buf = Vec::with_capacity(ss_pq.len() + ss_t.len() + ct_t.len() + ek_t.len() + label.len());
    buf.extend_from_slice(ss_pq);
    buf.extend_from_slice(ss_t);
    buf.extend_from_slice(ct_t);
    buf.extend_from_slice(ek_t);
    buf.extend_from_slice(label);
    let mut out = vec![0u8; 32];
    sha3.hash(&buf, &mut out)?;
    Ok(out)
}

/// A hybrid KEM over one backend's primitives.
pub struct HybridKem {
    p: Params,
    pq: Rc<dyn Kem>,
    group: Rc<dyn Kem>,
    sha3: Rc<dyn Hash>,
    shake: Box<dyn Xof>,
}

pub fn new(b: &dyn Backend, alg: &str) -> R<Box<dyn Kem>> {
    let p = params(alg).ok_or_else(|| Error::Failed(format!("not a hybrid: {alg}")))?;
    let wrap = |what: &str, e: Error| match e {
        Error::Unsupported(r) => Error::Unsupported(format!("needs {what}: {r}")),
        e => e,
    };
    let pq: Rc<dyn Kem> = b.kem(p.pq).map_err(|e| wrap(p.pq, e))?.into();
    let group: Rc<dyn Kem> = b.kem(p.group).map_err(|e| wrap(p.group, e))?.into();
    let sha3: Rc<dyn Hash> = b.hash("SHA3-256").map_err(|e| wrap("SHA3-256", e))?.into();
    let shake = b.xof("SHAKE256").map_err(|e| wrap("SHAKE256", e))?;
    Ok(Box::new(HybridKem { p, pq, group, sha3, shake }))
}

struct HybridPrivate {
    p: Params,
    pq: Box<dyn KemPrivate>,
    t: Box<dyn KemPrivate>,
    ek: Vec<u8>,
    sha3: Rc<dyn Hash>,
}

struct HybridPublic {
    p: Params,
    pq: Box<dyn KemPublic>,
    t_pub: Box<dyn KemPublic>,
    group_kem: Rc<dyn Kem>,
    ek_t: Vec<u8>,
    sha3: Rc<dyn Hash>,
}

impl HybridKem {
    /// DeriveKeyPair(seed) via expandDecapsKeyG.
    fn derive(&self, seed: &[u8]) -> R<HybridPrivate> {
        let p = &self.p;
        if seed.len() != NSEED {
            return failed(format!("hybrid seed must be {NSEED} bytes"));
        }
        let mut full = vec![0u8; p.pq_nseed + p.g_nseed];
        self.shake.xof(seed, &mut full)?;
        let (seed_pq, seed_t) = full.split_at(p.pq_nseed);
        let pq = self.pq.from_seed(seed_pq).map_err(|e| match e {
            Error::Unsupported(r) => Error::Unsupported(format!("{} DeriveKeyPair from seed: {r}", p.pq)),
            e => e,
        })?;
        let dk_t = random_scalar(p, seed_t)?;
        let t = self.group.from_sk(&dk_t).map_err(|e| match e {
            Error::Unsupported(r) => Error::Unsupported(format!("{} private scalar import: {r}", p.group)),
            e => e,
        })?;
        let mut ek = pq.public_bytes()?;
        let ek_t = t.public_bytes()?;
        if ek.len() != p.pq_nek || ek_t.len() != p.g_nelem {
            return failed("component key sizes do not match the draft");
        }
        ek.extend_from_slice(&ek_t);
        Ok(HybridPrivate { p: *p, pq, t, ek, sha3: self.sha3.clone() })
    }
}

impl Kem for HybridKem {
    fn keygen(&self) -> R<Box<dyn KemPrivate>> {
        let seed = random_bytes(NSEED);
        Ok(Box::new(self.derive(&seed)?))
    }

    fn from_seed(&self, seed: &[u8]) -> R<Box<dyn KemPrivate>> {
        Ok(Box::new(self.derive(seed)?))
    }

    fn public(&self, ek: &[u8]) -> R<Box<dyn KemPublic>> {
        let p = &self.p;
        if ek.len() != p.pq_nek + p.g_nelem {
            return failed("bad hybrid encapsulation key length");
        }
        let (ek_pq, ek_t) = ek.split_at(p.pq_nek);
        let pq = self.pq.public(ek_pq)?;
        let t_pub = self.group.public(ek_t)?;
        Ok(Box::new(HybridPublic {
            p: *p,
            pq,
            t_pub,
            group_kem: self.group.clone(),
            ek_t: ek_t.to_vec(),
            sha3: self.sha3.clone(),
        }))
    }
}

impl KemPrivate for HybridPrivate {
    fn public_bytes(&self) -> R<Vec<u8>> {
        Ok(self.ek.clone())
    }

    fn decap(&self, ct: &[u8]) -> R<Vec<u8>> {
        let p = &self.p;
        if ct.len() != p.pq_nct + p.g_nelem {
            return failed("bad hybrid ciphertext length");
        }
        let (ct_pq, ct_t) = ct.split_at(p.pq_nct);
        let ss_pq = self.pq.decap(ct_pq)?;
        let ss_t = self.t.decap(ct_t)?;
        let ek_t = &self.ek[p.pq_nek..];
        combiner(&*self.sha3, &ss_pq, &ss_t, ct_t, ek_t, p.label)
    }
}

impl KemPublic for HybridPublic {
    fn encap(&self) -> R<(Vec<u8>, Vec<u8>)> {
        // prepareEncapsG: the ephemeral group key comes from the library's own key generation,
        // which is distributed exactly like RandomScalar(random(Nseed)).
        let (mut ct, ss_pq) = self.pq.encap()?;
        let (ct_t, ss_t) = self.t_pub.encap()?;
        let ss = combiner(&*self.sha3, &ss_pq, &ss_t, &ct_t, &self.ek_t, self.p.label)?;
        ct.extend_from_slice(&ct_t);
        Ok((ct, ss))
    }

    /// EncapsDerand: randomness = m (PQ.Nrandom) || group seed (Group.Nseed).
    fn encap_derand(&self, rand: &[u8]) -> R<(Vec<u8>, Vec<u8>)> {
        let p = &self.p;
        if rand.len() != p.pq_nrandom + p.g_nseed {
            return failed(format!("hybrid randomness must be {} bytes", p.pq_nrandom + p.g_nseed));
        }
        let (r_pq, r_t) = rand.split_at(p.pq_nrandom);
        let (mut ct, ss_pq) = self.pq.encap_derand(r_pq)?;
        let sk_e = random_scalar(p, r_t)?;
        let eph = self.group_kem.from_sk(&sk_e)?;
        let ct_t = eph.public_bytes()?;
        let ss_t = eph.decap(&self.ek_t)?;
        let ss = combiner(&*self.sha3, &ss_pq, &ss_t, &ct_t, &self.ek_t, p.label)?;
        ct.extend_from_slice(&ct_t);
        Ok((ct, ss))
    }
}

const fn hexval(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        _ => panic!("bad hex"),
    }
}

const fn hex32(s: &str) -> [u8; 32] {
    let b = s.as_bytes();
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        out[i] = hexval(b[2 * i]) << 4 | hexval(b[2 * i + 1]);
        i += 1;
    }
    out
}

const fn hex48(s: &str) -> [u8; 48] {
    let b = s.as_bytes();
    let mut out = [0u8; 48];
    let mut i = 0;
    while i < 48 {
        out[i] = hexval(b[2 * i]) << 4 | hexval(b[2 * i + 1]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestSha3;
    impl Hash for TestSha3 {
        fn hash(&self, msg: &[u8], out: &mut [u8]) -> R<()> {
            // Record the combiner input instead of hashing it.
            assert_eq!(out.len(), 32);
            out.copy_from_slice(&msg[..32]);
            Ok(())
        }
    }

    #[test]
    fn combiner_input_order() {
        // The C2PRI combiner hashes ss_PQ || ss_T || ct_T || ek_T || label (no PQ ct/ek).
        struct Capture(std::cell::RefCell<Vec<u8>>);
        impl Hash for Capture {
            fn hash(&self, msg: &[u8], out: &mut [u8]) -> R<()> {
                *self.0.borrow_mut() = msg.to_vec();
                out.fill(0);
                Ok(())
            }
        }
        let c = Capture(Default::default());
        combiner(&c, b"PQ", b"T", b"ct", b"ek", b"LBL").unwrap();
        assert_eq!(&*c.0.borrow(), b"PQTctekLBL");
        let _ = TestSha3;
    }

    #[test]
    fn labels_match_draft_hex() {
        assert_eq!(MLKEM768_X25519.label, [0x5c, 0x2e, 0x2f, 0x2f, 0x5e, 0x5c]);
        assert_eq!(MLKEM768_P256.label, crate::util::unhex("4d4c4b454d3736382d50323536").unwrap());
        assert_eq!(MLKEM1024_P384.label, crate::util::unhex("4d4c4b454d313032342d50333834").unwrap());
    }

    #[test]
    fn random_scalar_rejection() {
        let p = MLKEM768_P256;
        // First chunk zero, second >= order, third valid.
        let mut seed = vec![0u8; 128];
        seed[32..64].copy_from_slice(&P256_ORDER);
        seed[64..96].fill(0x11);
        seed[96..].fill(0x22);
        assert_eq!(random_scalar(&p, &seed).unwrap(), vec![0x11; 32]);
        // All chunks invalid.
        let bad = [0xffu8; 128];
        assert!(random_scalar(&p, &bad).is_err());
        // order - 1 is valid.
        let mut om1 = P256_ORDER;
        om1[31] -= 1;
        let mut seed = vec![0u8; 128];
        seed[..32].copy_from_slice(&om1);
        assert_eq!(random_scalar(&p, &seed).unwrap(), om1.to_vec());
        // P-384 has exactly one chunk.
        let p = MLKEM1024_P384;
        assert!(random_scalar(&p, &P384_ORDER).is_err());
        assert_eq!(random_scalar(&p, &[1u8; 48]).unwrap(), vec![1u8; 48]);
        // X25519 is the identity.
        assert_eq!(random_scalar(&MLKEM768_X25519, &[0xffu8; 32]).unwrap(), vec![0xff; 32]);
    }
}
