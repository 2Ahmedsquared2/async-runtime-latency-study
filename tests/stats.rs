// Paper-grade per-cell and paired statistics (Researcher requirements 6-8).
use async_runtime_latency::analysis::*;

fn close(a: f64, b: f64) -> bool { (a - b).abs() < 1e-9 }

#[test]
fn cell_summary_uses_median_not_mean_of_percentiles() {
    let s = cell_summary(&[100.0, 101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0, 108.0, 1000.0], 7);
    let ci = s.ci_exact.expect("n=10 has an exact 95% interval");
    assert_eq!((ci.lo, ci.hi), (101.0, 108.0));
    assert_eq!(s.n, 10);
    assert!(close(s.median, 104.5), "{}", s.median);
    // IQR with type-7 quantiles: q1 = 102.25, q3 = 106.75
    assert!(close(s.iqr, 4.5), "{}", s.iqr);
    // robust CV = 1.4826 * MAD / median; MAD here = 2.5
    assert!(close(s.robust_cv.unwrap(), 1.4826 * 2.5 / 104.5));
}

#[test]
fn exact_median_ci_uses_order_statistics() {
    let xs: Vec<f64> = (1..=10).map(f64::from).collect();
    let ci = median_ci_exact(&xs, 0.95).unwrap();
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
    let (lo, hi) = r.ci.unwrap();
    assert!(lo < r.estimate && r.estimate < hi);
    assert!(hi < 0.0);
    let mixed = [0.05, -0.04, 0.03, -0.05, 0.02, -0.01, 0.04, -0.03, 0.01, -0.02];
    let (lo, hi) = hl_estimate(&mixed).ci.unwrap();
    assert!(lo < 0.0 && hi > 0.0);
}

#[test]
fn paired_bootstrap_ci_is_seeded() {
    let d: Vec<f64> = (0..10).map(|i| -0.2 + 0.004 * i as f64).collect();
    let a = paired_bootstrap_ci(&d, 0.95, 2000, 7);
    assert_eq!(a, paired_bootstrap_ci(&d, 0.95, 2000, 7));
    assert!(a.1 < 0.0);
}

fn test(id: &'static str, family: &'static str, p: f64) -> TestInput { TestInput { id, family, p } }

#[test]
fn holm_runs_within_each_family_over_primary_tests_only() {
    let prereg = ["H1", "H2", "H3"];
    let tests = vec![test("H1", "p99", 0.01), test("X9", "p99", 0.001), test("H2", "p99", 0.04), test("H3", "p999", 0.04)];
    let out = adjust(&tests, &prereg);
    assert_eq!(out[1].role, Role::Exploratory);
    assert!(close(out[0].adjusted_p, 0.02) && close(out[2].adjusted_p, 0.04) && close(out[3].adjusted_p, 0.04), "{out:?}");
}

#[test]
fn roles_come_from_preregistered_ids_not_input_order() {
    let prereg = ["H1", "H2"];
    let a = adjust(&[test("H1", "p99", 0.01), test("X", "p99", 0.01), test("H2", "p99", 0.01)], &prereg);
    let b = adjust(&[test("X", "p99", 0.01), test("H2", "p99", 0.01), test("H1", "p99", 0.01)], &prereg);
    assert_eq!(a.iter().find(|r| r.id == "X").unwrap().role, Role::Exploratory);
    assert_eq!(b.iter().find(|r| r.id == "X").unwrap().role, Role::Exploratory);
    assert_eq!(b.iter().filter(|r| r.role == Role::Primary).count(), 2);
}

#[test]
#[should_panic(expected = "at most 12")]
fn more_than_twelve_preregistered_tests_is_refused() {
    assert_eq!(PRIMARY_TEST_BUDGET, 12);
    let ids: Vec<&str> = ["a","b","c","d","e","f","g","h","i","j","k","l","m"].to_vec();
    adjust(&[], &ids);
}

#[test]
fn n3_pilot_has_no_95_percent_interval() {
    assert!(median_ci_exact(&[1.0, 2.0, 3.0], 0.95).is_none());
    assert!(hl_estimate(&[-0.1, -0.2, -0.3]).ci.is_none());
}

#[test]
fn zero_values_give_na_not_nan() {
    assert_eq!(robust_cv(&[0.0, 0.0, 0.0]), None);
    assert_eq!(cv(&[0.0, 0.0, 0.0]), None);
    assert!(log_ratios_checked(&[1.0, 0.0], &[1.0, 1.0]).is_none());
    assert_eq!(log_ratios_checked(&[2.0], &[1.0]).unwrap(), vec![2f64.ln()]);
}

#[test]
fn win_needs_ci_excluding_zero_and_more_than_five_percent() {
    assert_eq!(winner(0.01, None), Winner::None, "no CI, no call");
    // log-ratio CI of A/B
    assert_eq!(winner(0.01, Some((-0.20, -0.10))), Winner::A);
    assert_eq!(winner(0.01, Some((-0.04, -0.01))), Winner::None, "gap under 5%");
    assert_eq!(winner(0.01, Some((-0.20, 0.01))), Winner::None, "CI crosses zero");
    assert_eq!(winner(0.20, Some((-0.20, -0.10))), Winner::None, "not significant");
    assert_eq!(winner(0.01, Some((0.10, 0.30))), Winner::B);
}

#[test]
fn max_report_has_no_test_fields() {
    let runs: Vec<RunSummary> = [3e4, 9e4].iter().map(|&m| RunSummary { p50: 1.0, p99: 2.0, p999: 3.0, p9999: 4.0, max: m, samples: 10 }).collect();
    let m = max_report(&runs);
    assert_eq!(m.per_run, vec![3e4, 9e4]);
}
