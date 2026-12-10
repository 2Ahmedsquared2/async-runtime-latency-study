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
//! - Cells whose run-level sd of log p99 exceeds 0.10 are flagged so n can be raised.
//! - Per Math sign-off (Session 2949bf7b): logs are shifted by ln(1-X) and tested
//!   one-sided (paired Wilcoxon for randomised complete blocks, unpaired exact
//!   Mann-Whitney otherwise), Holm-adjusted, with HL intervals at the matching
//!   Holm level; interval claims need >= 100 tail samples per run.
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

/// Sample sd (n-1) of ln(x): the spread measure reported per cell (Math 2949bf7b).
pub fn log_sd(xs: &[f64]) -> f64 {
    if xs.len() < 2 {
        return 0.0;
    }
    let l: Vec<f64> = xs.iter().map(|x| x.ln()).collect();
    let n = l.len() as f64;
    let mean = l.iter().sum::<f64>() / n;
    (l.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
}

/// True when the cell's sd of log p99 exceeds 0.10: raise n for this cell.
pub fn needs_more_runs(runs: &[RunSummary]) -> bool {
    let p99: Vec<f64> = runs.iter().map(|r| r.p99).collect();
    log_sd(&p99) > P99_CV_THRESHOLD
}

/// Interval-based claims need at least 100 samples beyond the percentile.
pub fn claim_eligible(samples: u64, p: f64) -> bool {
    samples as f64 * (1.0 - p) >= 100.0 - 1e-6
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
/// the lower bound is above (1 - X); otherwise inconclusive."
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

/// Exact null distribution of the Wilcoxon signed-rank W+ with untied ranks
/// 1..=n: counts[w] = number of sign assignments giving W+ = w (sum = 2^n).
fn signed_rank_null(n: usize) -> Vec<u64> {
    let max = n * (n + 1) / 2;
    let mut c = vec![0u64; max + 1];
    c[0] = 1;
    for r in 1..=n {
        for w in (r..=max).rev() {
            c[w] += c[w - r];
        }
    }
    c
}

/// Largest c with P(W+ <= c) <= alpha under the exact null, computed at run
/// time. `None` when even c = 0 exceeds alpha (n < 5 at alpha = 0.05):
/// the interval is unattainable.
pub fn walsh_critical(n: usize, alpha: f64) -> Option<usize> {
    let c = signed_rank_null(n);
    let tot = (1u64 << n) as f64;
    let mut cum = 0u64;
    let mut best = None;
    for (w, &k) in c.iter().enumerate() {
        cum += k;
        if cum as f64 / tot <= alpha + 1e-12 {
            best = Some(w);
        } else {
            break;
        }
    }
    best
}

/// One-sided-level (alpha each side) exact interval for the paired HL ratio
/// from Walsh-average order statistics. `None` = unattainable at this n.
pub fn hl_ratio_interval(log_diffs: &[f64], alpha: f64) -> Option<(f64, f64)> {
    let c = walsh_critical(log_diffs.len(), alpha)?;
    let mut walsh = Vec::new();
    for i in 0..log_diffs.len() {
        for j in i..log_diffs.len() {
            walsh.push((log_diffs[i] + log_diffs[j]) / 2.0);
        }
    }
    walsh.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n_w = walsh.len();
    Some((walsh[c].exp(), walsh[n_w - 1 - c].exp()))
}

/// Exact null of the Mann-Whitney U (no ties) for sizes n, m:
/// counts[u], total C(n+m, n).
fn mann_whitney_null(n: usize, m: usize) -> Vec<f64> {
    // f[i][j][u]: arrangements of i x's and j y's with U = u (x before y counts).
    let umax = n * m;
    let mut f = vec![vec![vec![0f64; umax + 1]; m + 1]; n + 1];
    for row in f[0].iter_mut() {
        row[0] = 1.0;
    }
    for i in 1..=n {
        f[i][0][0] = 1.0;
        for j in 1..=m {
            for u in 0..=umax {
                // last element is a y (larger than all i x's: adds i), or an x (adds 0).
                let from_y = if u >= i { f[i][j - 1][u - i] } else { 0.0 };
                f[i][j][u] = f[i - 1][j][u] + from_y;
            }
        }
    }
    f[n][m].clone()
}

/// Exact unpaired Mann-Whitney p-value, alternative: x tends to be lower than y.
/// Ties get midranks; the exact null is enumerated conditionally on the tie
/// pattern (DP over doubled midrank sums).
pub fn mann_whitney_less(x: &[f64], y: &[f64]) -> f64 {
    let (n, m) = (x.len(), y.len());
    let mut all: Vec<(f64, bool)> = x.iter().map(|&v| (v, true)).chain(y.iter().map(|&v| (v, false))).collect();
    all.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let nn = all.len();
    let mut r2 = vec![0usize; nn]; // doubled midranks
    let mut i = 0;
    while i < nn {
        let mut j = i;
        while j + 1 < nn && all[j + 1].0 == all[i].0 {
            j += 1;
        }
        for r in r2[i..=j].iter_mut() {
            *r = i + j + 2;
        }
        i = j + 1;
    }
    let obs: usize = (0..nn).filter(|&k| all[k].1).map(|k| r2[k]).sum();
    let smax: usize = r2.iter().sum();
    // ways[k][s]: subsets of size k with doubled rank sum s.
    let mut ways = vec![vec![0f64; smax + 1]; n + 1];
    ways[0][0] = 1.0;
    for &r in &r2 {
        for k in (1..=n).rev() {
            for s in (r..=smax).rev() {
                ways[k][s] += ways[k - 1][s - r];
            }
        }
    }
    let tot: f64 = ways[n].iter().sum();
    let _ = m;
    ways[n][..=obs].iter().sum::<f64>() / tot
}

/// Unpaired HL shift interval on logs (x - y), exponentiated to a ratio.
pub fn hl_unpaired_interval(x: &[f64], y: &[f64], alpha: f64) -> Option<(f64, f64, f64)> {
    let (n, m) = (x.len(), y.len());
    let mut d: Vec<f64> = x.iter().flat_map(|a| y.iter().map(move |b| a - b)).collect();
    d.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let est = median(&mut d.clone()).exp();
    let null = mann_whitney_null(n, m);
    let tot: f64 = null.iter().sum();
    let mut cum = 0.0;
    let mut c = None;
    for (u, &k) in null.iter().enumerate() {
        cum += k;
        if cum / tot <= alpha + 1e-12 { c = Some(u) } else { break }
    }
    let c = c?;
    Some((est, d[c].exp(), d[d.len() - 1 - c].exp()))
}

/// Three-way verdict (Math 2949bf7b). Supported: Holm-adjusted p of the
/// margin-shifted test < alpha and the ratio's upper bound < 1 - X.
/// Refuted: the lower bound > 1 - X (the X% improvement is excluded).
/// Otherwise inconclusive. Bounds must come from the matching adjusted level.
pub fn verdict(adjusted_p: f64, lower: f64, upper: f64, min_effect: f64, alpha: f64) -> Verdict {
    let target = 1.0 - min_effect;
    if adjusted_p < alpha && upper < target {
        Verdict::Supported
    } else if lower > target {
        Verdict::Refuted
    } else {
        Verdict::Inconclusive
    }
}

/// Holm per-hypothesis levels: the hypothesis with the k-th smallest p
/// (0-based) is tested at alpha / (m - k). Intervals use this level.
pub fn holm_levels(p: &[f64], alpha: f64) -> Vec<f64> {
    let m = p.len();
    let mut idx: Vec<usize> = (0..m).collect();
    idx.sort_by(|&a, &b| p[a].partial_cmp(&p[b]).unwrap());
    let mut out = vec![0.0; m];
    for (k, &i) in idx.iter().enumerate() {
        out[i] = alpha / (m - k) as f64;
    }
    out
}

/// Design of one comparison. Values are raw (ns); logs are taken inside.
#[derive(Debug, Clone)]
pub enum Design {
    /// Randomised complete blocks: a[i] and b[i] share block i.
    Paired(Vec<f64>, Vec<f64>),
    /// Independent runs (shuffled order, no blocks).
    Unpaired(Vec<f64>, Vec<f64>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub ratio: f64,
    /// Raw p of the margin-shifted one-sided test.
    pub p_shifted: f64,
    pub p_holm: f64,
    pub level: f64,
    /// None = interval unattainable at this n and level.
    pub interval: Option<(f64, f64)>,
    pub verdict: Verdict,
}

fn shifted_p(d: &Design, shift: f64) -> f64 {
    match d {
        Design::Paired(a, b) => {
            let diffs: Vec<f64> = log_ratios(a, b).iter().map(|x| x - shift).collect();
            wilcoxon_signed_rank(&diffs, Alternative::Less)
        }
        Design::Unpaired(a, b) => {
            let x: Vec<f64> = a.iter().map(|v| v.ln() - shift).collect();
            let y: Vec<f64> = b.iter().map(|v| v.ln()).collect();
            mann_whitney_less(&x, &y)
        }
    }
}

fn estimate(d: &Design, level: f64) -> (f64, Option<(f64, f64)>) {
    match d {
        Design::Paired(a, b) => {
            let l = log_ratios(a, b);
            (hodges_lehmann_ratio(&l), hl_ratio_interval(&l, level))
        }
        Design::Unpaired(a, b) => {
            let x: Vec<f64> = a.iter().map(|v| v.ln()).collect();
            let y: Vec<f64> = b.iter().map(|v| v.ln()).collect();
            match hl_unpaired_interval(&x, &y, level) {
                Some((e, lo, hi)) => (e, Some((lo, hi))),
                None => {
                    let mut dd: Vec<f64> = x.iter().flat_map(|p| y.iter().map(move |q| p - q)).collect();
                    (median(&mut dd).exp(), None)
                }
            }
        }
    }
}

/// Confirmatory family: shift logs by ln(1 - X), test, Holm-adjust, build
/// intervals at each hypothesis's Holm level, then apply `verdict`.
pub fn evaluate_family(family: &[Design], min_effect: f64, alpha: f64) -> Vec<Outcome> {
    let shift = (1.0 - min_effect).ln();
    let p: Vec<f64> = family.iter().map(|d| shifted_p(d, shift)).collect();
    let adj = holm_adjust(&p);
    let lv = holm_levels(&p, alpha);
    family.iter().enumerate().map(|(i, d)| {
        let (ratio, interval) = estimate(d, lv[i]);
        let v = match interval {
            Some((lo, hi)) => verdict(adj[i], lo, hi, min_effect, alpha),
            None => Verdict::Inconclusive,
        };
        Outcome { ratio, p_shifted: p[i], p_holm: adj[i], level: lv[i], interval, verdict: v }
    }).collect()
}

/// Paired comparison kept for single exploratory use (one-sided 5% bounds).
#[derive(Debug, Clone)]
pub struct PairedResult {
    pub stat: TailStat,
    pub p_value: f64,
    pub hl_ratio: f64,
    pub interval: Option<(f64, f64)>,
}

pub fn compare(a: &[RunSummary], b: &[RunSummary], stat: TailStat) -> PairedResult {
    let av: Vec<f64> = a.iter().map(|r| r.tail(stat)).collect();
    let bv: Vec<f64> = b.iter().map(|r| r.tail(stat)).collect();
    let d = log_ratios(&av, &bv);
    PairedResult {
        stat,
        p_value: wilcoxon_signed_rank(&d, Alternative::Less),
        hl_ratio: hodges_lehmann_ratio(&d),
        interval: hl_ratio_interval(&d, 0.05),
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
    fn noisy_no_effect_cell_is_inconclusive() {
        // Math 2949bf7b: p = 0.58, HL ratio 1.10, upper bound 1.62 must not be Refuted.
        assert_eq!(verdict(0.58, 0.75, 1.62, 0.10, 0.05), Verdict::Inconclusive);
    }

    #[test]
    fn walsh_critical_exact() {
        assert_eq!(walsh_critical(4, 0.05), None);
        assert_eq!(walsh_critical(5, 0.05), Some(0));
        assert_eq!(walsh_critical(10, 0.05), Some(10));
        assert_eq!(walsh_critical(11, 0.05), Some(13));
        assert_eq!(walsh_critical(12, 0.05), Some(17));
        assert!(hl_ratio_interval(&[0.1, -0.2, 0.3], 0.05).is_none());
    }

    #[test]
    fn mann_whitney_exact_separated() {
        let x: Vec<f64> = (0..10).map(|i| i as f64).collect();
        let y: Vec<f64> = (10..20).map(|i| i as f64).collect();
        let p = mann_whitney_less(&x, &y);
        assert!((p - 1.0 / 184_756.0).abs() < 1e-15);
        assert!(mann_whitney_less(&y, &x) > 0.999);
        // all tied: p = 1
        assert!((mann_whitney_less(&[1.0, 1.0], &[1.0, 1.0]) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn unpaired_large_effect_supported_and_null_not() {
        let b: Vec<f64> = (0..10).map(|i| 1000.0 + 7.0 * i as f64).collect();
        let a: Vec<f64> = b.iter().map(|x| x * 0.5).collect();
        let same: Vec<f64> = b.iter().rev().cloned().collect();
        let out = evaluate_family(&[Design::Unpaired(a, b.clone()), Design::Unpaired(same, b)], 0.10, 0.05);
        assert_eq!(out[0].verdict, Verdict::Supported, "{out:?}");
        assert_ne!(out[1].verdict, Verdict::Supported);
        let (lo, hi) = out[0].interval.unwrap();
        assert!(lo <= 0.5 + 1e-9 && hi >= 0.5 - 1e-9);
    }

    #[test]
    fn claim_rule_needs_100_tail_samples() {
        assert!(claim_eligible(100_000, 0.999));
        assert!(!claim_eligible(50_000, 0.999));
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
        let av: Vec<f64> = a.iter().map(|r| r.p99).collect();
        let bv: Vec<f64> = b.iter().map(|r| r.p99).collect();
        let out = evaluate_family(&[Design::Paired(av, bv)], 0.10, 0.05);
        assert_eq!(out[0].verdict, Verdict::Supported, "{out:?}");
    }

    #[test]
    fn synthetic_no_difference_is_not_supported() {
        let b: Vec<_> = (0..10).map(|i| run(1000.0 + 13.0 * i as f64, 5e4)).collect();
        let a: Vec<_> = b.iter().enumerate()
            .map(|(i, r)| run(r.p99 * if i % 2 == 0 { 1.03 } else { 0.97 }, 5e4)).collect();
        let av: Vec<f64> = a.iter().map(|r| r.p999).collect();
        let bv: Vec<f64> = b.iter().map(|r| r.p999).collect();
        let out = evaluate_family(&[Design::Paired(av, bv)], 0.10, 0.05);
        assert_eq!(out[0].verdict, Verdict::Refuted, "{out:?}");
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
