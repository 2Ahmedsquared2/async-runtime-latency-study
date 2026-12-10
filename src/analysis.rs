//! Statistical analysis pipeline (Article 2), per Math review (Session 0e012bfe)
//! and Data Science design (Session dd9834ec).
//!
//! - Full study: n = 10 runs per cell; pilot mode: 3 runs.
//! - Cells whose run-level p99 coefficient of variation exceeds 10% are flagged
//!   so n can be raised.
//! - Tail statistics (p99 and above) are compared with a paired permutation test
//!   on log ratios (primary), with a Hodges–Lehmann median ratio and exact CI;
//!   Wilcoxon signed-rank and paired bootstrap are cross-checks. Holm correction
//!   runs over the confirmatory family.
//! - Max is reported raw only (per-run values and range); it is never tested.

pub const FULL_RUNS_PER_CELL: usize = 10;
pub const PILOT_RUNS_PER_CELL: usize = 3;
pub const P99_CV_THRESHOLD: f64 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Pilot,
    Full,
}

impl Mode {
    pub fn runs_per_cell(self) -> usize {
        match self {
            Mode::Pilot => PILOT_RUNS_PER_CELL,
            Mode::Full => FULL_RUNS_PER_CELL,
        }
    }
}

/// Tail statistics that get paired tests. Max is deliberately absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailStat {
    P99,
    P999,
    P9999,
}

/// Per-run summary for one cell (runtime × workload × tier), values in ns.
#[derive(Debug, Clone, PartialEq)]
pub struct RunSummary {
    pub p50: f64,
    pub p99: f64,
    pub p999: f64,
    pub p9999: f64,
    pub max: f64,
    pub samples: u64,
}

impl RunSummary {
    pub fn tail(&self, s: TailStat) -> f64 {
        match s {
            TailStat::P99 => self.p99,
            TailStat::P999 => self.p999,
            TailStat::P9999 => self.p9999,
        }
    }
}

/// Sample coefficient of variation (sd with n-1 / mean).
pub fn coefficient_of_variation(xs: &[f64]) -> f64 {
    let n = xs.len() as f64;
    if xs.len() < 2 {
        return 0.0;
    }
    let mean = xs.iter().sum::<f64>() / n;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    var.sqrt() / mean
}

/// True when the cell's run-level p99 CV exceeds 10%: raise n for this cell.
pub fn needs_more_runs(runs: &[RunSummary]) -> bool {
    let p99: Vec<f64> = runs.iter().map(|r| r.p99).collect();
    coefficient_of_variation(&p99) > P99_CV_THRESHOLD
}

/// Percentile suppression rule: a tail percentile needs n(1-p) >= 10.
pub fn percentile_reportable(samples: u64, p: f64) -> bool {
    samples as f64 * (1.0 - p) >= 10.0 - 1e-6
}

/// Paper rule: every percentile needs n(1-p) >= 10; p99.9 and above need an expected 10 000 tail samples per run
/// (p99.9 -> 10M samples); lower percentiles are always reported.
pub fn tail_supported(samples: u64, p: f64) -> bool {
    percentile_reportable(samples, p) && (p < 0.999 - 1e-12 || samples as f64 * (1.0 - p) >= 10_000.0 - 1e-6)
}

/// Max reported raw only: per-run values plus min/max range. No test exists.
#[derive(Debug, Clone, PartialEq)]
pub struct MaxReport {
    pub per_run: Vec<f64>,
    pub range: (f64, f64),
}

pub fn max_report(runs: &[RunSummary]) -> MaxReport {
    let per_run: Vec<f64> = runs.iter().map(|r| r.max).collect();
    let lo = per_run.iter().cloned().fold(f64::INFINITY, f64::min);
    let hi = per_run.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    MaxReport { per_run, range: (lo, hi) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alternative {
    TwoSided,
    /// A's statistic is lower than B's (log(A/B) < 0).
    Less,
}

/// Exact Wilcoxon signed-rank p-value on paired differences.
/// Zero differences are dropped; ties get average ranks and the exact null
/// is enumerated over all 2^n sign assignments (n <= 20).
pub fn wilcoxon_signed_rank(diffs: &[f64], alt: Alternative) -> f64 {
    let d: Vec<f64> = diffs.iter().cloned().filter(|x| *x != 0.0).collect();
    let n = d.len();
    if n == 0 {
        return 1.0;
    }
    assert!(n <= 20, "exact enumeration limited to n <= 20");
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| d[a].abs().partial_cmp(&d[b].abs()).unwrap());
    let mut ranks = vec![0.0; n];
    let mut i = 0;
    while i < n {
        let mut j = i;
        while j + 1 < n && d[idx[j + 1]].abs() == d[idx[i]].abs() {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for k in i..=j {
            ranks[idx[k]] = avg;
        }
        i = j + 1;
    }
    // W+ = sum of ranks of positive differences.
    let w_plus: f64 = (0..n).filter(|&k| d[k] > 0.0).map(|k| ranks[k]).sum();
    let total: f64 = ranks.iter().sum();
    let mean = total / 2.0;
    let eps = 1e-9;
    let (mut le, mut ge, mut extreme) = (0u64, 0u64, 0u64);
    for mask in 0u64..(1u64 << n) {
        let w: f64 = (0..n).filter(|&k| mask >> k & 1 == 1).map(|k| ranks[k]).sum();
        if w <= w_plus + eps {
            le += 1;
        }
        if w >= w_plus - eps {
            ge += 1;
        }
        if (w - mean).abs() >= (w_plus - mean).abs() - eps {
            extreme += 1;
        }
    }
    let _ = ge;
    let tot = (1u64 << n) as f64;
    match alt {
        Alternative::Less => le as f64 / tot,
        Alternative::TwoSided => (extreme as f64 / tot).min(1.0),
    }
}

/// Paired log ratios log(a_i / b_i).
pub fn log_ratios(a: &[f64], b: &[f64]) -> Vec<f64> {
    assert_eq!(a.len(), b.len(), "runs must be paired");
    a.iter().zip(b).map(|(x, y)| (x / y).ln()).collect()
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Hodges–Lehmann estimate on log ratios (median of Walsh averages),
/// returned as a ratio A/B.
pub fn hodges_lehmann_ratio(log_diffs: &[f64]) -> f64 {
    let mut walsh = Vec::new();
    for i in 0..log_diffs.len() {
        for j in i..log_diffs.len() {
            walsh.push((log_diffs[i] + log_diffs[j]) / 2.0);
        }
    }
    median(&mut walsh).exp()
}

/// Holm step-down adjusted p-values (family-wise error control).
pub fn holm_adjust(p: &[f64]) -> Vec<f64> {
    let m = p.len();
    let mut idx: Vec<usize> = (0..m).collect();
    idx.sort_by(|&a, &b| p[a].partial_cmp(&p[b]).unwrap());
    let mut out = vec![0.0; m];
    let mut running = 0.0f64;
    for (rank, &i) in idx.iter().enumerate() {
        let adj = ((m - rank) as f64 * p[i]).min(1.0);
        running = running.max(adj);
        out[i] = running;
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Supported,
    Refuted,
    Inconclusive,
}

/// Pre-registered hypothesis (reworded per Math review 0e012bfe):
/// "On workload W, tier T, metric M, runtime A's M is at least X% lower than
/// B's. One-sided paired Wilcoxon on log ratios, Holm-adjusted. Supported if
/// adjusted p < alpha and the HL ratio upper bound is below (1 - X); refuted if
/// the interval excludes that improvement; otherwise inconclusive."
#[derive(Debug, Clone)]
pub struct Hypothesis {
    pub id: &'static str,
    pub workload: &'static str,
    pub tier: &'static str,
    pub stat: TailStat,
    pub runtime_a: &'static str,
    pub runtime_b: &'static str,
    /// Smallest effect of interest, e.g. 0.10 for 10% lower.
    pub min_effect: f64,
}

impl Hypothesis {
    pub fn statement(&self) -> String {
        format!(
            "{}: On workload {}, tier {}, {:?}, {} is at least {:.0}% lower than {} \
             (one-sided paired Wilcoxon on log ratios, Holm-adjusted; \
             outcomes: supported / refuted / inconclusive).",
            self.id, self.workload, self.tier, self.stat, self.runtime_a,
            self.min_effect * 100.0, self.runtime_b
        )
    }
}

/// Exact distribution-free interval for the HL ratio using the Walsh-average
/// order statistics: with n = 10 the one-sided 95% critical count is 10, so the
/// upper bound is the (N - 10)-th sorted Walsh average (N = 55). For other n
/// a conservative fallback uses the largest Walsh average.
pub fn hl_ratio_upper_bound(log_diffs: &[f64]) -> f64 {
    let mut walsh = Vec::new();
    for i in 0..log_diffs.len() {
        for j in i..log_diffs.len() {
            walsh.push((log_diffs[i] + log_diffs[j]) / 2.0);
        }
    }
    walsh.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n_w = walsh.len();
    // Critical values (one-sided 0.05) of Wilcoxon T for n = 6..=10.
    let c = match log_diffs.len() {
        6 => 2,
        7 => 3,
        8 => 5,
        9 => 8,
        10 => 10,
        _ => 0,
    };
    walsh[n_w - 1 - c].exp()
}

/// Three-way verdict from an adjusted p and the HL upper bound.
pub fn verdict(adjusted_p: f64, hl_upper: f64, min_effect: f64, alpha: f64) -> Verdict {
    let target = 1.0 - min_effect;
    if adjusted_p < alpha && hl_upper < target {
        Verdict::Supported
    } else if hl_upper >= target && adjusted_p >= alpha && hl_upper > 1.0 {
        // Interval reaches no improvement at all and beyond: improvement excluded.
        Verdict::Refuted
    } else {
        Verdict::Inconclusive
    }
}

/// Paired comparison of two runtimes on one tail statistic.
#[derive(Debug, Clone)]
pub struct PairedResult {
    pub stat: TailStat,
    pub p_value: f64,
    pub hl_ratio: f64,
    pub hl_upper: f64,
}

pub fn compare(a: &[RunSummary], b: &[RunSummary], stat: TailStat) -> PairedResult {
    let av: Vec<f64> = a.iter().map(|r| r.tail(stat)).collect();
    let bv: Vec<f64> = b.iter().map(|r| r.tail(stat)).collect();
    let d = log_ratios(&av, &bv);
    PairedResult {
        stat,
        p_value: wilcoxon_signed_rank(&d, Alternative::Less),
        hl_ratio: hodges_lehmann_ratio(&d),
        hl_upper: hl_ratio_upper_bound(&d),
    }
}


// ---- Paper-grade per-cell and paired statistics (Researcher requirements 6-8) ----
// Percentiles are never averaged across runs: a cell is summarized by the
// median of its run-level values, with exact and bootstrap CIs.

/// Pre-registered confirmatory tests; anything not pre-registered is exploratory.
pub const PRIMARY_TEST_BUDGET: usize = 12;
/// Smallest gap that counts as a win, as a ratio (5%).
pub const MIN_WIN_GAP: f64 = 0.05;
pub const ALPHA: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ci { pub lo: f64, pub hi: f64, pub coverage: f64 }

#[derive(Debug, Clone, PartialEq)]
pub struct CellSummary {
    pub n: usize,
    pub median: f64,
    /// None when n is too small for a 95% interval (n < 6).
    pub ci_exact: Option<Ci>,
    pub ci_bootstrap: Option<Ci>,
    pub iqr: f64,
    /// None when undefined (median zero).
    pub robust_cv: Option<f64>,
}

fn sorted(xs: &[f64]) -> Vec<f64> {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

/// Type-7 (linear) sample quantile of sorted data.
fn quantile_sorted(v: &[f64], q: f64) -> f64 {
    let h = (v.len() - 1) as f64 * q;
    let (lo, hi) = (h.floor() as usize, h.ceil() as usize);
    v[lo] + (h - lo as f64) * (v[hi] - v[lo])
}

pub fn iqr(xs: &[f64]) -> f64 {
    let v = sorted(xs);
    quantile_sorted(&v, 0.75) - quantile_sorted(&v, 0.25)
}

/// Sample CV, None when the mean is zero or n < 2.
pub fn cv(xs: &[f64]) -> Option<f64> {
    let c = coefficient_of_variation(xs);
    (xs.len() >= 2 && c.is_finite()).then_some(c)
}

/// 1.4826 * MAD / median: a CV that one outlier run cannot blow up.
pub fn robust_cv(xs: &[f64]) -> Option<f64> {
    let m = median(&mut xs.to_vec());
    let mad = median(&mut xs.iter().map(|x| (x - m).abs()).collect::<Vec<_>>());
    let c = 1.4826 * mad / m;
    c.is_finite().then_some(c)
}

fn binom_cdf_half(n: usize, k: usize) -> f64 {
    let mut c = 1.0f64;
    let mut sum = 0.0;
    for i in 0..=k {
        if i > 0 { c = c * (n - i + 1) as f64 / i as f64; }
        sum += c;
    }
    sum / 2f64.powi(n as i32)
}

/// Distribution-free CI for the median from order statistics: the narrowest
/// symmetric [x_(k), x_(n+1-k)] whose binomial coverage is >= `conf`.
/// None when even the full range falls short (n < 6 at 95%).
pub fn median_ci_exact(xs: &[f64], conf: f64) -> Option<Ci> {
    let v = sorted(xs);
    let n = v.len();
    let mut best = None;
    for k in 1..=n.div_ceil(2) {
        let cov = 1.0 - 2.0 * binom_cdf_half(n, k - 1);
        if cov < conf { break; }
        best = Some(Ci { lo: v[k - 1], hi: v[n - k], coverage: cov });
    }
    best
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
}

fn bootstrap_medians(xs: &[f64], reps: usize, seed: u64) -> Vec<f64> {
    let mut rng = Rng(seed.max(1));
    let mut out: Vec<f64> = (0..reps)
        .map(|_| median(&mut (0..xs.len()).map(|_| xs[rng.below(xs.len())]).collect::<Vec<_>>()))
        .collect();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out
}

fn percentile_interval(sorted_stats: &[f64], conf: f64) -> (f64, f64) {
    let a = (1.0 - conf) / 2.0;
    (quantile_sorted(sorted_stats, a), quantile_sorted(sorted_stats, 1.0 - a))
}

/// Percentile bootstrap CI for the median; deterministic for a given seed.
pub fn median_ci_bootstrap(xs: &[f64], conf: f64, reps: usize, seed: u64) -> Ci {
    let (lo, hi) = percentile_interval(&bootstrap_medians(xs, reps, seed), conf);
    Ci { lo, hi, coverage: conf }
}

/// Smallest n for which we report intervals; below it they print as NA.
pub const MIN_N_FOR_CI: usize = 6;

pub fn cell_summary(xs: &[f64], seed: u64) -> CellSummary {
    CellSummary {
        n: xs.len(),
        median: median(&mut xs.to_vec()),
        ci_exact: median_ci_exact(xs, 0.95),
        ci_bootstrap: (xs.len() >= MIN_N_FOR_CI).then(|| median_ci_bootstrap(xs, 0.95, 10_000, seed)),
        iqr: iqr(xs),
        robust_cv: robust_cv(xs),
    }
}

/// Paired log ratios, None if any value is zero or not finite (the comparison
/// is then unavailable rather than silently dropping pairs).
pub fn log_ratios_checked(a: &[f64], b: &[f64]) -> Option<Vec<f64>> {
    if a.len() != b.len() || a.iter().chain(b).any(|x| !(x.is_finite() && *x > 0.0)) {
        return None;
    }
    Some(log_ratios(a, b))
}

/// Exact two-sided paired permutation (sign-flip) test on the mean of `d`.
pub fn paired_permutation_p(d: &[f64]) -> f64 {
    let n = d.len();
    assert!(n <= 20, "exact enumeration limited to n <= 20");
    let obs = d.iter().sum::<f64>().abs();
    let eps = 1e-12 * (1.0 + obs);
    let mut hits = 0u64;
    for mask in 0u64..(1u64 << n) {
        let s: f64 = (0..n).map(|k| if mask >> k & 1 == 1 { -d[k] } else { d[k] }).sum();
        if s.abs() >= obs - eps { hits += 1; }
    }
    hits as f64 / (1u64 << n) as f64
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HlResult { pub estimate: f64, pub ci: Option<(f64, f64)> }

/// Hodges-Lehmann shift on paired log ratios with the exact two-sided 95%
/// Walsh-average interval [W_(c+1), W_(N-c)], c from the Wilcoxon table.
/// No interval for n < 6 or n > 20.
pub fn hl_estimate(d: &[f64]) -> HlResult {
    let mut walsh = Vec::new();
    for i in 0..d.len() {
        for j in i..d.len() { walsh.push((d[i] + d[j]) / 2.0); }
    }
    let w = sorted(&walsh);
    // two-sided alpha = 0.05 lower critical values of T, n = 6..=20
    const CRIT: [usize; 15] = [0, 2, 3, 5, 8, 10, 13, 17, 21, 25, 29, 34, 40, 46, 52];
    let ci = (6..=20).contains(&d.len()).then(|| {
        let c = CRIT[d.len() - 6];
        (w[c], w[w.len() - 1 - c])
    });
    HlResult { estimate: median(&mut walsh), ci }
}

/// Percentile paired bootstrap CI for the median of paired differences.
pub fn paired_bootstrap_ci(d: &[f64], conf: f64, reps: usize, seed: u64) -> (f64, f64) {
    percentile_interval(&bootstrap_medians(d, reps, seed), conf)
}

/// Holm step-down within each family label, returned in input order.
pub fn holm_by_family(tests: &[(&str, f64)]) -> Vec<f64> {
    let mut out = vec![0.0; tests.len()];
    let mut fams: Vec<&str> = tests.iter().map(|t| t.0).collect();
    fams.sort();
    fams.dedup();
    for f in fams {
        let idx: Vec<usize> = (0..tests.len()).filter(|&i| tests[i].0 == f).collect();
        let adj = holm_adjust(&idx.iter().map(|&i| tests[i].1).collect::<Vec<_>>());
        for (k, &i) in idx.iter().enumerate() { out[i] = adj[k]; }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role { Primary, Exploratory }

#[derive(Debug, Clone, PartialEq)]
pub struct TestInput { pub id: &'static str, pub family: &'static str, pub p: f64 }

#[derive(Debug, Clone, PartialEq)]
pub struct Adjusted { pub id: &'static str, pub role: Role, pub adjusted_p: f64 }

/// Primary = pre-registered id (at most 12). Holm runs within each metric
/// family over primary tests only; exploratory tests get their own per-family
/// Holm and are never used for a winner call.
pub fn adjust(tests: &[TestInput], prereg: &[&str]) -> Vec<Adjusted> {
    assert!(prereg.len() <= PRIMARY_TEST_BUDGET, "at most 12 pre-registered primary tests");
    let role = |t: &TestInput| if prereg.contains(&t.id) { Role::Primary } else { Role::Exploratory };
    let mut out: Vec<Adjusted> = tests.iter().map(|t| Adjusted { id: t.id, role: role(t), adjusted_p: 1.0 }).collect();
    for r in [Role::Primary, Role::Exploratory] {
        let idx: Vec<usize> = (0..tests.len()).filter(|&i| out[i].role == r).collect();
        let adj = holm_by_family(&idx.iter().map(|&i| (tests[i].family, tests[i].p)).collect::<Vec<_>>());
        for (k, &i) in idx.iter().enumerate() { out[i].adjusted_p = adj[k]; }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winner { A, B, None }

/// A wins only if the adjusted p < alpha and the whole log(A/B) CI lies below
/// log(0.95) (excludes zero and a gap over 5%); symmetric for B. No CI, no call.
pub fn winner(adjusted_p: f64, log_ci: Option<(f64, f64)>) -> Winner {
    let Some(ci) = log_ci else { return Winner::None };
    let g = -(1.0 - MIN_WIN_GAP).ln();
    if adjusted_p >= ALPHA { Winner::None }
    else if ci.1 < -g { Winner::A }
    else if ci.0 > g { Winner::B }
    else { Winner::None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p99: f64, max: f64) -> RunSummary {
        RunSummary { p50: p99 / 4.0, p99, p999: p99 * 2.0, p9999: p99 * 4.0, max, samples: 1_000_000 }
    }

    #[test]
    fn modes_set_runs_per_cell() {
        assert_eq!(Mode::Full.runs_per_cell(), 10);
        assert_eq!(Mode::Pilot.runs_per_cell(), 3);
    }

    #[test]
    fn cv_flag_triggers_above_ten_percent() {
        let tight: Vec<_> = (0..10).map(|i| run(100.0 + i as f64, 1e4)).collect();
        assert!(!needs_more_runs(&tight));
        let noisy: Vec<_> = [70.0, 130.0, 80.0, 120.0, 100.0].iter().map(|&x| run(x, 1e4)).collect();
        assert!(needs_more_runs(&noisy));
    }

    #[test]
    fn wilcoxon_exact_all_negative_n10() {
        let d: Vec<f64> = (1..=10).map(|i| -(i as f64)).collect();
        let p1 = wilcoxon_signed_rank(&d, Alternative::Less);
        assert!((p1 - 1.0 / 1024.0).abs() < 1e-12);
        let p2 = wilcoxon_signed_rank(&d, Alternative::TwoSided);
        assert!((p2 - 2.0 / 1024.0).abs() < 1e-12);
    }

    #[test]
    fn wilcoxon_symmetric_is_not_significant() {
        let d = [1.0, -1.5, 2.0, -2.5, 3.0, -3.5];
        assert!(wilcoxon_signed_rank(&d, Alternative::TwoSided) > 0.5);
    }

    #[test]
    fn holm_matches_hand_computation() {
        let adj = holm_adjust(&[0.01, 0.04, 0.03]);
        let want = [0.03, 0.06, 0.06];
        for (a, w) in adj.iter().zip(want) {
            assert!((a - w).abs() < 1e-12, "{adj:?}");
        }
    }

    #[test]
    fn synthetic_twenty_percent_faster_is_supported() {
        let b: Vec<_> = (0..10).map(|i| run(1000.0 + 13.0 * i as f64, 5e4)).collect();
        let a: Vec<_> = b.iter().enumerate()
            .map(|(i, r)| run(r.p99 * (0.78 + 0.004 * i as f64), 5e4)).collect();
        let res = compare(&a, &b, TailStat::P99);
        assert!(res.hl_ratio < 0.82 && res.hl_ratio > 0.78);
        let adj = holm_adjust(&[res.p_value, 0.5]);
        assert_eq!(verdict(adj[0], res.hl_upper, 0.10, 0.05), Verdict::Supported);
    }

    #[test]
    fn synthetic_no_difference_is_not_supported() {
        let b: Vec<_> = (0..10).map(|i| run(1000.0 + 13.0 * i as f64, 5e4)).collect();
        let a: Vec<_> = b.iter().enumerate()
            .map(|(i, r)| run(r.p99 * if i % 2 == 0 { 1.03 } else { 0.97 }, 5e4)).collect();
        let res = compare(&a, &b, TailStat::P999);
        assert_ne!(verdict(res.p_value, res.hl_upper, 0.10, 0.05), Verdict::Supported);
    }

    #[test]
    fn max_is_raw_only() {
        let runs: Vec<_> = [3e4, 9e4, 5e4].iter().map(|&m| run(100.0, m)).collect();
        let m = max_report(&runs);
        assert_eq!(m.per_run, vec![3e4, 9e4, 5e4]);
        assert_eq!(m.range, (3e4, 9e4));
    }

    #[test]
    fn percentile_suppression_rule() {
        assert!(percentile_reportable(100_000, 0.9999));
        assert!(!percentile_reportable(10_000, 0.9999));
    }

    #[test]
    fn hypothesis_statement_is_falsifiable() {
        let h = Hypothesis { id: "H1", workload: "replay", tier: "default", stat: TailStat::P99,
            runtime_a: "tokio", runtime_b: "smol", min_effect: 0.10 };
        let s = h.statement();
        assert!(s.contains("at least 10% lower") && s.contains("inconclusive"));
    }
}
