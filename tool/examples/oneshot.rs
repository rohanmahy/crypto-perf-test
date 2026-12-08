//! One-shot (raw key bytes) vs cached-key timings for p384-rs and ed448-rs, for results notes.
//! Not part of `cpt bench` / the JSONL results. Uses the same timing harness (`cpt::bench::measure`).
//!
//!   cargo run --release --features p384-rs,ed448-rs --example oneshot -- [--time-ms 500] [--samples 3]
//!
//! Signing draws OS randomness (getrandom) inside the timed call where the API needs it
//! (p384-rs ECDSA), exactly like the `p384-rs` backend; Ed448 signing is deterministic.

use cpt::bench::{measure, Opts};
use ed448_rs::ed448;
use p384_rs::ecdsa;
use std::hint::black_box;

fn rnd<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).unwrap();
    b
}

fn main() {
    let mut o = Opts::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--time-ms" => o.time_ms = args[i + 1].parse().unwrap(),
            "--samples" => o.samples = args[i + 1].parse().unwrap(),
            "--warmup-ms" => o.warmup_ms = args[i + 1].parse().unwrap(),
            a => panic!("unknown argument {a}"),
        }
        i += 2;
    }
    println!("# one-shot vs cached keys, target {}", cpt::default_target());
    println!("time-ms {} samples {} warmup-ms {}\n", o.time_ms, o.samples, o.warmup_ms);
    println!("| library | operation | ns/op |");
    println!("|---|---|---:|");
    let row = |lib: &str, name: &str, f: &mut dyn FnMut()| {
        let (_, ns) = measure(f, &o);
        println!("| {lib} | {name} | {ns:.0} |");
        ns
    };

    // ---------------------------------------------------------------- p384-rs ECDSA
    let msg: [u8; 32] = rnd();
    let (mut sk, mut pk) = ([0u8; 48], [0u8; 97]);
    ecdsa::keygen(&rnd(), &mut sk, &mut pk);
    let signer = ecdsa::SigningKey::from_bytes(&sk).unwrap();
    let vk = ecdsa::VerifyingKey::from_bytes(&pk).unwrap();
    let mut sig = [0u8; 96];
    signer.sign(&msg, &rnd(), &mut sig).unwrap();
    let l = "p384-rs";
    row(l, "ecdsa::keygen (+getrandom 64 B)", &mut || {
        let (mut s, mut p) = ([0u8; 48], [0u8; 97]);
        ecdsa::keygen(&rnd(), &mut s, &mut p);
        black_box((s, p));
    });
    row(l, "SigningKey::from_bytes (setup)", &mut || {
        black_box(ecdsa::SigningKey::from_bytes(black_box(&sk)).unwrap());
    });
    row(l, "VerifyingKey::from_bytes (setup)", &mut || {
        black_box(ecdsa::VerifyingKey::from_bytes(black_box(&pk)).unwrap());
    });
    let a = row(l, "sign one-shot ecdsa::sign(&sk_bytes) (+getrandom)", &mut || {
        let mut s = [0u8; 96];
        ecdsa::sign(black_box(&sk), &msg, &rnd(), &mut s).unwrap();
        black_box(s);
    });
    let b = row(l, "sign cached SigningKey::sign (+getrandom) [benchmarked]", &mut || {
        let mut s = [0u8; 96];
        signer.sign(black_box(&msg), &rnd(), &mut s).unwrap();
        black_box(s);
    });
    println!("| {l} | sign one-shot / cached | {:.2}x |", a / b);
    let a = row(l, "verify one-shot ecdsa::verify(&pk_bytes)", &mut || {
        black_box(ecdsa::verify(black_box(&pk), &msg, &sig).is_ok());
    });
    let b = row(l, "verify cached VerifyingKey::verify [benchmarked]", &mut || {
        black_box(vk.verify(black_box(&msg), &sig).is_ok());
    });
    println!("| {l} | verify one-shot / cached | {:.2}x |", a / b);

    // ---------------------------------------------------------------- ed448-rs Ed448
    let seed: [u8; 57] = rnd();
    let (mut esk, mut epk) = ([0u8; 57], [0u8; 57]);
    ed448::keygen(&seed, &mut esk, &mut epk);
    let esigner = ed448::SigningKey::from_bytes(&esk);
    let evk = ed448::VerifyingKey::from_bytes(&epk).unwrap();
    let mut esig = [0u8; 114];
    esigner.sign(&msg, &[], &mut esig).unwrap();
    let l = "ed448-rs";
    row(l, "SigningKey::from_bytes = keygen work (setup)", &mut || {
        black_box(ed448::SigningKey::from_bytes(black_box(&esk)));
    });
    row(l, "VerifyingKey::from_bytes (setup)", &mut || {
        black_box(ed448::VerifyingKey::from_bytes(black_box(&epk)).is_ok());
    });
    let a = row(l, "sign one-shot ed448::sign(&sk_bytes)", &mut || {
        let mut s = [0u8; 114];
        ed448::sign(black_box(&esk), &msg, &[], &mut s).unwrap();
        black_box(s);
    });
    let b = row(l, "sign cached SigningKey::sign [benchmarked]", &mut || {
        let mut s = [0u8; 114];
        esigner.sign(black_box(&msg), &[], &mut s).unwrap();
        black_box(s);
    });
    println!("| {l} | sign one-shot / cached | {:.2}x |", a / b);
    let a = row(l, "verify one-shot ed448::verify(&pk_bytes)", &mut || {
        black_box(ed448::verify(black_box(&epk), &msg, &[], &esig).is_ok());
    });
    let b = row(l, "verify cached VerifyingKey::verify [benchmarked]", &mut || {
        black_box(evk.verify(black_box(&msg), &[], &esig).is_ok());
    });
    println!("| {l} | verify one-shot / cached | {:.2}x |", a / b);
}
