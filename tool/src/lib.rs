//! crypto-perf-test core: backend-neutral verification and benchmarking.
//!
//! The library target contains everything except argument parsing and file I/O, so that a
//! WASI CLI and a wasm-bindgen browser wrapper can share it. Nothing here may depend on
//! threads, the filesystem or native-only crates.

pub mod alg;
pub mod api;
pub mod backend;
pub mod bench;
pub mod hybrid;
pub mod record;
pub mod report;
pub mod util;
pub mod vectors;
pub mod verify;

/// Default `target` label for records (SPEC.md target names), from the compile target.
pub fn default_target() -> &'static str {
    if cfg!(all(target_arch = "wasm32", target_os = "wasi")) {
        "wasm32-wasi"
    } else if cfg!(target_arch = "wasm32") {
        "wasm32-browser"
    } else if cfg!(all(target_arch = "aarch64", target_os = "linux")) {
        "aarch64-linux"
    } else if cfg!(all(target_arch = "x86_64", target_os = "linux")) {
        "amd64-linux"
    } else if cfg!(all(target_arch = "aarch64", target_os = "macos")) {
        "aarch64-macos"
    } else if cfg!(all(target_arch = "x86_64", target_os = "macos")) {
        "amd64-macos"
    } else {
        "unknown"
    }
}

/// Default `runtime` label.
pub fn default_runtime() -> &'static str {
    if cfg!(all(target_arch = "wasm32", target_os = "wasi")) {
        "wasmtime"
    } else if cfg!(target_arch = "wasm32") {
        "browser"
    } else {
        "native"
    }
}

/// CPU features detected at runtime (for results notes).
pub fn cpu_features() -> Vec<&'static str> {
    #[allow(unused_mut)]
    let mut v = Vec::new();
    #[cfg(target_arch = "aarch64")]
    {
        macro_rules! f {
            ($($name:tt),*) => { $( if std::arch::is_aarch64_feature_detected!($name) { v.push($name); } )* };
        }
        f!("neon", "aes", "pmull", "sha2", "sha3", "sve", "sve2", "dit");
    }
    #[cfg(target_arch = "x86_64")]
    {
        macro_rules! f {
            ($($name:tt),*) => { $( if std::arch::is_x86_feature_detected!($name) { v.push($name); } )* };
        }
        f!("aes", "pclmulqdq", "sha", "avx", "avx2", "bmi2", "adx", "avx512f", "vaes", "vpclmulqdq");
    }
    #[cfg(target_arch = "wasm32")]
    {
        if cfg!(target_feature = "simd128") {
            v.push("simd128");
        }
    }
    v
}
