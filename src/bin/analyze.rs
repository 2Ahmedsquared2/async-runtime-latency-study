//! Summarize one data/<host>/<pinned|unpinned>/ directory.
//! Usage:
//!   analyze [--pilot|--full] <dir>
//!     per cell and percentile: median of run-level values with exact and bootstrap 95% CIs
//!     (NA below 6 runs), IQR, robust CV, run and sample counts; max is listed raw only.
//!   analyze --compare <dir> <runtimeA> <runtimeB> [--prereg <file>]
//!     paired tests per workload and percentile family: permutation p (main), Holm within
//!     family over pre-registered ids, Hodges-Lehmann ratio with exact CI, Wilcoxon and
//!     paired-bootstrap cross-checks, and a winner call for primary tests only.
use async_runtime_latency::analysis::*;
use std::collections::BTreeMap;

const METRICS: [&str; 4] = ["p50", "p99", "p999", "p9999"];

struct Run { idx: u32, vals: BTreeMap<&'static str, f64>, max: f64, samples: u64, p99: f64 }

fn load(dir: &str) -> BTreeMap<(String, String), Vec<Run>> {
    let mut cells: BTreeMap<(String, String), Vec<Run>> = BTreeMap::new();
    let mut paths: Vec<_> = std::fs::read_dir(dir).expect("read dir").filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_name().unwrap().to_string_lossy().contains("_run")).collect();
    paths.sort();
    for p in paths {
        let v: serde_json::Value = match serde_json::from_str(&std::fs::read_to_string(&p).unwrap()) { Ok(v) => v, Err(_) => continue };
        let (Some(rt), Some(wl), Some(p99)) = (v["runtime"].as_str(), v["workload"].as_str(), v["p99"].as_f64()) else { continue };
        let name = p.file_stem().unwrap().to_string_lossy().to_string();
        let idx: u32 = name.rsplit("_run").next().and_then(|x| x.parse().ok()).expect("run index in file name");
        let vals = METRICS.iter().filter_map(|m| v[*m].as_f64().map(|x| (*m, x))).collect();
        cells.entry((rt.into(), wl.into())).or_default().push(Run {
            idx, vals, max: v["max"].as_f64().unwrap_or(0.0), samples: v["count"].as_u64().unwrap_or(0), p99 });
    }
    for runs in cells.values_mut() { runs.sort_by_key(|r| r.idx); }
    cells
}

fn na<T: std::fmt::Display>(o: Option<T>) -> String { o.map(|x| x.to_string()).unwrap_or_else(|| "NA".into()) }

fn seed_of(s: &str) -> u64 { s.bytes().fold(1469598103934665603u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211)) }

fn summary(mode: Mode, dir: &str) {
    let mut h = vec!["runtime".to_string(), "workload".into(), "n_runs".into(), "samples_min".into()];
    for m in METRICS {
        for c in ["median", "ci_exact_lo", "ci_exact_hi", "ci_boot_lo", "ci_boot_hi", "iqr", "robust_cv"] { h.push(format!("{m}_{c}")); }
    }
    h.extend(["p99_cv", "needs_more_runs", "max_min", "max_max", "max_per_run"].map(String::from));
    println!("{}", h.join(","));
    for ((rt, wl), runs) in &load(dir) {
        if runs.len() != mode.runs_per_cell() { eprintln!("warning: {rt}/{wl} has {} runs, expected {}", runs.len(), mode.runs_per_cell()); }
        let mut row = vec![rt.clone(), wl.clone(), runs.len().to_string(), runs.iter().map(|r| r.samples).min().unwrap_or(0).to_string()];
        for m in METRICS {
            let xs: Vec<f64> = runs.iter().filter_map(|r| r.vals.get(m).copied()).collect();
            if xs.len() != runs.len() || xs.is_empty() { row.extend(std::iter::repeat_n("NA".to_string(), 7)); continue; }
            let c = cell_summary(&xs, seed_of(&format!("{rt}/{wl}/{m}")));
            row.extend([c.median.to_string(), na(c.ci_exact.map(|x| x.lo)), na(c.ci_exact.map(|x| x.hi)),
                na(c.ci_bootstrap.map(|x| x.lo)), na(c.ci_bootstrap.map(|x| x.hi)), c.iqr.to_string(),
                na(c.robust_cv.map(|x| format!("{x:.4}")))]);
        }
        let rs: Vec<RunSummary> = runs.iter().map(|r| RunSummary { p50: 0.0, p99: r.p99, p999: 0.0, p9999: 0.0, max: r.max, samples: r.samples }).collect();
        let p99: Vec<f64> = runs.iter().map(|r| r.p99).collect();
        let m = max_report(&rs);
        let per_run: Vec<String> = runs.iter().map(|r| format!("run{}={}", r.idx, r.max)).collect();
        row.extend([na(cv(&p99).map(|x| format!("{x:.4}"))), needs_more_runs(&rs).to_string(), m.range.0.to_string(),
            m.range.1.to_string(), per_run.join(";")]);
        println!("{}", row.join(","));
    }
}

fn compare(dir: &str, a: &str, b: &str, prereg: Vec<String>) {
    let cells = load(dir);
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    struct Cmp { id: &'static str, family: &'static str, n: usize, perm: f64, hl: HlResult, wil: f64, boot: (f64, f64) }
    let mut rows = Vec::new();
    let workloads: Vec<&String> = cells.keys().filter(|(r, _)| r == a).map(|(_, w)| w).collect();
    for wl in workloads {
        let (Some(ra), Some(rb)) = (cells.get(&(a.into(), wl.clone())), cells.get(&(b.into(), wl.clone()))) else { continue };
        let ia: Vec<u32> = ra.iter().map(|r| r.idx).collect();
        let ib: Vec<u32> = rb.iter().map(|r| r.idx).collect();
        if ia != ib { eprintln!("unpaired runs for {wl}: {a} has {ia:?}, {b} has {ib:?}"); std::process::exit(1); }
        for m in ["p99", "p999", "p9999"] {
            let xa: Vec<f64> = ra.iter().filter_map(|r| r.vals.get(m).copied()).collect();
            let xb: Vec<f64> = rb.iter().filter_map(|r| r.vals.get(m).copied()).collect();
            let id = leak(format!("{wl}/{m}/{a}-vs-{b}"));
            let Some(d) = log_ratios_checked(&xa, &xb).filter(|d| d.len() == ra.len() && d.len() >= 2) else {
                eprintln!("{id}: comparison unavailable (missing or zero values)"); continue };
            rows.push(Cmp { id, family: leak(m.into()), n: d.len(), perm: paired_permutation_p(&d), hl: hl_estimate(&d),
                wil: wilcoxon_signed_rank(&d, Alternative::TwoSided), boot: paired_bootstrap_ci(&d, 0.95, 10_000, seed_of(id)) });
        }
    }
    let pre: Vec<&str> = prereg.iter().map(String::as_str).collect();
    let adj = adjust(&rows.iter().map(|r| TestInput { id: r.id, family: r.family, p: r.perm }).collect::<Vec<_>>(), &pre);
    println!("id,role,family,n_pairs,perm_p,adj_p,hl_ratio,hl_lo,hl_hi,wilcoxon_p,boot_lo,boot_hi,winner");
    for (r, x) in rows.iter().zip(&adj) {
        let (role, call) = match x.role {
            Role::Primary => ("primary", match winner(x.adjusted_p, r.hl.ci) { Winner::A => a, Winner::B => b, Winner::None => "none" }),
            Role::Exploratory => ("exploratory", "exploratory"),
        };
        println!("{},{role},{},{},{:.6},{:.6},{:.4},{},{},{:.6},{:.4},{:.4},{call}", r.id, r.family, r.n, r.perm, x.adjusted_p,
            r.hl.estimate.exp(), na(r.hl.ci.map(|c| format!("{:.4}", c.0.exp()))), na(r.hl.ci.map(|c| format!("{:.4}", c.1.exp()))),
            r.wil, r.boot.0.exp(), r.boot.1.exp());
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.as_slice() {
        [_, m, d] if m == "--pilot" => summary(Mode::Pilot, d),
        [_, m, d] if m == "--full" => summary(Mode::Full, d),
        [_, c, d, ra, rb, rest @ ..] if c == "--compare" => {
            let prereg = match rest {
                [] => vec![],
                [f, p] if f == "--prereg" => std::fs::read_to_string(p).expect("read prereg").lines()
                    .map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect(),
                _ => { eprintln!("usage: analyze --compare <dir> <A> <B> [--prereg <file>]"); std::process::exit(2) }
            };
            compare(d, ra, rb, prereg)
        }
        _ => { eprintln!("usage: analyze [--pilot|--full] <dir> | --compare <dir> <A> <B> [--prereg <file>]"); std::process::exit(2); }
    }
}
