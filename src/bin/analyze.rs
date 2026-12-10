//! Summarize one data/<host>/<pinned|unpinned>/ directory per (runtime, workload) cell.
//! Usage: analyze [--pilot|--full] <dir> [delta]   (CSV on stdout; max is reported raw only)
//! Then an exploratory comparison table per workload and runtime pair: unpaired exact
//! Mann-Whitney on log p99 shifted by ln(1-delta), Holm over all pairs, HL ratio
//! interval at each Holm level, verdict. Default delta 0.10 (family size and delta
//! await Ahmed's pre-registration; this table is not confirmatory).
#[allow(dead_code)]
#[path = "../analysis.rs"]
mod analysis;
use analysis::{claim_eligible, evaluate_family, log_sd, needs_more_runs, max_report, Design, Mode, RunSummary};
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (mode, dir, delta) = match a.as_slice() {
        [_, m, d, rest @ ..] if (m == "--pilot" || m == "--full") && rest.len() <= 1 => {
            let delta = rest.first().map(|x| x.parse::<f64>().expect("delta")).unwrap_or(0.10);
            (if m == "--pilot" { Mode::Pilot } else { Mode::Full }, d, delta)
        }
        _ => { eprintln!("usage: analyze [--pilot|--full] <dir> [delta]"); std::process::exit(2); }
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
    println!("runtime,workload,runs,median_p99,p99_log_sd,needs_more_runs,max_min,max_max");
    for ((rt, wl), runs) in &cells {
        if runs.len() != mode.runs_per_cell() { eprintln!("warning: {rt}/{wl} has {} runs, expected {}", runs.len(), mode.runs_per_cell()); }
        let mut p: Vec<f64> = runs.iter().map(|r| r.p99).collect();
        p.sort_by(|x, y| x.partial_cmp(y).unwrap());
        let med = if p.len() % 2 == 1 { p[p.len() / 2] } else { (p[p.len() / 2 - 1] + p[p.len() / 2]) / 2.0 };
        let m = max_report(runs);
        println!("{rt},{wl},{},{med},{:.4},{},{},{}", runs.len(), log_sd(&p), needs_more_runs(runs), m.range.0, m.range.1);
    }

    println!();
    println!("workload,runtime_a,runtime_b,delta,hl_ratio,lower,upper,level,p_shifted,p_holm,verdict");
    let mut labels = Vec::new();
    let mut fam = Vec::new();
    let keys: Vec<_> = cells.keys().cloned().collect();
    for (i, (ra, wa)) in keys.iter().enumerate() {
        for (rb, wb) in &keys[i + 1..] {
            if wa != wb { continue; }
            let (ca, cb) = (&cells[&(ra.clone(), wa.clone())], &cells[&(rb.clone(), wb.clone())]);
            // Interval claims need >= 100 samples beyond p99 in every run.
            if !ca.iter().chain(cb).all(|r| claim_eligible(r.samples, 0.99)) {
                eprintln!("skip {wa} {ra} vs {rb}: fewer than 100 tail samples in a run");
                continue;
            }
            labels.push((wa.clone(), ra.clone(), rb.clone()));
            fam.push(Design::Unpaired(ca.iter().map(|r| r.p99).collect(), cb.iter().map(|r| r.p99).collect()));
        }
    }
    for ((w, ra, rb), o) in labels.iter().zip(evaluate_family(&fam, delta, 0.05)) {
        let (lo, hi) = o.interval.map(|(l, h)| (l.to_string(), h.to_string()))
            .unwrap_or(("unattainable".into(), "unattainable".into()));
        println!("{w},{ra},{rb},{delta},{:.4},{lo},{hi},{:.5},{:.6},{:.6},{:?}", o.ratio, o.level, o.p_shifted, o.p_holm, o.verdict);
    }
}
