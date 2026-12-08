//! `cpt` command-line interface (SPEC.md "CLI"). Argument parsing and file I/O only; all logic
//! lives in the library so the browser wrapper can reuse it.

use cpt::{alg, backend, bench, record::Record, report, vectors, verify};
use std::io::Write;
use std::process::ExitCode;

const USAGE: &str = "\
usage:
  cpt list
  cpt verify [--vectors DIR] [--backend B[,B..]] [-v|--verbose]
  cpt bench  [--backend B] [--category C] [--alg A] [--op O] [--time-ms 500] [--samples 3]
             [--warmup-ms 100] [--target T] [--runtime R] [--emulated] [--out FILE.jsonl] [--append]
  cpt report FILE.jsonl...
  cpt info                                   # toolchain/CPU details for results notes

Comma-separated lists are accepted for --backend/--category/--alg/--op.";

struct Args {
    rest: Vec<String>,
}

impl Args {
    fn take(&mut self, name: &str) -> Option<String> {
        let i = self.rest.iter().position(|a| a == name)?;
        if i + 1 >= self.rest.len() {
            eprintln!("missing value for {name}");
            std::process::exit(2);
        }
        let v = self.rest.remove(i + 1);
        self.rest.remove(i);
        Some(v)
    }
    fn flag(&mut self, names: &[&str]) -> bool {
        if let Some(i) = self.rest.iter().position(|a| names.contains(&a.as_str())) {
            self.rest.remove(i);
            true
        } else {
            false
        }
    }
    fn list(&mut self, name: &str) -> Vec<String> {
        self.take(name)
            .map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default()
    }
    fn done(&self) {
        if let Some(a) = self.rest.first() {
            eprintln!("unexpected argument: {a}\n{USAGE}");
            std::process::exit(2);
        }
    }
}

fn backends(names: &[String]) -> Vec<&'static dyn cpt::api::Backend> {
    let all = backend::all();
    if all.is_empty() {
        eprintln!("no backends compiled in (enable a cargo feature: rustcrypto, aws-lc-rs, openssl, rind, p384-rs, ed448-rs)");
        std::process::exit(2);
    }
    if names.is_empty() {
        return all;
    }
    names
        .iter()
        .map(|n| {
            backend::find(n).unwrap_or_else(|| {
                let have: Vec<_> = all.iter().map(|b| b.name()).collect();
                eprintln!("backend {n:?} not compiled in (have: {})", have.join(", "));
                std::process::exit(2);
            })
        })
        .collect()
}

fn vectors_dir(arg: Option<String>) -> std::path::PathBuf {
    if let Some(d) = arg.or_else(|| std::env::var("CPT_VECTORS").ok()) {
        return d.into();
    }
    for c in ["vectors", "../vectors", "../../vectors"] {
        if std::path::Path::new(c).join("kem.json").exists() {
            return c.into();
        }
    }
    "vectors".into()
}

fn main() -> ExitCode {
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() || argv[0] == "-h" || argv[0] == "--help" {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let cmd = argv.remove(0);
    let a = Args { rest: argv };
    match cmd.as_str() {
        "list" => {
            a.done();
            print!("{}", report::list(&backend::all()));
            ExitCode::SUCCESS
        }
        "info" => {
            a.done();
            println!("target: {}", env!("CPT_TARGET"));
            println!("profile: {}", env!("CPT_PROFILE"));
            println!("rustflags: {}", env!("CPT_RUSTFLAGS"));
            println!("default record target/runtime: {} / {}", cpt::default_target(), cpt::default_runtime());
            println!("cpu features: {}", cpt::cpu_features().join(" "));
            for b in backend::all() {
                println!("backend {}: {}", b.name(), b.details().join("; "));
            }
            ExitCode::SUCCESS
        }
        "verify" => cmd_verify(a),
        "bench" => cmd_bench(a),
        "report" => {
            let files = a.rest.clone();
            if files.is_empty() {
                eprintln!("report: no input files");
                return ExitCode::from(2);
            }
            let mut recs = Vec::new();
            for f in &files {
                let text = match std::fs::read_to_string(f) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("{f}: {e}");
                        return ExitCode::from(1);
                    }
                };
                for (i, line) in text.lines().enumerate() {
                    if line.trim().is_empty() {
                        continue;
                    }
                    match Record::parse_line(line) {
                        Ok(r) => recs.push(r),
                        Err(e) => eprintln!("{f}:{}: skipping bad record: {e}", i + 1),
                    }
                }
            }
            print!("{}", report::markdown(&recs));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("unknown command {cmd:?}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn cmd_verify(mut a: Args) -> ExitCode {
    let dir = vectors_dir(a.take("--vectors"));
    let bs = backends(&a.list("--backend"));
    let verbose = a.flag(&["-v", "--verbose"]);
    a.done();
    let mut sets = Vec::new();
    for &cat in alg::CATEGORIES {
        let p = dir.join(format!("{cat}.json"));
        let text = match std::fs::read_to_string(&p) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{}: {e}", p.display());
                return ExitCode::from(2);
            }
        };
        match vectors::parse(cat, &text) {
            Ok(v) => sets.push((cat, v)),
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        }
    }
    let mut any_fail = false;
    let mut summary = Vec::new();
    for b in bs {
        let mut all = Vec::new();
        for (cat, vs) in &sets {
            let rs = verify::verify_category(b, cat, vs);
            for r in &rs {
                if verbose || r.status != verify::Status::Pass || !r.skipped.is_empty() {
                    println!("{}", r.line());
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
        any_fail |= f > 0;
    }
    println!("\n# summary");
    for s in summary {
        println!("{s}");
    }
    if any_fail {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn cmd_bench(mut a: Args) -> ExitCode {
    let bs = backends(&a.list("--backend"));
    let filter = bench::Filter { categories: a.list("--category"), algs: a.list("--alg"), ops: a.list("--op") };
    let mut o = bench::Opts::default();
    let num = |v: Option<String>, d: u64| v.map(|s| s.parse::<u64>().expect("number")).unwrap_or(d);
    o.time_ms = num(a.take("--time-ms"), o.time_ms);
    o.samples = num(a.take("--samples"), o.samples as u64) as usize;
    o.warmup_ms = num(a.take("--warmup-ms"), o.warmup_ms);
    let env = bench::Env {
        target: a.take("--target").unwrap_or_else(|| cpt::default_target().into()),
        runtime: a.take("--runtime").unwrap_or_else(|| cpt::default_runtime().into()),
        emulated: a.flag(&["--emulated"]),
    };
    let out = a.take("--out");
    let append = a.flag(&["--append"]);
    a.done();
    let mut sink: Box<dyn Write> = match &out {
        Some(p) => {
            let f = std::fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(p);
            match f {
                Ok(f) => Box::new(f),
                Err(e) => {
                    eprintln!("{p}: {e}");
                    return ExitCode::from(1);
                }
            }
        }
        None => Box::new(std::io::stdout()),
    };
    let mut total = 0;
    for b in bs {
        total += bench::run(
            b,
            &filter,
            &o,
            &env,
            &mut |r| {
                writeln!(sink, "{}", r.to_line()).expect("write record");
                sink.flush().ok();
            },
            &mut |l| eprintln!("{l}"),
        );
    }
    eprintln!("{total} measurements written");
    ExitCode::SUCCESS
}
