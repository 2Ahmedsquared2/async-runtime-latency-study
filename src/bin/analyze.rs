//! Summarize one data/<host>/<pinned|unpinned>/ directory per (runtime, workload) cell.
//! Usage: analyze [--pilot|--full] <dir>   (CSV on stdout; per-cell median of run-level p99 with exact and
//! bootstrap 95% CIs, IQR, robust CV and run/sample counts; max is reported raw only, never tested)
use async_runtime_latency::analysis::{cell_summary, coefficient_of_variation, needs_more_runs, max_report, Mode, RunSummary};
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (mode, dir) = match a.as_slice() {
        [_, m, d] if m == "--pilot" => (Mode::Pilot, d),
        [_, m, d] if m == "--full" => (Mode::Full, d),
        _ => { eprintln!("usage: analyze [--pilot|--full] <dir>"); std::process::exit(2); }
    };
    let mut cells: BTreeMap<(String, String), Vec<RunSummary>> = BTreeMap::new();
    let mut paths: Vec<_> = std::fs::read_dir(dir).expect("read dir").filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_name().unwrap().to_string_lossy().contains("_run")).collect();
    paths.sort();
    for p in paths {
        let v: serde_json::Value = match serde_json::from_str(&std::fs::read_to_string(&p).unwrap()) { Ok(v) => v, Err(_) => continue };
        let f = |k: &str| v.get(k).and_then(|x| x.as_f64());
        let (Some(rt), Some(wl), Some(p99)) = (v["runtime"].as_str(), v["workload"].as_str(), f("p99")) else { continue };
        cells.entry((rt.into(), wl.into())).or_default().push(RunSummary {
            p50: f("p50").unwrap_or(0.0), p99, p999: f("p999").unwrap_or(0.0), p9999: f("p9999").unwrap_or(0.0),
            max: f("max").unwrap_or(0.0), samples: v["count"].as_u64().unwrap_or(0) });
    }
    println!("runtime,workload,n_runs,samples_min,p99_median,p99_ci_exact_lo,p99_ci_exact_hi,p99_ci_boot_lo,p99_ci_boot_hi,p99_iqr,p99_robust_cv,p99_cv,needs_more_runs,max_min,max_max");
    for ((rt, wl), runs) in &cells {
        if runs.len() != mode.runs_per_cell() { eprintln!("warning: {rt}/{wl} has {} runs, expected {}", runs.len(), mode.runs_per_cell()); }
        let p: Vec<f64> = runs.iter().map(|r| r.p99).collect();
        // Seed from the cell name so reruns of analyze give the same bootstrap CI.
        let seed = format!("{rt}/{wl}").bytes().fold(1469598103934665603u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211));
        let c = cell_summary(&p, seed);
        let samples_min = runs.iter().map(|r| r.samples).min().unwrap_or(0);
        let m = max_report(runs);
        println!("{rt},{wl},{},{samples_min},{},{},{},{},{},{},{:.4},{:.4},{},{},{}", c.n, c.median, c.ci_exact.lo, c.ci_exact.hi,
            c.ci_bootstrap.lo, c.ci_bootstrap.hi, c.iqr, c.robust_cv, coefficient_of_variation(&p), needs_more_runs(runs), m.range.0, m.range.1);
    }
}
