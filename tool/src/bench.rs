//! Timing harness (SPEC.md "Bench methodology"). No criterion; compiles for wasm32.
//!
//! - Inputs, keys, ciphertexts and signatures are prepared outside the timed region.
//! - Warmup (~100 ms) also estimates the per-op cost; each of `samples` samples then runs a
//!   calibrated iteration count of about `time_ms`. The median ns/op is reported.
//! - Clock: `web_time::Instant`, which is `std::time::Instant` on native and WASI and
//!   `performance.now()` on wasm32-unknown-unknown in a browser.

use crate::alg;
use crate::api::*;
use crate::backend;
use crate::record::Record;
use crate::util::random_bytes;
use std::hint::black_box;
use web_time::Instant;

pub const AEAD_AAD_LEN: usize = 16;
pub const SIZES: &[usize] = &[64, 1024, 16384];
pub const HKDF_IKM_LEN: usize = 32;
pub const HKDF_SALT_LEN: usize = 32;
pub const HKDF_INFO_LEN: usize = 16;
pub const HKDF_L: usize = 32;
pub const SHAKE_IN_LEN: usize = 32;
pub const SHAKE_OUT_LENS: &[usize] = &[32, 1024];
pub const SIG_MSG_LEN: usize = 32;
pub const BATCH_SIZE: usize = 64;

#[derive(Debug, Clone)]
pub struct Opts {
    pub time_ms: u64,
    pub samples: usize,
    pub warmup_ms: u64,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { time_ms: 500, samples: 3, warmup_ms: 100 }
    }
}

/// Where the run happens (copied into each record).
#[derive(Debug, Clone)]
pub struct Env {
    pub target: String,
    pub runtime: String,
    pub emulated: bool,
}

/// Filters; empty = all. Values are exact identifiers.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub categories: Vec<String>,
    pub algs: Vec<String>,
    pub ops: Vec<String>,
}

impl Filter {
    fn ok(list: &[String], x: &str) -> bool {
        list.is_empty() || list.iter().any(|y| y == x)
    }
}

/// One benchmark case.
#[derive(Debug, Clone)]
pub struct Case {
    pub category: &'static str,
    pub alg: &'static str,
    pub op: &'static str,
    pub size: Option<usize>,
}

/// Sizes for a (category, alg) pair.
pub fn sizes(category: &str, alg: &str) -> Vec<Option<usize>> {
    match category {
        "aead" | "hash" => SIZES.iter().map(|&s| Some(s)).collect(),
        "kdf" if alg.starts_with("SHAKE") => SHAKE_OUT_LENS.iter().map(|&s| Some(s)).collect(),
        "kdf" => vec![Some(HKDF_L)],
        _ => vec![None],
    }
}

/// All cases matching the filter, with N/A reasons for those the backend does not support.
pub fn plan(b: &dyn Backend, f: &Filter) -> Vec<(Case, Option<String>)> {
    let mut out = Vec::new();
    for &cat in alg::CATEGORIES {
        if !Filter::ok(&f.categories, cat) {
            continue;
        }
        for &a in alg::algs(cat) {
            if !Filter::ok(&f.algs, a) {
                continue;
            }
            for &op in alg::ops(cat) {
                if !Filter::ok(&f.ops, op) {
                    continue;
                }
                let na = alg::support(b, cat, a, op);
                for size in sizes(cat, a) {
                    out.push((Case { category: cat, alg: a, op, size }, na.clone()));
                }
            }
        }
    }
    out
}

/// A prepared, timeable operation. `per_call` ops are performed per call of `f`.
pub struct Prepared {
    pub f: Box<dyn FnMut()>,
    pub per_call: usize,
    pub note: Option<String>,
}

fn prep(f: impl FnMut() + 'static) -> R<Prepared> {
    Ok(Prepared { f: Box::new(f), per_call: 1, note: None })
}

/// Build the closure for one case. Runs the operation once untimed to check it works.
pub fn prepare(b: &dyn Backend, c: &Case) -> R<Prepared> {
    match c.category {
        "kem" => {
            let kem: std::rc::Rc<dyn Kem> = backend::kem(b, c.alg)?.into();
            match c.op {
                "keygen" => {
                    kem.keygen()?;
                    prep(move || {
                        let _ = black_box(kem.keygen());
                    })
                }
                "encap" | "decap" => {
                    let sk = kem.keygen()?;
                    let pk = kem.public(&sk.public_bytes()?)?;
                    let (ct, ss) = pk.encap()?;
                    if sk.decap(&ct)? != ss {
                        return failed("encap/decap mismatch during setup");
                    }
                    if c.op == "encap" {
                        prep(move || {
                            let _ = black_box(pk.encap());
                        })
                    } else {
                        prep(move || {
                            let _ = black_box(sk.decap(black_box(&ct)));
                        })
                    }
                }
                _ => failed("bad op"),
            }
        }
        "sig" => {
            let sig = b.sig(c.alg)?;
            let msg = random_bytes(SIG_MSG_LEN);
            match c.op {
                "keygen" => {
                    sig.keygen()?;
                    prep(move || {
                        let _ = black_box(sig.keygen());
                    })
                }
                "sign" => {
                    let sk = sig.keygen()?;
                    sk.sign(&msg)?;
                    prep(move || {
                        let _ = black_box(sk.sign(black_box(&msg)));
                    })
                }
                "verify" => {
                    let sk = sig.keygen()?;
                    let s = sk.sign(&msg)?;
                    let pk = sig.public(&sk.public_bytes()?)?;
                    if !pk.verify(&msg, &s)? {
                        return failed("signature did not verify during setup");
                    }
                    prep(move || {
                        let _ = black_box(pk.verify(black_box(&msg), black_box(&s)));
                    })
                }
                "batch-verify" => {
                    let mut items = Vec::with_capacity(BATCH_SIZE);
                    for _ in 0..BATCH_SIZE {
                        let sk = sig.keygen()?;
                        let m = random_bytes(SIG_MSG_LEN);
                        let s = sk.sign(&m)?;
                        items.push((sk.public_bytes()?, m, s));
                    }
                    let batch = sig.batch(&items)?;
                    if !batch.verify()? {
                        return failed("batch did not verify during setup");
                    }
                    Ok(Prepared {
                        f: Box::new(move || {
                            let _ = black_box(batch.verify());
                        }),
                        per_call: BATCH_SIZE,
                        note: Some(format!("batch of {BATCH_SIZE}, per signature")),
                    })
                }
                _ => failed("bad op"),
            }
        }
        "aead" => {
            let aead = b.aead(c.alg)?;
            let (kl, nl) = alg::aead_params(c.alg);
            let size = c.size.unwrap_or(0);
            let key = aead.key(&random_bytes(kl))?;
            let nonce = random_bytes(nl);
            let aad = random_bytes(AEAD_AAD_LEN);
            let pt = random_bytes(size);
            let mut ct = vec![0u8; size];
            let mut tag = vec![0u8; alg::TAG_LEN];
            key.seal(&nonce, &aad, &pt, &mut ct, &mut tag)?;
            let mut out = vec![0u8; size];
            if !key.open(&nonce, &aad, &ct, &tag, &mut out)? || out != pt {
                return failed("seal/open mismatch during setup");
            }
            match c.op {
                "encrypt" => prep(move || {
                    let _ = black_box(key.seal(&nonce, &aad, black_box(&pt), &mut ct, &mut tag));
                }),
                "decrypt" => prep(move || {
                    let _ = black_box(key.open(&nonce, &aad, black_box(&ct), &tag, &mut out));
                }),
                _ => failed("bad op"),
            }
        }
        "hash" => {
            let h = b.hash(c.alg)?;
            let msg = random_bytes(c.size.unwrap_or(0));
            let mut out = vec![0u8; alg::hash_len(c.alg)];
            h.hash(&msg, &mut out)?;
            prep(move || {
                let _ = black_box(h.hash(black_box(&msg), &mut out));
            })
        }
        "kdf" => {
            if c.alg.starts_with("SHAKE") {
                let x = b.xof(c.alg)?;
                let msg = random_bytes(SHAKE_IN_LEN);
                let mut out = vec![0u8; c.size.unwrap_or(32)];
                x.xof(&msg, &mut out)?;
                prep(move || {
                    let _ = black_box(x.xof(black_box(&msg), &mut out));
                })
            } else {
                let k = b.hkdf(c.alg)?;
                let salt = random_bytes(HKDF_SALT_LEN);
                let ikm = random_bytes(HKDF_IKM_LEN);
                let info = random_bytes(HKDF_INFO_LEN);
                let mut out = vec![0u8; HKDF_L];
                k.derive(&salt, &ikm, &info, &mut out)?;
                prep(move || {
                    let _ = black_box(k.derive(&salt, black_box(&ikm), &info, &mut out));
                })
            }
        }
        _ => failed("bad category"),
    }
}

/// Time a prepared closure. Returns (total timed calls, median ns per call).
pub fn measure(f: &mut dyn FnMut(), o: &Opts) -> (u64, f64) {
    // Warmup with doubling batches; estimate the per-call cost.
    let t0 = Instant::now();
    let warm = o.warmup_ms as f64 * 1e6;
    let mut n: u64 = 0;
    let mut batch: u64 = 1;
    let mut elapsed;
    loop {
        for _ in 0..batch {
            f();
        }
        n += batch;
        elapsed = t0.elapsed().as_nanos() as f64;
        if elapsed >= warm {
            break;
        }
        batch = (batch * 2).min(1 << 20);
    }
    let est = (elapsed / n as f64).max(0.1);
    let iters = ((o.time_ms as f64 * 1e6) / est).max(1.0) as u64;
    let mut per = Vec::with_capacity(o.samples);
    let mut total = 0;
    for _ in 0..o.samples.max(1) {
        let t = Instant::now();
        for _ in 0..iters {
            f();
        }
        let dt = t.elapsed().as_nanos() as f64;
        per.push(dt / iters as f64);
        total += iters;
    }
    per.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let m = per.len();
    let median = if m % 2 == 1 { per[m / 2] } else { (per[m / 2 - 1] + per[m / 2]) / 2.0 };
    (total, median)
}

/// Run all matching cases on one backend, emitting records and log lines through callbacks.
pub fn run(
    b: &dyn Backend,
    f: &Filter,
    o: &Opts,
    env: &Env,
    on_record: &mut dyn FnMut(&Record),
    log: &mut dyn FnMut(&str),
) -> usize {
    let mut n = 0;
    for (c, na) in plan(b, f) {
        let label = format!(
            "{} {} {} {}{}",
            b.name(),
            c.category,
            c.alg,
            c.op,
            c.size.map(|s| format!(" {s}B")).unwrap_or_default()
        );
        if let Some(r) = na {
            log(&format!("N/A   {label}: {r}"));
            continue;
        }
        let mut p = match prepare(b, &c) {
            Ok(p) => p,
            Err(e) => {
                log(&format!("ERROR {label}: {e}"));
                continue;
            }
        };
        let (calls, ns_call) = measure(&mut *p.f, o);
        let rec = Record {
            target: env.target.clone(),
            runtime: env.runtime.clone(),
            emulated: env.emulated,
            library: b.library().to_string(),
            library_version: b.library_version(c.alg),
            backend: b.name().to_string(),
            category: c.category.to_string(),
            alg: c.alg.to_string(),
            op: c.op.to_string(),
            size: c.size,
            iters: calls * p.per_call as u64,
            ns_per_op: ns_call / p.per_call as f64,
            note: p.note.take(),
        };
        log(&format!("{label}: {:.1} ns/op", rec.ns_per_op));
        on_record(&rec);
        n += 1;
    }
    n
}
