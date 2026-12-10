//! Summarize one data/<host>/<pinned|unpinned>/ directory per (runtime, workload) cell.
//! Usage: analyze [--pilot|--full] <dir>   (CSV on stdout; max is reported raw only)
#[allow(dead_code)]
#[path = "../analysis.rs"]
mod analysis;
use analysis::{coefficient_of_variation, needs_more_runs, max_report, Mode, RunSummary};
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
    println!("runtime,workload,runs,median_p99,p99_cv,needs_more_runs,max_min,max_max");
    for ((rt, wl), runs) in &cells {
        if runs.len() != mode.runs_per_cell() { eprintln!("warning: {rt}/{wl} has {} runs, expected {}", runs.len(), mode.runs_per_cell()); }
        let mut p: Vec<f64> = runs.iter().map(|r| r.p99).collect();
        p.sort_by(|x, y| x.partial_cmp(y).unwrap());
        let med = if p.len() % 2 == 1 { p[p.len() / 2] } else { (p[p.len() / 2 - 1] + p[p.len() / 2]) / 2.0 };
        let m = max_report(runs);
        println!("{rt},{wl},{},{med},{:.4},{},{},{}", runs.len(), coefficient_of_variation(&p), needs_more_runs(runs), m.range.0, m.range.1);
    }
}
