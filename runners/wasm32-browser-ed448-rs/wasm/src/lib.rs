//! wasm-bindgen wrapper: exposes `cpt` verify / bench / list / info to JavaScript.
//! Vectors come in as JSON strings; bench records stream to a JS callback as JSONL lines.
use cpt::{alg, backend, bench, report, verify};
use wasm_bindgen::prelude::*;

fn backends(name: &str) -> Result<Vec<&'static dyn cpt::api::Backend>, JsError> {
    if name.is_empty() {
        return Ok(backend::all());
    }
    backend::find(name).map(|b| vec![b]).ok_or_else(|| JsError::new(&format!("backend {name:?} not compiled in")))
}

fn split(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// `cpt list` output (markdown).
#[wasm_bindgen]
pub fn list() -> String {
    report::list(&backend::all())
}

/// `cpt info`-like output.
#[wasm_bindgen]
pub fn info() -> String {
    let mut s = String::new();
    s += "target: wasm32-unknown-unknown (wasm-bindgen)\n";
    s += &format!("simd128 (compile-time): {}\n", cfg!(target_feature = "simd128"));
    s += &format!("default record target/runtime: {} / {}\n", cpt::default_target(), cpt::default_runtime());
    s += &format!("cpu features: {}\n", cpt::cpu_features().join(" "));
    for b in backend::all() {
        s += &format!("backend {}: {}\n", b.name(), b.details().join("; "));
    }
    s
}

/// Run vectors. `vectors` is a JSON object `{ "kem": "<kem.json text>", ... }`.
/// Returns the same text `cpt verify` prints; the last line is `RESULT pass=.. fail=.. skip=..`.
#[wasm_bindgen]
pub fn verify(backend_name: &str, vectors: &str, verbose: bool) -> Result<String, JsError> {
    let map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(vectors).map_err(|e| JsError::new(&format!("vectors map: {e}")))?;
    let mut sets = Vec::new();
    for &cat in alg::CATEGORIES {
        let text = map.get(cat).and_then(|v| v.as_str()).ok_or_else(|| JsError::new(&format!("missing {cat}")))?;
        sets.push((cat, cpt::vectors::parse(cat, text).map_err(|e| JsError::new(&e))?));
    }
    let mut out = String::new();
    let mut summary = Vec::new();
    let (mut tp, mut tf, mut ts) = (0, 0, 0);
    for b in backends(backend_name)? {
        let mut all = Vec::new();
        for (cat, vs) in &sets {
            let rs = verify::verify_category(b, cat, vs);
            for r in &rs {
                if verbose || r.status != verify::Status::Pass || !r.skipped.is_empty() {
                    out += &r.line();
                    out.push('\n');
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
    out += "\n# summary\n";
    for s in summary {
        out += &s;
        out.push('\n');
    }
    out += &format!("RESULT pass={tp} fail={tf} skip={ts}\n");
    Ok(out)
}

/// Run benchmarks. Each record is passed to `on_record(jsonl_line)`, each progress / N/A line
/// to `on_log(line)`. Returns the JSONL text of all records. Empty filter strings = all.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn bench(
    backend_name: &str,
    categories: &str,
    algs: &str,
    ops: &str,
    time_ms: u32,
    samples: u32,
    warmup_ms: u32,
    target: &str,
    runtime: &str,
    emulated: bool,
    on_record: &js_sys::Function,
    on_log: &js_sys::Function,
) -> Result<String, JsError> {
    let filter = bench::Filter { categories: split(categories), algs: split(algs), ops: split(ops) };
    let o = bench::Opts { time_ms: time_ms as u64, samples: samples as usize, warmup_ms: warmup_ms as u64 };
    let env = bench::Env { target: target.into(), runtime: runtime.into(), emulated };
    let mut out = String::new();
    for b in backends(backend_name)? {
        bench::run(
            b,
            &filter,
            &o,
            &env,
            &mut |r| {
                let line = r.to_line();
                on_record.call1(&JsValue::NULL, &JsValue::from_str(&line)).ok();
                out += &line;
                out.push('\n');
            },
            &mut |l| {
                on_log.call1(&JsValue::NULL, &JsValue::from_str(l)).ok();
            },
        );
    }
    Ok(out)
}
