//! Benchmark output records (one JSON object per line, SPEC.md "Output record").

use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub target: String,
    pub runtime: String,
    pub emulated: bool,
    pub library: String,
    pub library_version: String,
    pub backend: String,
    pub category: String,
    pub alg: String,
    pub op: String,
    pub size: Option<usize>,
    pub iters: u64,
    pub ns_per_op: f64,
    pub note: Option<String>,
}

impl Record {
    pub fn ops_per_sec(&self) -> f64 {
        if self.ns_per_op > 0.0 {
            1e9 / self.ns_per_op
        } else {
            0.0
        }
    }

    /// MB/s with MB = 1e6 bytes: size / ns_per_op * 1e3. None when size is None.
    pub fn mb_per_sec(&self) -> Option<f64> {
        self.size.filter(|_| self.ns_per_op > 0.0).map(|s| s as f64 / self.ns_per_op * 1e3)
    }

    pub fn to_json(&self) -> Value {
        json!({
            "target": self.target,
            "runtime": self.runtime,
            "emulated": self.emulated,
            "library": self.library,
            "library_version": self.library_version,
            "backend": self.backend,
            "category": self.category,
            "alg": self.alg,
            "op": self.op,
            "size": self.size,
            "iters": self.iters,
            "ns_per_op": round(self.ns_per_op, 3),
            "ops_per_sec": round(self.ops_per_sec(), 1),
            "mb_per_sec": self.mb_per_sec().map(|m| round(m, 3)),
            "note": self.note,
        })
    }

    /// Serialize as one JSONL line (no trailing newline). Field order follows SPEC.md.
    pub fn to_line(&self) -> String {
        // serde_json's default Map is a BTreeMap (alphabetical); emit SPEC order explicitly.
        let v = self.to_json();
        let keys = [
            "target", "runtime", "emulated", "library", "library_version", "backend", "category", "alg", "op",
            "size", "iters", "ns_per_op", "ops_per_sec", "mb_per_sec", "note",
        ];
        let parts: Vec<String> = keys.iter().map(|k| format!("\"{k}\":{}", v[*k])).collect();
        format!("{{{}}}", parts.join(","))
    }

    pub fn from_json(v: &Value) -> Result<Record, String> {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string).ok_or(format!("missing {k}"));
        Ok(Record {
            target: s("target")?,
            runtime: s("runtime").unwrap_or_default(),
            emulated: v.get("emulated").and_then(|x| x.as_bool()).unwrap_or(false),
            library: s("library")?,
            library_version: s("library_version").unwrap_or_default(),
            backend: s("backend").unwrap_or_default(),
            category: s("category")?,
            alg: s("alg")?,
            op: s("op")?,
            size: v.get("size").and_then(|x| x.as_u64()).map(|x| x as usize),
            iters: v.get("iters").and_then(|x| x.as_u64()).unwrap_or(0),
            ns_per_op: v.get("ns_per_op").and_then(|x| x.as_f64()).ok_or("missing ns_per_op")?,
            note: v.get("note").and_then(|x| x.as_str()).map(str::to_string),
        })
    }

    pub fn parse_line(line: &str) -> Result<Record, String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        Record::from_json(&v)
    }
}

fn round(x: f64, digits: i32) -> f64 {
    let m = 10f64.powi(digits);
    (x * m).round() / m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(size: Option<usize>) -> Record {
        Record {
            target: "aarch64-linux".into(),
            runtime: "docker linux/arm64".into(),
            emulated: false,
            library: "openssl".into(),
            library_version: "3.5.10".into(),
            backend: "openssl".into(),
            category: "aead".into(),
            alg: "AES-128-GCM".into(),
            op: "encrypt".into(),
            size,
            iters: 123456,
            ns_per_op: 812.3,
            note: None,
        }
    }

    #[test]
    fn derived_fields() {
        let r = sample(Some(1024));
        // SPEC example: 1024 B at 812.3 ns -> 1260.6 MB/s, 1231072 ops/s.
        assert!((r.mb_per_sec().unwrap() - 1260.618).abs() < 0.01);
        assert!((r.ops_per_sec() - 1231072.26).abs() < 0.1);
        assert_eq!(sample(None).mb_per_sec(), None);
    }

    #[test]
    fn line_roundtrip_and_order() {
        let r = sample(Some(1024));
        let line = r.to_line();
        assert!(line.starts_with("{\"target\":\"aarch64-linux\",\"runtime\":"));
        assert!(line.contains("\"size\":1024,\"iters\":123456,\"ns_per_op\":812.3,"));
        assert!(line.ends_with("\"note\":null}"));
        assert_eq!(Record::parse_line(&line).unwrap(), r);
        let r2 = sample(None);
        let line2 = r2.to_line();
        assert!(line2.contains("\"size\":null") && line2.contains("\"mb_per_sec\":null"));
        assert_eq!(Record::parse_line(&line2).unwrap(), r2);
    }
}
