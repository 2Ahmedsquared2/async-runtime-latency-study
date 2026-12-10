// `analyze` summarizes data/<host>/<tier>/ per cell in pilot mode (3 runs).
use std::process::Command;
fn write(d: &std::path::Path, rt: &str, wl: &str, i: u32, p99: u64) {
    std::fs::write(d.join(format!("{rt}_{wl}_run{i}.json")), format!(
        r#"{{"runtime":"{rt}","workload":"{wl}","count":100000000,"p50":{},"p90":{},"p99":{p99},"p999":{},"p9999":{},"max":{}}}"#,
        p99 / 2, p99 * 3 / 4, p99 * 2, p99 * 4, p99 * 10 + i as u64)).unwrap();
}
#[test]
fn pilot_summary_flags_noisy_cells_and_reports_max_raw() {
    let d = std::env::temp_dir().join(format!("analyze_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for (i, p) in [(1, 100), (2, 101), (3, 102)] { write(&d, "tokio-mt", "wake", i, p); }
    for (i, p) in [(1, 70), (2, 130), (3, 100)] { write(&d, "ours", "wake", i, p); }
    std::fs::write(d.join("hl-replay_hl1x_run1.json"), r#"{"speed":1}"#).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_analyze")).args(["--pilot", d.to_str().unwrap()]).output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{s}{}", String::from_utf8_lossy(&out.stderr));
    assert!(s.starts_with("runtime,workload,n_runs,samples_min,p50_median,"), "{s}");
    assert!(s.contains("tokio-mt,wake,3,100000000,50,"), "{s}");
    let ours = s.lines().find(|l| l.starts_with("ours,wake")).unwrap();
    assert!(ours.contains(",true,701,"), "{ours}");
    assert!(!s.contains("hl-replay"), "replay output has a different schema: {s}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn full_summary_reports_median_cis_iqr_robust_cv_and_sample_counts() {
    let d = std::env::temp_dir().join(format!("analyze_full_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=10u32 { write(&d, "smol", "wake", i, 100 + i as u64); }
    let out = Command::new(env!("CARGO_BIN_EXE_analyze")).args(["--full", d.to_str().unwrap()]).output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    let header = s.lines().next().unwrap();
    for col in ["n_runs", "samples_min", "p50_median", "p999_median", "p999_iqr", "p99_median", "p99_ci_exact_lo", "p99_ci_exact_hi", "p99_ci_boot_lo",
                "p99_ci_boot_hi", "p99_iqr", "p99_robust_cv"] {
        assert!(header.split(',').any(|c| c == col), "missing {col}: {header}");
    }
    let row = s.lines().find(|l| l.starts_with("smol,wake,10,100000000,") && l.contains(",105.5,102,109,")).unwrap_or_else(|| panic!("{s}"));
    assert!(!row.is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn pilot_cells_print_na_intervals_and_per_run_maxima() {
    let d = std::env::temp_dir().join(format!("analyze_na_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=3u32 { write(&d, "smol", "timer1ms", i, 0); }
    let out = Command::new(env!("CARGO_BIN_EXE_analyze")).args(["--pilot", d.to_str().unwrap()]).output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(!s.contains("NaN"), "{s}");
    let h: Vec<&str> = s.lines().next().unwrap().split(',').collect();
    let row: Vec<&str> = s.lines().nth(1).unwrap().split(',').collect();
    let col = |c: &str| row[h.iter().position(|x| *x == c).unwrap_or_else(|| panic!("no {c}"))];
    assert_eq!(col("p99_ci_exact_lo"), "NA");
    assert_eq!(col("p99_robust_cv"), "NA");
    assert_eq!(col("max_per_run"), "run1=1;run2=2;run3=3");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn compare_runs_paired_tests_and_only_calls_primary_winners() {
    let d = std::env::temp_dir().join(format!("analyze_cmp_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=10u32 {
        write(&d, "smol", "wake", i, 1000 + 13 * i as u64);
        write(&d, "tokio-mt", "wake", i, ((1000 + 13 * i) as f64 * (0.78 + 0.004 * i as f64)) as u64);
        write(&d, "smol", "spawn", i, 1000 + 13 * i as u64);
        write(&d, "tokio-mt", "spawn", i, ((1000 + 13 * i) as f64 * (0.78 + 0.004 * i as f64)) as u64);
    }
    let prereg = d.join("prereg.txt");
    // the full primary family spans runtime pairs; a pair with no data still counts (p = 1)
    for i in 1..=10u32 { write(&d, "tokio-ct", "wake", i, 1000 + 13 * i as u64); }
    std::fs::write(&prereg, "wake/p99/tokio-mt-vs-smol\nwake/p99/tokio-ct-vs-smol\nwake/p99/ours-vs-smol\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_analyze"))
        .args(["--compare", d.to_str().unwrap(), "tokio-mt", "smol", "--prereg", prereg.to_str().unwrap()]).output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{s}{}", String::from_utf8_lossy(&out.stderr));
    assert!(s.starts_with("id,role,family,n_pairs,perm_p,adj_p,hl_ratio,hl_lo,hl_hi,wilcoxon_p,boot_lo,boot_hi,winner"), "{s}");
    let w = s.lines().find(|l| l.starts_with("wake/p99/tokio-mt-vs-smol,primary,p99,10,")).unwrap_or_else(|| panic!("{s}"));
    assert!(w.ends_with(",tokio-mt"), "{w}");
    let sp = s.lines().find(|l| l.starts_with("spawn/p99/tokio-mt-vs-smol,exploratory,")).unwrap();
    assert!(sp.ends_with(",exploratory"), "{sp}");
    assert!(!s.contains("/max/"), "max is never tested: {s}");
    assert!(s.contains("wake/p99/tokio-ct-vs-smol,primary,p99,10,"), "other pair in the family: {s}");
    assert!(s.contains("wake/p99/ours-vs-smol,primary,p99,0,NA,1.000000"), "unavailable primary kept at p=1: {s}");
    // primary family has 3 members, so the winner's adjusted p is 3x its raw p
    let f: Vec<&str> = w.split(',').collect();
    let (raw, adj): (f64, f64) = (f[4].parse().unwrap(), f[5].parse().unwrap());
    assert!((adj - (3.0 * raw).min(1.0)).abs() < 1e-6, "{w}");
    // a missing pair is reported, not silently dropped
    std::fs::remove_file(d.join("smol_wake_run3.json")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_analyze")).args(["--compare", d.to_str().unwrap(), "tokio-mt", "smol"]).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("unpaired"));
    let _ = std::fs::remove_dir_all(&d);
}

fn run_analyze(args: &[&str]) -> (bool, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_analyze")).args(args).output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

#[test]
fn duplicate_runs_and_missing_counterparts_are_rejected() {
    let d = std::env::temp_dir().join(format!("analyze_dup_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=6u32 { write(&d, "smol", "wake", i, 100); write(&d, "tokio-mt", "wake", i, 90); }
    write(&d, "tokio-mt", "spawn", 1, 90);
    let (ok, _, err) = run_analyze(&["--compare", d.to_str().unwrap(), "tokio-mt", "smol"]);
    assert!(ok, "{err}");
    assert!(err.contains("spawn") && err.contains("no counterpart"), "{err}");
    std::fs::copy(d.join("smol_wake_run1.json"), d.join("copy_smol_wake_run1.json")).unwrap();
    let (ok, _, err) = run_analyze(&["--compare", d.to_str().unwrap(), "tokio-mt", "smol"]);
    assert!(!ok && err.contains("duplicate"), "{err}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn unsupported_tails_are_na_and_never_tested() {
    let d = std::env::temp_dir().join(format!("analyze_tail_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=10u32 {
        for (rt, p) in [("smol", 100u64), ("tokio-mt", 70)] {
            std::fs::write(d.join(format!("{rt}_wake_run{i}.json")), format!(
                r#"{{"runtime":"{rt}","workload":"wake","count":10000,"p50":{},"p90":{},"p99":{p},"p999":{},"p9999":{},"max":{}}}"#,
                p / 2 + i as u64, p * 3 / 4 + 3 * i as u64, p * 2, p * 4, p * 10)).unwrap();
        }
    }
    let (_, s, _) = run_analyze(&["--full", d.to_str().unwrap()]);
    let h: Vec<&str> = s.lines().next().unwrap().split(',').collect();
    let row: Vec<&str> = s.lines().nth(1).unwrap().split(',').collect();
    let col = |c: &str| row[h.iter().position(|x| *x == c).unwrap_or_else(|| panic!("no {c}"))];
    assert_eq!(col("p9999_median"), "NA");
    assert_eq!(col("p999_median"), "NA");
    // p90 is summarized; median of 50+3i (53..80) is 66.5, the mean would differ
    assert_eq!(col("p90_median"), "91.5");
    let (_, c, _) = run_analyze(&["--compare", d.to_str().unwrap(), "tokio-mt", "smol"]);
    assert!(c.lines().any(|l| l.starts_with("wake/p9999/") && l.contains(",0,NA,")), "{c}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn missing_max_is_na_not_zero_and_small_n_bootstrap_is_na() {
    let d = std::env::temp_dir().join(format!("analyze_max_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=3u32 { write(&d, "smol", "wake", i, 100 + i as u64); write(&d, "tokio-mt", "wake", i, 70 + i as u64); }
    std::fs::write(d.join("smol_wake_run1.json"),
        r#"{"runtime":"smol","workload":"wake","count":100000000,"p50":50,"p90":75,"p99":101,"p999":202,"p9999":404}"#).unwrap();
    let (_, s, _) = run_analyze(&["--pilot", d.to_str().unwrap()]);
    let row = s.lines().find(|l| l.starts_with("smol,wake")).unwrap();
    assert!(row.ends_with(",1022,1033,run1=NA;run2=1022;run3=1033"), "{row}");
    let (_, c, _) = run_analyze(&["--compare", d.to_str().unwrap(), "tokio-mt", "smol"]);
    let l = c.lines().find(|l| l.starts_with("wake/p99/")).unwrap();
    let f: Vec<&str> = l.split(',').collect();
    assert_eq!((f[10], f[11]), ("NA", "NA"), "{l}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn primary_needs_all_planned_pairs_and_enough_samples() {
    let d = std::env::temp_dir().join(format!("analyze_plan_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=6u32 { write(&d, "smol", "wake", i, 1000 + 13 * i as u64); write(&d, "tokio-mt", "wake", i, 700 + 9 * i as u64); }
    let pre = d.join("pre.txt");
    std::fs::write(&pre, "wake/p99/tokio-mt-vs-smol\n").unwrap();
    let (_, s, err) = run_analyze(&["--compare", d.to_str().unwrap(), "tokio-mt", "smol", "--prereg", pre.to_str().unwrap()]);
    let l = s.lines().find(|l| l.starts_with("wake/p99/")).unwrap_or_else(|| panic!("{s}{err}"));
    assert!(l.contains(",primary,p99,0,NA,1.000000") && l.ends_with(",none"), "6 of 10 planned pairs: {l}");
    assert!(err.contains("incomplete"), "{err}");
    // p99 floor: n(1-p) >= 10 means 1000 samples; 999 is unsupported
    use async_runtime_latency::analysis::tail_supported;
    assert!(!tail_supported(999, 0.99) && tail_supported(1000, 0.99));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn one_sided_missing_run_is_unavailable_not_fatal() {
    let d = std::env::temp_dir().join(format!("analyze_one_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=10u32 {
        for wl in ["wake", "spawn"] {
            write(&d, "smol", wl, i, 1000 + 13 * i as u64);
            if !(wl == "wake" && i == 10) { write(&d, "tokio-mt", wl, i, 700 + 9 * i as u64); }
        }
    }
    let pre = d.join("pre.txt");
    std::fs::write(&pre, "wake/p99/tokio-mt-vs-smol\nspawn/p99/tokio-mt-vs-smol\n").unwrap();
    let (ok, s, err) = run_analyze(&["--compare", d.to_str().unwrap(), "tokio-mt", "smol", "--prereg", pre.to_str().unwrap()]);
    assert!(ok, "{s}{err}");
    let w = s.lines().find(|l| l.starts_with("wake/p99/")).unwrap_or_else(|| panic!("{s}"));
    assert!(w.contains(",primary,p99,0,NA,1.000000") && w.ends_with(",none"), "{w}");
    assert!(s.lines().any(|l| l.starts_with("wake/p999/") && l.contains(",0,NA,")), "{s}");
    let sp = s.lines().find(|l| l.starts_with("spawn/p99/")).unwrap();
    assert!(sp.contains(",primary,p99,10,") && sp.ends_with(",tokio-mt"), "{sp}");
    assert!(err.contains("unpaired"), "{err}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn p99_cv_and_rerun_flag_respect_sample_floor() {
    for (count, gated) in [(999u64, true), (1000, false)] {
        let d = std::env::temp_dir().join(format!("analyze_cv_{}_{count}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for i in 1..=3u32 {
            let c = if i == 1 { count } else { 100000 };
            std::fs::write(d.join(format!("smol_wake_run{i}.json")), format!(
                r#"{{"runtime":"smol","workload":"wake","count":{c},"p50":50,"p90":75,"p99":{},"p999":200,"p9999":400,"max":900}}"#,
                100 + 3 * i)).unwrap();
        }
        let (_, s, _) = run_analyze(&["--pilot", d.to_str().unwrap()]);
        let h: Vec<&str> = s.lines().next().unwrap().split(',').collect();
        let row: Vec<&str> = s.lines().nth(1).unwrap().split(',').collect();
        let col = |c: &str| row[h.iter().position(|x| *x == c).unwrap()];
        assert_eq!(col("p99_cv") == "NA", gated, "{s}");
        assert_eq!(col("needs_more_runs") == "NA", gated, "{s}");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn compare_prints_confirmatory_verdicts_from_math_fixes() {
    let d = std::env::temp_dir().join(format!("analyze_conf_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=10u32 {
        write(&d, "smol", "wake", i, 1000 + 13 * i as u64);
        write(&d, "tokio-mt", "wake", i, ((1000 + 13 * i) as f64 * (0.60 + 0.004 * i as f64)) as u64);
        write(&d, "smol", "spawn", i, 1000 + 13 * i as u64);
        write(&d, "tokio-mt", "spawn", i, ((1000 + 13 * i) as f64 * (1.00 + 0.004 * i as f64)) as u64);
    }
    // unpaired: tokio-ct uses run ids 11..=20, so the exact Mann-Whitney path is taken
    for i in 1..=10u32 { write(&d, "tokio-ct", "wake", i + 10, ((1000 + 13 * i) as f64 * 0.6) as u64); }
    let pre = d.join("pre.txt");
    std::fs::write(&pre, "wake/p99/tokio-mt-vs-smol\nspawn/p99/tokio-mt-vs-smol\nwake/p99/tokio-ct-vs-smol\nwake/p99/ours-vs-smol\n").unwrap();
    let (ok, s, err) = run_analyze(&["--compare", d.to_str().unwrap(), "tokio-mt", "smol", "--prereg", pre.to_str().unwrap(), "--planned", "10"]);
    assert!(ok, "{s}{err}");
    assert!(s.contains("confirmatory,design,delta,p_shifted,p_holm,level,ratio,lo,hi,verdict"), "{s}");
    let line = |p: &str| s.lines().find(|l| l.starts_with(p)).unwrap_or_else(|| panic!("{p}: {s}"));
    assert!(line("confirm:wake/p99/tokio-mt-vs-smol,paired,0.1,").contains(",Supported,"));
    assert!(line("confirm:spawn/p99/tokio-mt-vs-smol,paired,").contains(",Refuted,"));
    assert!(line("confirm:wake/p99/tokio-ct-vs-smol,unpaired,").contains(",Supported,"));
    assert!(line("confirm:wake/p99/ours-vs-smol,unavailable,").contains(",Inconclusive,"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn compare_rejects_bad_prereg_ids_and_deltas_without_panicking() {
    let d = std::env::temp_dir().join(format!("analyze_nits_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for i in 1..=10u32 { write(&d, "smol", "wake", i, 1000 + i as u64); write(&d, "tokio-mt", "wake", i, 700 + i as u64); }
    let pre = d.join("bad.txt");
    std::fs::write(&pre, "wake/p99\n").unwrap();
    let ds = d.to_str().unwrap();
    let (ok, _, err) = run_analyze(&["--compare", ds, "tokio-mt", "smol", "--prereg", pre.to_str().unwrap()]);
    assert!(!ok && err.contains("malformed prereg id") && !err.contains("panicked"), "{err}");
    for bad in ["1", "1.5", "-0.1", "0", "abc", "NaN"] {
        let (ok, _, err) = run_analyze(&["--compare", ds, "tokio-mt", "smol", "--delta", bad]);
        assert!(!ok && err.contains("--delta") && !err.contains("panicked"), "{bad}: {err}");
    }
    let (ok, _, err) = run_analyze(&["--compare", ds, "tokio-mt", "smol", "--planned", "x"]);
    assert!(!ok && err.contains("--planned") && !err.contains("panicked"), "{err}");
    let (ok, _, err) = run_analyze(&["--bogus"]);
    assert!(!ok && err.contains("--planned") && err.contains("--delta"), "{err}");
    // unavailable rows say why; a non-default delta is echoed and changes the verdict
    let pre = d.join("pre.txt");
    std::fs::write(&pre, "wake/p99/tokio-mt-vs-smol\nwake/p99/ours-vs-smol\n").unwrap();
    let (ok, s, err) = run_analyze(&["--compare", ds, "tokio-mt", "smol", "--prereg", pre.to_str().unwrap(), "--planned", "10", "--delta", "0.5"]);
    assert!(ok, "{s}{err}");
    let line = |p: &str| s.lines().find(|l| l.starts_with(p)).unwrap_or_else(|| panic!("{p}: {s}"));
    assert!(s.contains("verdict,reason"), "{s}");
    // a 30% improvement clears the default 10% margin but not a 50% one
    assert!(line("confirm:wake/p99/tokio-mt-vs-smol,paired,0.5,").ends_with(",Refuted,"), "{s}");
    assert!(line("confirm:wake/p99/ours-vs-smol,unavailable,").ends_with(",Inconclusive,missing runs"), "{s}");
    let _ = std::fs::remove_dir_all(&d);
}
