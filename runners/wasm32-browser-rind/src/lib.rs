//! wasm-bindgen wrapper exposing `cpt` (rind backend) to JavaScript for the wasm32-browser runs.
//!
//! - `info()`            -> text with target, RUSTFLAGS, cpu features, backend details
//! - `list()`            -> markdown support matrix (`cpt list`)
//! - `verify(json)`      -> JSON {lines, summary, pass, fail, skip}; input
//!                          {"backend": "rind", "vectors": {"kem": "<kem.json text>", ...}}
//! - `bench(opts, on_record, on_log)` -> number of records; opts is a JSON string with
//!   backend/category/alg/op (comma lists), time_ms, samples, warmup_ms, target, runtime, emulated.
//!   Each record is passed to `on_record` as a JSONL line (`Record::to_line`).

use cpt::{alg, backend, bench, report, vectors, verify};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

fn backends(names: &[String]) -> Result<Vec<&'static dyn cpt::api::Backend>, String> {
    if names.is_empty() {
        return Ok(backend::all());
    }
    names.iter().map(|n| backend::find(n).ok_or_else(|| format!("backend {n:?} not compiled in"))).collect()
}

fn list_field(v: &Value, k: &str) -> Vec<String> {
    match v.get(k) {
        Some(Value::String(s)) => s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    }
}

#[wasm_bindgen]
pub fn info() -> String {
    let mut s = String::new();
    s += &format!("target: {}\n", env!("CPTB_TARGET"));
    s += &format!("profile: {}\n", env!("CPTB_PROFILE"));
    s += &format!("rustflags: {}\n", env!("CPTB_RUSTFLAGS"));
    s += &format!("default record target/runtime: {} / {}\n", cpt::default_target(), cpt::default_runtime());
    s += &format!("cpu features: {}\n", cpt::cpu_features().join(" "));
    for b in backend::all() {
        s += &format!("backend {}: {}\n", b.name(), b.details().join("; "));
    }
    s
}

#[wasm_bindgen]
pub fn list() -> String {
    report::list(&backend::all())
}

#[wasm_bindgen]
pub fn verify(input: &str) -> Result<String, JsError> {
    let v: Value = serde_json::from_str(input).map_err(|e| JsError::new(&e.to_string()))?;
    let bs = backends(&list_field(&v, "backend")).map_err(|e| JsError::new(&e))?;
    let verbose = v.get("verbose").and_then(|x| x.as_bool()).unwrap_or(false);
    let mut sets = Vec::new();
    for &cat in alg::CATEGORIES {
        let text = v["vectors"][cat].as_str().ok_or_else(|| JsError::new(&format!("missing vectors.{cat}")))?;
        sets.push((cat, vectors::parse(cat, text).map_err(|e| JsError::new(&e))?));
    }
    let mut lines = Vec::new();
    let mut summary = Vec::new();
    let (mut tp, mut tf, mut ts) = (0, 0, 0);
    for b in bs {
        let mut all = Vec::new();
        for (cat, vs) in &sets {
            let rs = verify::verify_category(b, cat, vs);
            for r in &rs {
                if verbose || r.status != verify::Status::Pass || !r.skipped.is_empty() {
                    lines.push(r.line());
                }
            }
            let (p, f, s) = verify::counts(&rs);
            summary.push(format!("{:<10} {:<5} pass {:>3}  fail {:>3}  skip {:>3}", b.name(), cat, p, f, s));
            all.extend(rs);
        }
        let (p, f, s) = verify::counts(&all);
        let partial = all.iter().filter(|r| r.status == verify::Status::Pass && !r.skipped.is_empty()).count();
        summary.push(format!(
            "{:<10} TOTAL pass {:>3}  fail {:>3}  skip {:>3}  (of the passes, {partial} skipped some sub-checks)",
            b.name(),
            p,
            f,
            s
        ));
        tp += p;
        tf += f;
        ts += s;
    }
    Ok(json!({"lines": lines, "summary": summary, "pass": tp, "fail": tf, "skip": ts}).to_string())
}

#[wasm_bindgen]
pub fn bench(opts: &str, on_record: &js_sys::Function, on_log: &js_sys::Function) -> Result<u32, JsError> {
    let v: Value = serde_json::from_str(opts).map_err(|e| JsError::new(&e.to_string()))?;
    let bs = backends(&list_field(&v, "backend")).map_err(|e| JsError::new(&e))?;
    let filter = bench::Filter {
        categories: list_field(&v, "category"),
        algs: list_field(&v, "alg"),
        ops: list_field(&v, "op"),
    };
    let mut o = bench::Opts::default();
    if let Some(x) = v.get("time_ms").and_then(|x| x.as_u64()) {
        o.time_ms = x;
    }
    if let Some(x) = v.get("samples").and_then(|x| x.as_u64()) {
        o.samples = x as usize;
    }
    if let Some(x) = v.get("warmup_ms").and_then(|x| x.as_u64()) {
        o.warmup_ms = x;
    }
    let env = bench::Env {
        target: v.get("target").and_then(|x| x.as_str()).unwrap_or(cpt::default_target()).to_string(),
        runtime: v.get("runtime").and_then(|x| x.as_str()).unwrap_or(cpt::default_runtime()).to_string(),
        emulated: v.get("emulated").and_then(|x| x.as_bool()).unwrap_or(false),
    };
    let mut total = 0;
    for b in bs {
        total += bench::run(
            b,
            &filter,
            &o,
            &env,
            &mut |r| {
                let _ = on_record.call1(&JsValue::NULL, &JsValue::from_str(&r.to_line()));
            },
            &mut |l| {
                let _ = on_log.call1(&JsValue::NULL, &JsValue::from_str(l));
            },
        );
    }
    Ok(total as u32)
}
