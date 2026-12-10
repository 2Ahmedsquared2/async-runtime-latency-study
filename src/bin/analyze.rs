//! Summarize one data/<host>/<pinned|unpinned>/ directory.
//! Usage:
//!   analyze [--pilot|--full] <dir>
//!     per cell and percentile: median of run-level values with exact and bootstrap 95% CIs
//!     (NA below 6 runs), IQR, robust CV, run and sample counts; p99.9+ is NA when a run has too
//!     few samples. Max is listed raw only, per run.
//!   analyze --compare <dir> <runtimeA> <runtimeB> [--prereg <file>] [--planned <n>] [--delta <x>]
//!   With --prereg, the confirmatory table (one row per pre-registered id, with a reason
//!   column for unavailable rows) is the source of verdicts; --delta in (0, 1), default 0.10.
//!     paired tests per workload and percentile family: permutation p (main), Hodges-Lehmann
//!     ratio with exact CI, Wilcoxon and paired-bootstrap cross-checks. Pre-registered ids
//!     (`<workload>/<metric>/<X>-vs-<Y>`, any runtime pair) form the primary families; Holm runs
//!     over the whole family; unpaired comparisons are unavailable (p = 1), not fatal; a primary without exactly the planned runs 1..=n (default 10) on both
//!     sides is unavailable and counts as p = 1. Only primaries get a winner.
use async_runtime_latency::analysis::*;
use std::collections::BTreeMap;

const METRICS: [(&str, f64); 5] = [("p50", 0.5), ("p90", 0.9), ("p99", 0.99), ("p999", 0.999), ("p9999", 0.9999)];

struct Run { idx: u32, vals: BTreeMap<&'static str, f64>, max: Option<f64>, samples: u64, p99: f64 }
type Cells = BTreeMap<(String, String), Vec<Run>>;

fn load(dir: &str) -> Cells {
    let mut cells: Cells = BTreeMap::new();
    let mut paths: Vec<_> = std::fs::read_dir(dir).expect("read dir").filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_name().unwrap().to_string_lossy().contains("_run")).collect();
    paths.sort();
    for p in paths {
        let v: serde_json::Value = match serde_json::from_str(&std::fs::read_to_string(&p).unwrap()) { Ok(v) => v, Err(_) => continue };
        let (Some(rt), Some(wl), Some(p99)) = (v["runtime"].as_str(), v["workload"].as_str(), v["p99"].as_f64()) else { continue };
        let name = p.file_stem().unwrap().to_string_lossy().to_string();
        let idx: u32 = name.rsplit("_run").next().and_then(|x| x.parse().ok()).expect("run index in file name");
        let samples = v["count"].as_u64().unwrap_or(0);
        // A tail the run cannot support is missing, not a number.
        let vals = METRICS.iter().filter(|(_, q)| tail_supported(samples, *q))
            .filter_map(|(m, _)| v[*m].as_f64().map(|x| (*m, x))).collect();
        let runs = cells.entry((rt.into(), wl.into())).or_default();
        if runs.iter().any(|r| r.idx == idx) {
            eprintln!("duplicate run {rt}/{wl}/run{idx} ({})", p.display());
            std::process::exit(1);
        }
        runs.push(Run { idx, vals, max: v["max"].as_f64(), samples, p99 });
    }
    for runs in cells.values_mut() { runs.sort_by_key(|r| r.idx); }
    cells
}

fn na<T: std::fmt::Display>(o: Option<T>) -> String { o.map(|x| x.to_string()).unwrap_or_else(|| "NA".into()) }

fn seed_of(s: &str) -> u64 { s.bytes().fold(1469598103934665603u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211)) }

/// All runs' values for `m`, or None if any run lacks it.
fn column(runs: &[Run], m: &str) -> Option<Vec<f64>> {
    let xs: Vec<f64> = runs.iter().filter_map(|r| r.vals.get(m).copied()).collect();
    (xs.len() == runs.len() && !xs.is_empty()).then_some(xs)
}

fn summary(mode: Mode, dir: &str) {
    let mut h = vec!["runtime".to_string(), "workload".into(), "n_runs".into(), "samples_min".into()];
    for (m, _) in METRICS {
        for c in ["median", "ci_exact_lo", "ci_exact_hi", "ci_boot_lo", "ci_boot_hi", "iqr", "robust_cv"] { h.push(format!("{m}_{c}")); }
    }
    h.extend(["p99_cv", "needs_more_runs", "max_min", "max_max", "max_per_run"].map(String::from));
    println!("{}", h.join(","));
    for ((rt, wl), runs) in &load(dir) {
        if runs.len() != mode.runs_per_cell() { eprintln!("warning: {rt}/{wl} has {} runs, expected {}", runs.len(), mode.runs_per_cell()); }
        let mut row = vec![rt.clone(), wl.clone(), runs.len().to_string(), runs.iter().map(|r| r.samples).min().unwrap_or(0).to_string()];
        for (m, _) in METRICS {
            let Some(xs) = column(runs, m) else { row.extend(std::iter::repeat_n("NA".to_string(), 7)); continue };
            let c = cell_summary(&xs, seed_of(&format!("{rt}/{wl}/{m}")));
            row.extend([c.median.to_string(), na(c.ci_exact.map(|x| x.lo)), na(c.ci_exact.map(|x| x.hi)),
                na(c.ci_bootstrap.map(|x| x.lo)), na(c.ci_bootstrap.map(|x| x.hi)), c.iqr.to_string(),
                na(c.robust_cv.map(|x| format!("{x:.4}")))]);
        }
        let observed: Vec<RunSummary> = runs.iter().filter_map(|r| r.max.map(|m| RunSummary {
            p50: 0.0, p99: r.p99, p999: 0.0, p9999: 0.0, max: m, samples: r.samples })).collect();
        // Rerun diagnostics use the same sample-floor-gated p99 column as the medians.
        let p99 = column(runs, "p99");
        let all: Option<Vec<RunSummary>> = p99.as_ref().map(|xs| runs.iter().zip(xs).map(|(r, &x)| RunSummary {
            p50: 0.0, p99: x, p999: 0.0, p9999: 0.0, max: 0.0, samples: r.samples }).collect());
        let range = (!observed.is_empty()).then(|| max_report(&observed).range);
        let per_run: Vec<String> = runs.iter().map(|r| format!("run{}={}", r.idx, na(r.max))).collect();
        row.extend([na(p99.as_deref().and_then(cv).map(|x| format!("{x:.4}"))), na(all.as_deref().map(needs_more_runs)), na(range.map(|r| r.0)),
            na(range.map(|r| r.1)), per_run.join(";")]);
        println!("{}", row.join(","));
    }
}

struct Cmp { id: &'static str, family: &'static str, n: usize, perm: Option<f64>, hl: Option<HlResult>, wil: Option<f64>, boot: Option<(f64, f64)> }

fn test_pair(cells: &Cells, wl: &str, m: &str, a: &str, b: &str, id: &'static str, family: &'static str) -> Cmp {
    let none = Cmp { id, family, n: 0, perm: None, hl: None, wil: None, boot: None };
    let (Some(ra), Some(rb)) = (cells.get(&(a.into(), wl.into())), cells.get(&(b.into(), wl.into()))) else { return none };
    let ia: Vec<u32> = ra.iter().map(|r| r.idx).collect();
    let ib: Vec<u32> = rb.iter().map(|r| r.idx).collect();
    if ia != ib { eprintln!("{id}: unavailable, unpaired runs for {wl}: {a} has {ia:?}, {b} has {ib:?}"); return none; }
    let (Some(xa), Some(xb)) = (column(ra, m), column(rb, m)) else { eprintln!("{id}: unavailable (missing or unsupported tail)"); return none };
    let Some(d) = log_ratios_checked(&xa, &xb).filter(|d| d.len() >= 2) else { eprintln!("{id}: unavailable (zero values)"); return none };
    Cmp { id, family, n: d.len(), perm: Some(paired_permutation_p(&d)), hl: Some(hl_estimate(&d)),
        wil: Some(wilcoxon_signed_rank(&d, Alternative::TwoSided)),
        boot: (d.len() >= MIN_N_FOR_CI).then(|| paired_bootstrap_ci(&d, 0.95, 10_000, seed_of(id))) }
}

fn compare(dir: &str, a: &str, b: &str, prereg: Vec<String>, planned: u32, delta: f64) {
    let cells = load(dir);
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let wa: Vec<&String> = cells.keys().filter(|(r, _)| r == a).map(|(_, w)| w).collect();
    let wb: Vec<&String> = cells.keys().filter(|(r, _)| r == b).map(|(_, w)| w).collect();
    for (w, have, miss) in wa.iter().filter(|w| !wb.contains(w)).map(|w| (w, a, b)).chain(wb.iter().filter(|w| !wa.contains(w)).map(|w| (w, b, a))) {
        eprintln!("warning: {w} has {have} runs but no counterpart for {miss}");
    }
    let mut rows: Vec<Cmp> = Vec::new();
    // Primary family: every pre-registered id, whichever runtime pair it names.
    for id in &prereg {
        let parts: Vec<&str> = id.split('/').collect();
        let [wl, m, pair] = parts[..] else { eprintln!("bad prereg id {id}"); std::process::exit(2) };
        let Some((x, y)) = pair.split_once("-vs-") else { eprintln!("bad prereg id {id}"); std::process::exit(2) };
        let want: Vec<u32> = (1..=planned).collect();
        let complete = [x, y].iter().all(|r| cells.get(&(r.to_string(), wl.to_string()))
            .is_some_and(|runs| runs.iter().map(|r| r.idx).collect::<Vec<_>>() == want));
        if !complete {
            eprintln!("{id}: incomplete, needs runs 1..={planned} on both sides");
            rows.push(Cmp { id: leak(id.clone()), family: leak(m.into()), n: 0, perm: None, hl: None, wil: None, boot: None });
            continue;
        }
        rows.push(test_pair(&cells, wl, m, x, y, leak(id.clone()), leak(m.into())));
    }
    for wl in wa.iter().filter(|w| wb.contains(w)) {
        for m in ["p99", "p999", "p9999"] {
            let id = format!("{wl}/{m}/{a}-vs-{b}");
            if prereg.contains(&id) { continue; }
            rows.push(test_pair(&cells, wl, m, a, b, leak(id), leak(m.into())));
        }
    }
    let pre: Vec<&str> = prereg.iter().map(String::as_str).collect();
    // An unavailable primary still counts in its family, at p = 1.
    let adj = adjust(&rows.iter().map(|r| TestInput { id: r.id, family: r.family, p: r.perm.unwrap_or(1.0) }).collect::<Vec<_>>(), &pre);
    println!("id,role,family,n_pairs,perm_p,adj_p,hl_ratio,hl_lo,hl_hi,wilcoxon_p,boot_lo,boot_hi,winner");
    for (r, x) in rows.iter().zip(&adj) {
        let (x_rt, y_rt) = r.id.rsplit('/').next().unwrap().split_once("-vs-").unwrap();
        let ci = r.hl.and_then(|h| h.ci);
        let (role, call) = match x.role {
            Role::Primary if r.perm.is_some() => ("primary", match winner(x.adjusted_p, ci) { Winner::A => x_rt, Winner::B => y_rt, Winner::None => "none" }),
            Role::Primary => ("primary", "none"),
            Role::Exploratory => ("exploratory", "exploratory"),
        };
        let f4 = |v: Option<f64>| na(v.map(|v| format!("{v:.4}")));
        let f6 = |v: Option<f64>| na(v.map(|v| format!("{v:.6}")));
        println!("{},{role},{},{},{},{:.6},{},{},{},{},{},{},{call}", r.id, r.family, r.n, f6(r.perm), x.adjusted_p,
            f4(r.hl.map(|h| h.estimate.exp())), f4(ci.map(|c| c.0.exp())), f4(ci.map(|c| c.1.exp())), f6(r.wil),
            f4(r.boot.map(|c| c.0.exp())), f4(r.boot.map(|c| c.1.exp())));
    }
    confirm(&cells, &prereg, planned, delta);
}

/// Confirmatory table (Math fixes): margin-shifted one-sided test (paired Wilcoxon,
/// or exact Mann-Whitney when runs are unpaired), Holm over the pre-registered family,
/// exact Walsh / HL intervals at each Holm level, three-way verdict. Incomplete or
/// missing primaries stay in the family as inconclusive.
fn confirm(cells: &Cells, prereg: &[String], planned: u32, delta: f64) {
    if prereg.is_empty() { return; }
    let mut designs = Vec::new();
    let mut slots = Vec::new();
    let mut reasons = Vec::new();
    for id in prereg {
        let parts: Vec<&str> = id.split('/').collect();
        let (wl, m, (x, y)) = (parts[0], parts[1], parts[2].split_once("-vs-").unwrap());
        let get = |r: &str| cells.get(&(r.to_string(), wl.to_string()));
        let d: Result<Design, &str> = match (get(x), get(y)) {
            (Some(ra), Some(rb)) if ra.len() as u32 == planned && rb.len() as u32 == planned => {
                match (column(ra, m), column(rb, m)) {
                    (Some(xa), Some(xb)) if xa.iter().chain(&xb).all(|v| *v > 0.0) => {
                        let paired = ra.iter().map(|r| r.idx).eq(rb.iter().map(|r| r.idx));
                        Ok(if paired { Design::Paired(xa, xb) } else { Design::Unpaired(xa, xb) })
                    }
                    (Some(_), Some(_)) => Err("zero values"),
                    _ => Err("missing or unsupported tail"),
                }
            }
            _ => Err("missing runs"),
        };
        reasons.push(d.as_ref().err().copied().unwrap_or(""));
        let d = d.ok();
        slots.push(d.as_ref().map(|_| designs.len()));
        // An unavailable primary keeps its family slot: a null design with p = 1.
        designs.push(d.unwrap_or_else(|| Design::Paired(vec![1.0; 2], vec![1.0; 2])));
    }
    let out = evaluate_family(&designs, delta, ALPHA);
    println!();
    println!("confirmatory,design,delta,p_shifted,p_holm,level,ratio,lo,hi,verdict,reason");
    for (((id, slot), (o, d)), why) in prereg.iter().zip(&slots).zip(out.iter().zip(&designs)).zip(&reasons) {
        let kind = if slot.is_none() { "unavailable" } else if matches!(d, Design::Paired(..)) { "paired" } else { "unpaired" };
        let (lo, hi) = o.interval.map_or(("unattainable".into(), "unattainable".into()), |(l, h)| (format!("{l:.4}"), format!("{h:.4}")));
        let v = if slot.is_none() { Verdict::Inconclusive } else { o.verdict };
        println!("confirm:{id},{kind},{delta},{:.6},{:.6},{:.6},{:.4},{lo},{hi},{v:?},{why}", o.p_shifted, o.p_holm, o.level, o.ratio);
    }
}

const USAGE: &str = "usage: analyze [--pilot|--full] <dir> | --compare <dir> <A> <B> [--prereg <file>] [--planned <n>] [--delta <x>]";

fn fail(msg: &str) -> ! { eprintln!("{msg}"); std::process::exit(2) }

/// A prereg id is `<workload>/<metric>/<X>-vs-<Y>` with every part non-empty.
fn valid_prereg_id(id: &str) -> bool {
    let p: Vec<&str> = id.split('/').collect();
    p.len() == 3 && p.iter().all(|x| !x.is_empty())
        && p[2].split_once("-vs-").is_some_and(|(x, y)| !x.is_empty() && !y.is_empty())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.as_slice() {
        [_, m, d] if m == "--pilot" => summary(Mode::Pilot, d),
        [_, m, d] if m == "--full" => summary(Mode::Full, d),
        [_, c, d, ra, rb, rest @ ..] if c == "--compare" => {
            let (mut prereg, mut planned, mut delta) = (vec![], FULL_RUNS_PER_CELL as u32, 0.10);
            let mut it = rest.iter();
            while let Some(f) = it.next() {
                match (f.as_str(), it.next()) {
                    ("--prereg", Some(p)) => prereg = std::fs::read_to_string(p).unwrap_or_else(|e| fail(&format!("read prereg {p}: {e}"))).lines()
                        .map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect(),
                    ("--planned", Some(n)) => planned = n.parse().ok().filter(|&n| n > 0)
                        .unwrap_or_else(|| fail(&format!("--planned must be a positive integer, got {n:?}"))),
                    ("--delta", Some(x)) => delta = x.parse::<f64>().ok().filter(|d| d.is_finite() && *d > 0.0 && *d < 1.0)
                        .unwrap_or_else(|| fail(&format!("--delta must be a fraction in (0, 1), got {x:?}"))),
                    _ => fail(USAGE),
                }
            }
            if let Some(bad) = prereg.iter().find(|id| !valid_prereg_id(id)) {
                fail(&format!("malformed prereg id {bad:?}: expected <workload>/<metric>/<X>-vs-<Y>"));
            }
            compare(d, ra, rb, prereg, planned, delta)
        }
        _ => fail(USAGE),
    }
}
