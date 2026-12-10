// `analyze` summarizes data/<host>/<tier>/ per cell in pilot mode (3 runs).
use std::process::Command;
fn write(d: &std::path::Path, rt: &str, wl: &str, i: u32, p99: u64) {
    std::fs::write(d.join(format!("{rt}_{wl}_run{i}.json")), format!(
        r#"{{"runtime":"{rt}","workload":"{wl}","count":1000000,"p50":{},"p99":{p99},"p999":{},"p9999":{},"max":{}}}"#,
        p99 / 2, p99 * 2, p99 * 4, p99 * 10 + i as u64)).unwrap();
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
    assert!(s.contains("tokio-mt,wake,3,1000000,50,"), "{s}");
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
    let row = s.lines().find(|l| l.starts_with("smol,wake,10,1000000,") && l.contains(",105.5,102,109,")).unwrap_or_else(|| panic!("{s}"));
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
    std::fs::write(&prereg, "wake/p99/tokio-mt-vs-smol\n").unwrap();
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
    // a missing pair is an error, not a silent drop
    std::fs::remove_file(d.join("smol_wake_run3.json")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_analyze")).args(["--compare", d.to_str().unwrap(), "tokio-mt", "smol"]).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unpaired"));
    let _ = std::fs::remove_dir_all(&d);
}
