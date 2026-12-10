// Paper-grade per-cell and paired statistics (Researcher requirements 6-8).
use async_runtime_latency::analysis::*;

fn close(a: f64, b: f64) -> bool { (a - b).abs() < 1e-9 }

#[test]
fn cell_summary_uses_median_not_mean_of_percentiles() {
    let s = cell_summary(&[100.0, 101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0, 108.0, 1000.0], 7);
    assert_eq!(s.n, 10);
    assert!(close(s.median, 104.5), "{}", s.median);
    // IQR with type-7 quantiles: q1 = 102.25, q3 = 106.75
    assert!(close(s.iqr, 4.5), "{}", s.iqr);
    // robust CV = 1.4826 * MAD / median; MAD here = 2.5
    assert!(close(s.robust_cv, 1.4826 * 2.5 / 104.5), "{}", s.robust_cv);
}

#[test]
fn exact_median_ci_uses_order_statistics() {
    let xs: Vec<f64> = (1..=10).map(f64::from).collect();
    let ci = median_ci_exact(&xs, 0.95);
    // n = 10: ranks 2 and 9 give 97.85% coverage, the narrowest >= 95%.
    assert_eq!((ci.lo, ci.hi), (2.0, 9.0));
    assert!((ci.coverage - 0.978_515_625).abs() < 1e-9, "{}", ci.coverage);
}

#[test]
fn bootstrap_median_ci_is_seeded_and_brackets_median() {
    let xs: Vec<f64> = (1..=10).map(|i| 100.0 + i as f64).collect();
    let a = median_ci_bootstrap(&xs, 0.95, 2000, 42);
    let b = median_ci_bootstrap(&xs, 0.95, 2000, 42);
    assert_eq!((a.lo, a.hi), (b.lo, b.hi));
    assert!(a.lo <= 105.5 && a.hi >= 105.5 && a.lo >= 101.0 && a.hi <= 110.0);
}

#[test]
fn permutation_test_exact_sign_flip() {
    let d: Vec<f64> = (1..=10).map(|i| -(i as f64) * 0.01).collect();
    // all negative: only the all-negative and all-positive assignments are as extreme
    assert!((paired_permutation_p(&d) - 2.0 / 1024.0).abs() < 1e-12);
    assert!(paired_permutation_p(&[0.1, -0.1, 0.2, -0.2]) > 0.5);
}

#[test]
fn hodges_lehmann_two_sided_ci_excludes_zero_for_clear_shift() {
    let d: Vec<f64> = (0..10).map(|i| -0.2 + 0.004 * i as f64).collect();
    let r = hl_estimate(&d);
    assert!(r.lo < r.estimate && r.estimate < r.hi);
    assert!(r.hi < 0.0);
    let mixed = [0.05, -0.04, 0.03, -0.05, 0.02, -0.01, 0.04, -0.03, 0.01, -0.02];
    let m = hl_estimate(&mixed);
    assert!(m.lo < 0.0 && m.hi > 0.0);
}

#[test]
fn paired_bootstrap_ci_is_seeded() {
    let d: Vec<f64> = (0..10).map(|i| -0.2 + 0.004 * i as f64).collect();
    let a = paired_bootstrap_ci(&d, 0.95, 2000, 7);
    assert_eq!(a, paired_bootstrap_ci(&d, 0.95, 2000, 7));
    assert!(a.1 < 0.0);
}

#[test]
fn holm_is_applied_within_each_family_only() {
    let tests = vec![
        ("p99", 0.01), ("p99", 0.04), ("p999", 0.04),
    ];
    let adj = holm_by_family(&tests);
    assert!(close(adj[0], 0.02) && close(adj[1], 0.04) && close(adj[2], 0.04), "{adj:?}");
}

#[test]
fn primary_family_is_capped_at_twelve() {
    assert_eq!(PRIMARY_TEST_BUDGET, 12);
    let ps: Vec<(&str, f64)> = (0..14).map(|_| ("p99", 0.001)).collect();
    let roles = classify_tests(&ps);
    assert_eq!(roles.iter().filter(|r| **r == Role::Primary).count(), 12);
    assert_eq!(roles[12], Role::Exploratory);
}

#[test]
fn win_needs_ci_excluding_zero_and_more_than_five_percent() {
    // log-ratio CI of A/B
    assert_eq!(winner(0.01, (-0.20, -0.10)), Winner::A);
    assert_eq!(winner(0.01, (-0.04, -0.01)), Winner::None, "gap under 5%");
    assert_eq!(winner(0.01, (-0.20, 0.01)), Winner::None, "CI crosses zero");
    assert_eq!(winner(0.20, (-0.20, -0.10)), Winner::None, "not significant");
    assert_eq!(winner(0.01, (0.10, 0.30)), Winner::B);
}

#[test]
fn max_report_has_no_test_fields() {
    let runs: Vec<RunSummary> = [3e4, 9e4].iter().map(|&m| RunSummary { p50: 1.0, p99: 2.0, p999: 3.0, p9999: 4.0, max: m, samples: 10 }).collect();
    let m = max_report(&runs);
    assert_eq!(m.per_run, vec![3e4, 9e4]);
}
