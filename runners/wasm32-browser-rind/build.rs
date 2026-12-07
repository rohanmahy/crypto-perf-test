// Record RUSTFLAGS / target / profile for `info()` (results notes).
fn main() {
    let rf = std::env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default().replace('\x1f', " ");
    println!("cargo:rustc-env=CPTB_RUSTFLAGS={rf}");
    println!("cargo:rustc-env=CPTB_TARGET={}", std::env::var("TARGET").unwrap_or_default());
    println!("cargo:rustc-env=CPTB_PROFILE={}", std::env::var("PROFILE").unwrap_or_default());
    println!("cargo:rerun-if-changed=build.rs");
}
