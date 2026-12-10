//! Statistical analysis pipeline (Article 2), per Math review (Session 0e012bfe)
//! and Data Science design (Session dd9834ec).
//!
//! - Full study: n = 10 runs per cell; pilot mode: 3 runs.
//! - Cells whose run-level p99 coefficient of variation exceeds 10% are flagged
//!   so n can be raised.
//! - Tail statistics (p99 and above) are compared with an exact paired Wilcoxon
//!   signed-rank test on log ratios, with a Hodges–Lehmann median ratio, and
//!   Holm correction for the confirmatory family.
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
/// B's. One-sided paired Wilcoxon on log ratios shifted by ln(1 - X), Holm-
/// adjusted. Supported if adjusted p < alpha and the HL ratio upper bound is
/// below (1 - X); refuted if the lower bound is above (1 - X); otherwise
/// inconclusive." (verdict fix: Math review 39c597b1 #3)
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

/// Largest c with P(T <= c) <= alpha under the exact Wilcoxon signed-rank
/// null for n untied pairs (Math review 39c597b1 #3). `None` when even
/// T = 0 has probability above alpha (n < 5 at 0.05): the bound is unattainable.
pub fn wilcoxon_critical_count(n: usize, alpha: f64) -> Option<usize> {
    let max = n * (n + 1) / 2;
    let mut ways = vec![0f64; max + 1];
    ways[0] = 1.0;
    for r in 1..=n {
        for t in (r..=max).rev() {
            ways[t] += ways[t - r];
        }
    }
    let total = 2f64.powi(n as i32);
    let mut cum = 0.0;
    let mut best = None;
    for (c, w) in ways.iter().enumerate() {
        cum += w;
        if cum / total <= alpha + 1e-12 {
            best = Some(c);
        } else {
            break;
        }
    }
    best
}

/// Exact distribution-free (lower, upper) bounds of the HL ratio from the
/// Walsh-average order statistics: each is a one-sided (1 - alpha) bound.
/// The upper bound is the (N - c)-th Walsh average, 1-indexed. `None` when
/// the bound is unattainable at this n.
pub fn hl_ratio_bounds(log_diffs: &[f64], alpha: f64) -> Option<(f64, f64)> {
    let c = wilcoxon_critical_count(log_diffs.len(), alpha)?;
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

/// Three-way verdict (Math review 39c597b1 #3). `p` must be the Holm-adjusted
/// margin-shifted p-value and `bounds` computed at the matching level.
/// Supported: p < alpha and upper bound < 1 - X. Refuted: lower bound > 1 - X
/// (the X% improvement is excluded). Otherwise, or with no attainable bound,
/// Inconclusive.
pub fn verdict(adjusted_p: f64, bounds: Option<(f64, f64)>, min_effect: f64, alpha: f64) -> Verdict {
    let target = 1.0 - min_effect;
    match bounds {
        Some((_, hi)) if adjusted_p < alpha && hi < target => Verdict::Supported,
        Some((lo, _)) if lo > target => Verdict::Refuted,
        _ => Verdict::Inconclusive,
    }
}

/// Paired comparison of two runtimes on one tail statistic.
#[derive(Debug, Clone)]
pub struct PairedResult {
    pub stat: TailStat,
    /// One-sided p for "ratio <= 1 - X": Wilcoxon on log ratios shifted by -ln(1 - X).
    pub p_value: f64,
    pub hl_ratio: f64,
    /// Exact HL ratio bounds at `alpha`; `None` if unattainable at this n.
    pub bounds: Option<(f64, f64)>,
}

pub fn compare(a: &[RunSummary], b: &[RunSummary], stat: TailStat, min_effect: f64, alpha: f64) -> PairedResult {
    let av: Vec<f64> = a.iter().map(|r| r.tail(stat)).collect();
    let bv: Vec<f64> = b.iter().map(|r| r.tail(stat)).collect();
    let d = log_ratios(&av, &bv);
    let shift = (1.0 - min_effect).ln();
    let shifted: Vec<f64> = d.iter().map(|x| x - shift).collect();
    PairedResult {
        stat,
        p_value: wilcoxon_signed_rank(&shifted, Alternative::Less),
        hl_ratio: hodges_lehmann_ratio(&d),
        bounds: hl_ratio_bounds(&d, alpha),
    }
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
        let res = compare(&a, &b, TailStat::P99, 0.10, 0.05);
        assert!(res.hl_ratio < 0.82 && res.hl_ratio > 0.78);
        let adj = holm_adjust(&[res.p_value, 0.5]);
        assert_eq!(verdict(adj[0], res.bounds, 0.10, 0.05), Verdict::Supported);
    }

    #[test]
    fn synthetic_no_difference_is_not_supported() {
        let b: Vec<_> = (0..10).map(|i| run(1000.0 + 13.0 * i as f64, 5e4)).collect();
        let a: Vec<_> = b.iter().enumerate()
            .map(|(i, r)| run(r.p99 * if i % 2 == 0 { 1.03 } else { 0.97 }, 5e4)).collect();
        let res = compare(&a, &b, TailStat::P999, 0.10, 0.05);
        assert_ne!(verdict(res.p_value, res.bounds, 0.10, 0.05), Verdict::Supported);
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

    #[test]
    fn math3_noisy_no_effect_cell_is_inconclusive() {
        // Math review 39c597b1 #3: a noisy cell with no effect used to return Refuted.
        let b: Vec<_> = (0..10).map(|_| run(1000.0, 5e4)).collect();
        let f = [1.6, 0.7, 1.3, 0.8, 1.5, 0.9, 1.2, 1.4, 0.75, 1.1];
        let a: Vec<_> = f.iter().map(|&x| run(1000.0 * x, 5e4)).collect();
        let res = compare(&a, &b, TailStat::P99, 0.10, 0.05);
        assert_eq!(verdict(res.p_value, res.bounds, 0.10, 0.05), Verdict::Inconclusive);
    }

    #[test]
    fn math3_clearly_slower_is_refuted_and_margin_shifts_p() {
        let b: Vec<_> = (0..10).map(|i| run(1000.0 + 13.0 * i as f64, 5e4)).collect();
        let a: Vec<_> = b.iter().enumerate()
            .map(|(i, r)| run(r.p99 * (1.40 + 0.004 * i as f64), 5e4)).collect();
        let res = compare(&a, &b, TailStat::P99, 0.10, 0.05);
        assert_eq!(verdict(res.p_value, res.bounds, 0.10, 0.05), Verdict::Refuted);
        // 5% faster: p for "theta < 0" is tiny, but "at least 10% lower" must not be supported.
        let c: Vec<_> = b.iter().enumerate()
            .map(|(i, r)| run(r.p99 * (0.95 + 0.001 * i as f64), 5e4)).collect();
        let res = compare(&c, &b, TailStat::P99, 0.10, 0.05);
        assert!(res.p_value > 0.5, "margin-shifted p {}", res.p_value);
        assert_ne!(verdict(res.p_value, res.bounds, 0.10, 0.05), Verdict::Supported);
    }

    #[test]
    fn math3_exact_critical_counts_and_small_n_unattainable() {
        assert_eq!(wilcoxon_critical_count(4, 0.05), None);
        let want = [(5, 0), (6, 2), (7, 3), (8, 5), (9, 8), (10, 10), (11, 13), (12, 17)];
        for (n, c) in want {
            assert_eq!(wilcoxon_critical_count(n, 0.05), Some(c), "n={n}");
        }
        assert!(hl_ratio_bounds(&[-0.1, -0.2, -0.3], 0.05).is_none());
    }
}
