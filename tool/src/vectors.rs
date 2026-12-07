//! Test-vector loading (`vectors/*.json`, schema in SPEC.md). Parsing works on JSON text so the
//! browser wrapper can pass file contents in without filesystem access.

use crate::util::unhex;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Vector {
    pub category: String,
    pub alg: String,
    pub id: String,
    pub source: String,
    pub obj: serde_json::Map<String, Value>,
}

impl Vector {
    /// Hex field as bytes (None if absent).
    pub fn b(&self, k: &str) -> Option<Vec<u8>> {
        self.obj.get(k).and_then(|v| v.as_str()).map(|s| unhex(s).expect("vector hex"))
    }
    pub fn has(&self, k: &str) -> bool {
        self.obj.contains_key(k)
    }
    pub fn s(&self, k: &str) -> Option<&str> {
        self.obj.get(k).and_then(|v| v.as_str())
    }
    pub fn n(&self, k: &str) -> Option<usize> {
        self.obj.get(k).and_then(|v| v.as_u64()).map(|x| x as usize)
    }
    pub fn flag(&self, k: &str) -> Option<bool> {
        self.obj.get(k).and_then(|v| v.as_bool())
    }
    pub fn valid(&self) -> bool {
        self.s("result").map_or(true, |r| r == "valid")
    }
}

/// Parse one vectors file (e.g. the contents of `kem.json`) for `category`.
pub fn parse(category: &str, json: &str) -> Result<Vec<Vector>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("{category}.json: {e}"))?;
    let arr = v
        .get("vectors")
        .and_then(|a| a.as_array())
        .ok_or_else(|| format!("{category}.json: missing \"vectors\" array"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item.as_object().ok_or("vector is not an object")?.clone();
        let get = |k: &str| obj.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        out.push(Vector { category: category.to_string(), alg: get("alg"), id: get("id"), source: get("source"), obj });
    }
    Ok(out)
}
