//! Backend-neutral test-vector verification.
//!
//! Each vector runs every check the backend can perform. A check whose import/API is missing is
//! recorded as a skip with the backend's reason; a vector passes if at least one check passed
//! and none failed. Per-algorithm round trips (keygen -> encap/decap, keygen -> sign/verify,
//! batch verification) are reported as extra entries with ids `roundtrip:<alg>` /
//! `batch:<alg>`.

use crate::alg;
use crate::api::*;
use crate::backend::{self};
use crate::util::short;
use crate::vectors::Vector;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    Skip,
}

#[derive(Debug, Clone)]
pub struct VResult {
    pub backend: String,
    pub category: String,
    pub alg: String,
    pub id: String,
    pub status: Status,
    pub passed: Vec<String>,
    pub skipped: Vec<String>,
    pub failed: Vec<String>,
}

impl VResult {
    pub fn line(&self) -> String {
        let st = match self.status {
            Status::Pass => "PASS",
            Status::Fail => "FAIL",
            Status::Skip => "SKIP",
        };
        let mut s = format!("{st} {} {} {} {}", self.backend, self.category, self.alg, self.id);
        if !self.passed.is_empty() {
            s += &format!(" ok[{}]", self.passed.join(","));
        }
        if !self.failed.is_empty() {
            s += &format!(" FAILED[{}]", self.failed.join("; "));
        }
        if !self.skipped.is_empty() {
            s += &format!(" skipped[{}]", self.skipped.join("; "));
        }
        s
    }
}

#[derive(Default)]
struct Ctx {
    passed: Vec<String>,
    skipped: Vec<String>,
    failed: Vec<String>,
}

impl Ctx {
    fn pass(&mut self, name: &str) {
        self.passed.push(name.to_string());
    }
    fn fail(&mut self, name: &str, why: impl AsRef<str>) {
        self.failed.push(format!("{name}: {}", why.as_ref()));
    }
    fn skip(&mut self, name: &str, why: impl AsRef<str>) {
        self.skipped.push(format!("{name}: {}", why.as_ref()));
    }
    /// Unwrap a step result; Unsupported -> skip, Failed -> fail.
    fn get<T>(&mut self, name: &str, r: R<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(Error::Unsupported(why)) => {
                self.skip(name, why);
                None
            }
            Err(Error::Failed(why)) => {
                self.fail(name, why);
                None
            }
        }
    }
    fn eq(&mut self, name: &str, got: R<Vec<u8>>, want: &[u8]) {
        if let Some(g) = self.get(name, got) {
            if g == want {
                self.pass(name);
            } else {
                self.fail(name, format!("got {} want {}", short(&g), short(want)));
            }
        }
    }
    fn truth(&mut self, name: &str, r: R<bool>, want: bool) {
        if let Some(g) = self.get(name, r) {
            if g == want {
                self.pass(name);
            } else {
                self.fail(name, format!("got {g} want {want}"));
            }
        }
    }
    fn finish(self, b: &dyn Backend, category: &str, alg: &str, id: &str) -> VResult {
        let status = if !self.failed.is_empty() {
            Status::Fail
        } else if !self.passed.is_empty() {
            Status::Pass
        } else {
            Status::Skip
        };
        VResult {
            backend: b.name().to_string(),
            category: category.to_string(),
            alg: alg.to_string(),
            id: id.to_string(),
            status,
            passed: self.passed,
            skipped: self.skipped,
            failed: self.failed,
        }
    }
}

/// Verify all vectors of one category, plus per-algorithm round trips.
pub fn verify_category(b: &dyn Backend, category: &str, vectors: &[Vector]) -> Vec<VResult> {
    let mut out = Vec::new();
    for &a in alg::algs(category) {
        let vs: Vec<&Vector> = vectors.iter().filter(|v| v.alg == a).collect();
        // Whole-algorithm N/A (every op declared unsupported) -> skip all vectors with the reason.
        let ops = alg::ops(category);
        let na: Vec<Option<String>> = ops.iter().map(|o| alg::support(b, category, a, o)).collect();
        let all_na = ops
            .iter()
            .zip(&na)
            .filter(|(o, _)| **o != "batch-verify")
            .all(|(_, n)| n.is_some());
        if all_na {
            let why = na.iter().flatten().next().cloned().unwrap_or_default();
            for v in vs {
                let mut c = Ctx::default();
                c.skip("N/A", &why);
                out.push(c.finish(b, category, a, &v.id));
            }
            continue;
        }
        let res = (|| -> R<()> {
            match category {
                "kem" => {
                    let kem = backend::kem(b, a)?;
                    for v in &vs {
                        out.push(kem_vector(b, &*kem, v));
                    }
                    out.push(kem_roundtrip(b, &*kem, a));
                }
                "sig" => {
                    let sig = b.sig(a)?;
                    for v in &vs {
                        out.push(sig_vector(b, &*sig, v));
                    }
                    out.push(sig_roundtrip(b, &*sig, a));
                    if alg::support(b, "sig", a, "batch-verify").is_none() {
                        out.push(sig_batch(b, &*sig, a, &vs));
                    }
                }
                "aead" => {
                    let aead = b.aead(a)?;
                    for v in &vs {
                        out.push(aead_vector(b, &*aead, v));
                    }
                }
                "hash" => {
                    let h = b.hash(a)?;
                    for v in &vs {
                        let mut c = Ctx::default();
                        let msg = v.b("msg").unwrap();
                        let md = v.b("md").unwrap();
                        let mut out_buf = vec![0u8; md.len()];
                        let r = h.hash(&msg, &mut out_buf).map(|_| out_buf);
                        c.eq("hash", r, &md);
                        out.push(c.finish(b, category, a, &v.id));
                    }
                }
                "kdf" => {
                    if a.starts_with("SHAKE") {
                        let x = b.xof(a)?;
                        for v in &vs {
                            let mut c = Ctx::default();
                            let want = v.b("out").unwrap();
                            let mut o = vec![0u8; v.n("len").unwrap_or(want.len())];
                            let r = x.xof(&v.b("msg").unwrap(), &mut o).map(|_| o);
                            c.eq("xof", r, &want);
                            out.push(c.finish(b, category, a, &v.id));
                        }
                    } else {
                        let k = b.hkdf(a)?;
                        for v in &vs {
                            let mut c = Ctx::default();
                            let want = v.b("okm").unwrap();
                            let mut o = vec![0u8; v.n("len").unwrap_or(want.len())];
                            let r = k
                                .derive(&v.b("salt").unwrap(), &v.b("ikm").unwrap(), &v.b("info").unwrap(), &mut o)
                                .map(|_| o);
                            c.eq("hkdf", r, &want);
                            out.push(c.finish(b, category, a, &v.id));
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        })();
        if let Err(e) = res {
            // Could not even instantiate the algorithm.
            let mut c = Ctx::default();
            match e {
                Error::Unsupported(w) => c.skip("instantiate", w),
                Error::Failed(w) => c.fail("instantiate", w),
            }
            out.push(c.finish(b, category, a, &format!("instantiate:{a}")));
        }
    }
    out
}

fn kem_vector(b: &dyn Backend, kem: &dyn Kem, v: &Vector) -> VResult {
    let mut c = Ctx::default();
    let pk = v.b("pk").unwrap();
    let ct = v.b("ct").unwrap();
    let ss = v.b("ss").unwrap();
    let mut imported = false;
    if let Some(seed) = v.b("seed") {
        if let Some(k) = c.get("import-seed", kem.from_seed(&seed)) {
            imported = true;
            c.eq("seed->pk", k.public_bytes(), &pk);
            c.eq("decap", k.decap(&ct), &ss);
        }
    }
    if let Some(sk) = v.b("sk") {
        if let Some(k) = c.get("import-sk", kem.from_sk(&sk)) {
            imported = true;
            c.eq("sk->pk", k.public_bytes(), &pk);
            c.eq("decap", k.decap(&ct), &ss);
        }
    }
    if let Some(p) = c.get("import-pk", kem.public(&pk)) {
        c.pass("import-pk");
        if let Some(r) = v.b("eseed") {
            if let Some((ct2, ss2)) = c.get("encap-derand", p.encap_derand(&r)) {
                if ct2 == ct && ss2 == ss {
                    c.pass("encap-derand");
                } else {
                    c.fail("encap-derand", format!("ct {} ss {}", short(&ct2), short(&ss2)));
                }
            }
        }
        if !imported {
            // Cannot decapsulate this vector; at least check encapsulation to its key works.
            if let Some((ct2, ss2)) = c.get("encap", p.encap()) {
                if ct2.len() == ct.len() && ss2.len() == ss.len() {
                    c.pass("encap-sizes");
                } else {
                    c.fail("encap-sizes", format!("ct {} ss {}", ct2.len(), ss2.len()));
                }
            }
        }
    }
    c.finish(b, "kem", &v.alg, &v.id)
}

fn kem_roundtrip(b: &dyn Backend, kem: &dyn Kem, a: &str) -> VResult {
    let mut c = Ctx::default();
    for _ in 0..3 {
        let Some(sk) = c.get("keygen", kem.keygen()) else { break };
        let Some(pkb) = c.get("pk", sk.public_bytes()) else { break };
        let Some(pk) = c.get("parse-pk", kem.public(&pkb)) else { break };
        let Some((ct, ss)) = c.get("encap", pk.encap()) else { break };
        c.eq("decap", sk.decap(&ct), &ss);
    }
    c.passed.dedup();
    c.finish(b, "kem", a, &format!("roundtrip:{a}"))
}

fn sig_vector(b: &dyn Backend, sig: &dyn Sig, v: &Vector) -> VResult {
    let mut c = Ctx::default();
    let pk = v.b("pk").unwrap();
    let msg = v.b("msg").unwrap();
    let sg = v.b("sig").unwrap();
    let valid = v.valid();
    match sig.public(&pk) {
        Ok(p) => match p.verify(&msg, &sg) {
            Ok(r) => {
                if r == valid {
                    c.pass("verify");
                } else {
                    c.fail("verify", format!("got {r} want {valid}"));
                }
            }
            Err(Error::Failed(w)) if !valid => c.pass(&format!("verify(rejected: {w})")),
            Err(e) => {
                c.get::<()>("verify", Err(e));
            }
        },
        Err(Error::Failed(w)) if !valid => c.pass(&format!("verify(pk rejected: {w})")),
        Err(e) => {
            c.get::<()>("import-pk", Err(e));
        }
    }
    if valid {
        let det = v.flag("deterministic").unwrap_or(v.alg.starts_with("Ed"));
        let mut keys: Vec<(&str, Box<dyn SigPrivate>)> = Vec::new();
        if let Some(seed) = v.b("seed") {
            if let Some(k) = c.get("import-seed", sig.from_seed(&seed)) {
                keys.push(("seed", k));
            }
        }
        if let Some(sk) = v.b("sk") {
            if let Some(k) = c.get("import-sk", sig.from_sk(&sk)) {
                keys.push(("sk", k));
            }
        }
        for (src, k) in keys {
            c.eq(&format!("{src}->pk"), k.public_bytes(), &pk);
            if det {
                c.eq(&format!("{src}:sign-det"), k.sign_deterministic(&msg), &sg);
            }
            // Default (hedged) signing must verify under the vector's public key.
            if let (Some(s2), Ok(p)) = (c.get(&format!("{src}:sign"), k.sign(&msg)), sig.public(&pk)) {
                c.truth(&format!("{src}:sign->verify"), p.verify(&msg, &s2), true);
            }
        }
    }
    c.finish(b, "sig", &v.alg, &v.id)
}

fn sig_roundtrip(b: &dyn Backend, sig: &dyn Sig, a: &str) -> VResult {
    let mut c = Ctx::default();
    let msg = b"crypto-perf-test round trip message";
    for _ in 0..3 {
        let Some(sk) = c.get("keygen", sig.keygen()) else { break };
        let Some(pkb) = c.get("pk", sk.public_bytes()) else { break };
        let Some(pk) = c.get("parse-pk", sig.public(&pkb)) else { break };
        let Some(s) = c.get("sign", sk.sign(msg)) else { break };
        c.truth("verify", pk.verify(msg, &s), true);
        c.truth("verify-wrong-msg", pk.verify(b"another message", &s), false);
        let mut bad = s.clone();
        let n = bad.len();
        bad[n / 2] ^= 1;
        match pk.verify(msg, &bad) {
            Ok(false) | Err(Error::Failed(_)) => c.pass("verify-tampered"),
            Ok(true) => c.fail("verify-tampered", "accepted"),
            Err(e) => {
                c.get::<()>("verify-tampered", Err(e));
            }
        }
    }
    c.passed.sort();
    c.passed.dedup();
    c.finish(b, "sig", a, &format!("roundtrip:{a}"))
}

fn sig_batch(b: &dyn Backend, sig: &dyn Sig, a: &str, vs: &[&Vector]) -> VResult {
    let mut c = Ctx::default();
    let valid: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)> = vs
        .iter()
        .filter(|v| v.valid())
        .map(|v| (v.b("pk").unwrap(), v.b("msg").unwrap(), v.b("sig").unwrap()))
        .collect();
    if let Some(bt) = c.get("batch(valid vectors)", sig.batch(&valid)) {
        c.truth("batch(valid vectors)", bt.verify(), true);
    }
    for v in vs.iter().filter(|v| !v.valid()) {
        let mut items = valid.clone();
        items.push((v.b("pk").unwrap(), v.b("msg").unwrap(), v.b("sig").unwrap()));
        let name = format!("batch(+{})", v.id);
        match sig.batch(&items) {
            Ok(bt) => match bt.verify() {
                Ok(false) | Err(Error::Failed(_)) => c.pass(&name),
                Ok(true) => c.fail(&name, "accepted"),
                Err(e) => {
                    c.get::<()>(&name, Err(e));
                }
            },
            Err(Error::Failed(_)) => c.pass(&name),
            Err(e) => {
                c.get::<()>(&name, Err(e));
            }
        }
    }
    c.finish(b, "sig", a, &format!("batch:{a}"))
}

fn aead_vector(b: &dyn Backend, aead: &dyn Aead, v: &Vector) -> VResult {
    let mut c = Ctx::default();
    let key = v.b("key").unwrap();
    let nonce = v.b("nonce").unwrap();
    let aad = v.b("aad").unwrap();
    let pt = v.b("pt").unwrap();
    let ct = v.b("ct").unwrap();
    let tag = v.b("tag").unwrap();
    let Some(k) = c.get("import-key", aead.key(&key)) else {
        return c.finish(b, "aead", &v.alg, &v.id);
    };
    if v.valid() {
        let mut ct2 = vec![0u8; pt.len()];
        let mut tag2 = vec![0u8; tag.len()];
        if c.get("seal", k.seal(&nonce, &aad, &pt, &mut ct2, &mut tag2)).is_some() {
            if ct2 == ct && tag2 == tag {
                c.pass("seal");
            } else {
                c.fail("seal", format!("ct {} tag {}", short(&ct2), short(&tag2)));
            }
        }
        let mut pt2 = vec![0u8; ct.len()];
        if let Some(ok) = c.get("open", k.open(&nonce, &aad, &ct, &tag, &mut pt2)) {
            if ok && pt2 == pt {
                c.pass("open");
            } else {
                c.fail("open", format!("auth={ok} pt {}", short(&pt2)));
            }
        }
    } else {
        let mut pt2 = vec![0u8; ct.len()];
        match k.open(&nonce, &aad, &ct, &tag, &mut pt2) {
            Ok(false) => c.pass("open-rejects"),
            Ok(true) => c.fail("open-rejects", "accepted an invalid ciphertext"),
            Err(e) => {
                c.get::<()>("open-rejects", Err(e));
            }
        }
    }
    c.finish(b, "aead", &v.alg, &v.id)
}

/// Summary counts.
pub fn counts(rs: &[VResult]) -> (usize, usize, usize) {
    let p = rs.iter().filter(|r| r.status == Status::Pass).count();
    let f = rs.iter().filter(|r| r.status == Status::Fail).count();
    let s = rs.iter().filter(|r| r.status == Status::Skip).count();
    (p, f, s)
}
