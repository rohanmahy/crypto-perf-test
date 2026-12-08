//! Records the resolved versions of the crypto crates (from Cargo.lock) so `cpt` can report them
//! at runtime as `library_version`. Host-side only, so it does not affect wasm builds.
use std::{env, fs, path::PathBuf};

const CRATES: &[&str] = &[
    "aes-gcm", "chacha20poly1305", "sha2", "sha3", "shake", "hkdf", "p256", "p384", "p521",
    "ml-kem", "ml-dsa", "ed448-goldilocks", "x448", "x25519-dalek", "ed25519-dalek", "aegis",
    "aws-lc-rs", "aws-lc-sys", "openssl", "openssl-sys", "rind", "p384-rs", "ed448-rs",
];

/// Git dependencies whose pinned revision is reported too (`CPT_REV_<NAME>`, 7 hex digits).
const GIT_CRATES: &[&str] = &["p384-rs", "ed448-rs"];

fn main() {
    let mut dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let mut lock = None;
    loop {
        let p = dir.join("Cargo.lock");
        if p.exists() {
            lock = Some(p);
            break;
        }
        if !dir.pop() {
            break;
        }
    }
    let text = lock.as_ref().and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default();
    if let Some(p) = &lock {
        println!("cargo:rerun-if-changed={}", p.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
    for c in CRATES {
        let ver = find(&text, c).unwrap_or_else(|| "unknown".into());
        let key = format!("CPT_VER_{}", c.replace('-', "_").to_uppercase());
        println!("cargo:rustc-env={key}={ver}");
    }
    for c in GIT_CRATES {
        let rev = find_rev(&text, c).unwrap_or_else(|| "unknown".into());
        let key = format!("CPT_REV_{}", c.replace('-', "_").to_uppercase());
        println!("cargo:rustc-env={key}={rev}");
    }
    println!("cargo:rustc-env=CPT_TARGET={}", env::var("TARGET").unwrap_or_default());
    println!("cargo:rustc-env=CPT_PROFILE={}", env::var("PROFILE").unwrap_or_default());
    // Remember RUSTFLAGS for results notes.
    let rf = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default().replace('\x1f', " ");
    println!("cargo:rustc-env=CPT_RUSTFLAGS={rf}");
}

/// Returns the highest version of `name` in a Cargo.lock text.
fn find(lock: &str, name: &str) -> Option<String> {
    let mut best: Option<String> = None;
    let mut cur_name = None::<String>;
    for line in lock.lines() {
        if line.starts_with("[[package]]") {
            cur_name = None;
        } else if let Some(v) = line.strip_prefix("name = ") {
            cur_name = Some(v.trim_matches('"').to_string());
        } else if let Some(v) = line.strip_prefix("version = ") {
            if cur_name.as_deref() == Some(name) {
                let v = v.trim_matches('"').to_string();
                if best.as_ref().map_or(true, |b| vkey(&v) > vkey(b)) {
                    best = Some(v);
                }
            }
        }
    }
    best
}

/// Short git revision of `name` from its Cargo.lock `source = "git+URL?rev=..#<full sha>"`.
fn find_rev(lock: &str, name: &str) -> Option<String> {
    let mut cur_name = None::<String>;
    for line in lock.lines() {
        if line.starts_with("[[package]]") {
            cur_name = None;
        } else if let Some(v) = line.strip_prefix("name = ") {
            cur_name = Some(v.trim_matches('"').to_string());
        } else if let Some(v) = line.strip_prefix("source = ") {
            if cur_name.as_deref() == Some(name) {
                let sha = v.trim_matches('"').rsplit('#').next()?;
                return Some(sha.chars().take(7).collect());
            }
        }
    }
    None
}

fn vkey(v: &str) -> Vec<u64> {
    v.split(|c: char| c == '.' || c == '-').map(|p| p.parse().unwrap_or(0)).collect()
}
