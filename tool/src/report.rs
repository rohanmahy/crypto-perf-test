//! `cpt report`: markdown comparison tables from JSONL records, and the `cpt list` matrix.

use crate::alg;
use crate::api::Backend;
use crate::record::Record;
use std::collections::BTreeMap;
use std::fmt::Write;

/// Column label for a record: library (with version for OpenSSL, where versions are compared
/// against each other) @ target, flagged when emulated.
pub fn column(r: &Record) -> String {
    let lib = if r.library == "openssl" { format!("openssl-{}", r.library_version) } else { r.library.clone() };
    let emu = if r.emulated { " (emulated)" } else { "" };
    format!("{lib} @ {}{emu}", r.target)
}

pub fn fmt_ns(ns: f64) -> String {
    if ns >= 1e6 {
        format!("{:.2} ms", ns / 1e6)
    } else if ns >= 1e3 {
        format!("{:.2} µs", ns / 1e3)
    } else {
        format!("{:.1} ns", ns)
    }
}

/// Markdown tables, one per category. Each cell is ns/op and the factor relative to the fastest
/// column in that row (fastest in bold). Sized rows also show MB/s.
pub fn markdown(records: &[Record]) -> String {
    let mut out = String::new();
    // Last record wins for duplicate (column, case).
    let mut cols: Vec<String> = Vec::new();
    for r in records {
        let c = column(r);
        if !cols.contains(&c) {
            cols.push(c);
        }
    }
    cols.sort();
    for &cat in alg::CATEGORIES {
        let rs: Vec<&Record> = records.iter().filter(|r| r.category == cat).collect();
        if rs.is_empty() {
            continue;
        }
        let used: Vec<&String> = cols.iter().filter(|c| rs.iter().any(|r| &&column(r) == c)).collect();
        let _ = writeln!(out, "## {cat}\n");
        let _ = write!(out, "| alg | op | size |");
        for c in &used {
            let _ = write!(out, " {c} |");
        }
        let _ = writeln!(out);
        let _ = write!(out, "|---|---|---:|");
        for _ in &used {
            let _ = write!(out, "---:|");
        }
        let _ = writeln!(out);
        // Rows in canonical alg/op order, then size.
        let mut rows: BTreeMap<(usize, usize, usize), BTreeMap<String, &Record>> = BTreeMap::new();
        for r in &rs {
            let ai = alg::algs(cat).iter().position(|a| *a == r.alg).unwrap_or(999);
            let oi = alg::ops(cat).iter().position(|o| *o == r.op).unwrap_or(999);
            rows.entry((ai, oi, r.size.unwrap_or(0))).or_default().insert(column(r), r);
        }
        for ((_, _, _), m) in rows {
            let any = m.values().next().unwrap();
            let best = m.values().map(|r| r.ns_per_op).fold(f64::INFINITY, f64::min);
            let size = any.size.map(|s| s.to_string()).unwrap_or_else(|| "-".into());
            let _ = write!(out, "| {} | {} | {} |", any.alg, any.op, size);
            for c in &used {
                match m.get(*c) {
                    Some(r) => {
                        let rel = r.ns_per_op / best;
                        let mut cell = fmt_ns(r.ns_per_op);
                        if let Some(mb) = r.mb_per_sec() {
                            cell += &format!(", {:.0} MB/s", mb);
                        }
                        if m.len() > 1 {
                            if rel < 1.0005 {
                                cell = format!("**{cell}**");
                            } else {
                                cell += &format!(" ({rel:.2}×)");
                            }
                        }
                        let _ = write!(out, " {cell} |");
                    }
                    None => {
                        let _ = write!(out, " N/A |");
                    }
                }
            }
            let _ = writeln!(out);
        }
        let _ = writeln!(out);
    }
    out
}

/// The `cpt list` output: backends, details, and a markdown support matrix with N/A reasons.
pub fn list(backends: &[&'static dyn Backend]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# cpt {}\n", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(out, "build target: {}, profile: {}\n", env!("CPT_TARGET"), env!("CPT_PROFILE"));
    for b in backends {
        let _ = writeln!(out, "## backend `{}` (library `{}`)\n", b.name(), b.library());
        for d in b.details() {
            let _ = writeln!(out, "- {d}");
        }
        for n in b.import_notes() {
            let _ = writeln!(out, "- vector-import limitation: {n}");
        }
        let _ = writeln!(out);
    }
    let _ = writeln!(out, "## Support matrix\n");
    let _ = writeln!(out, "`yes` = measured; `N/A[n]` = not supported, reason below.\n");
    let _ = write!(out, "| category | alg | op |");
    for b in backends {
        let _ = write!(out, " {} |", b.name());
    }
    let _ = writeln!(out);
    let _ = write!(out, "|---|---|---|");
    for _ in backends {
        let _ = write!(out, "---|");
    }
    let _ = writeln!(out);
    let mut reasons: Vec<String> = Vec::new();
    for &cat in alg::CATEGORIES {
        for &a in alg::algs(cat) {
            for &op in alg::ops(cat) {
                let _ = write!(out, "| {cat} | {a} | {op} |");
                for b in backends {
                    match alg::support(*b, cat, a, op) {
                        None => {
                            let _ = write!(out, " yes |");
                        }
                        Some(r) => {
                            let r = format!("{}: {r}", b.name());
                            let i = match reasons.iter().position(|x| *x == r) {
                                Some(i) => i,
                                None => {
                                    reasons.push(r);
                                    reasons.len() - 1
                                }
                            };
                            let _ = write!(out, " N/A[{}] |", i + 1);
                        }
                    }
                }
                let _ = writeln!(out);
            }
        }
    }
    let _ = writeln!(out, "\nN/A reasons:\n");
    for (i, r) in reasons.iter().enumerate() {
        let _ = writeln!(out, "{}. {r}", i + 1);
    }
    out
}
