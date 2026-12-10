// `analyze` summarizes data/<host>/<tier>/ per cell in pilot mode (3 runs).
use std::process::Command;
fn write(d: &std::path::Path, rt: &str, wl: &str, i: u32, p99: u64) {
    std::fs::write(d.join(format!("{rt}_{wl}_run{i}.json")), format!(
        r#"{{"runtime":"{rt}","workload":"{wl}","count":1000000,"p50":10,"p99":{p99},"p999":{},"p9999":{},"max":{}}}"#,
        p99 * 2, p99 * 4, p99 * 10 + i as u64)).unwrap();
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
    assert!(s.starts_with("runtime,workload,runs,median_p99,p99_log_sd,needs_more_runs,max_min,max_max"), "{s}");
    assert!(s.contains("tokio-mt,wake,3,101,"), "{s}");
    let ours = s.lines().find(|l| l.starts_with("ours,wake")).unwrap();
    assert!(ours.contains(",true,701,"), "{ours}");
    assert!(!s.contains("hl-replay"), "replay output has a different schema: {s}");
    assert!(s.contains("workload,runtime_a,runtime_b,delta,hl_ratio,lower,upper"), "{s}");
    // Noisy n = 3 cell: interval spans the margin, so no claim.
    assert!(s.contains("wake,ours,tokio-mt,0.1,") && s.contains("Inconclusive"), "{s}");
    let _ = std::fs::remove_dir_all(&d);
}
