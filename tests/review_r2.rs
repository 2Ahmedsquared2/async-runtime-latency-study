// PR #17 review round 2: censored probes kept apart from measured ones; ours pinning refused when it fails or mismatches.
use async_runtime_latency::workloads as wl;
use std::process::Command;
use std::time::Duration;
fn bin() -> &'static str { env!("CARGO_BIN_EXE_async-runtime-latency") }
fn dir() -> String { let d = std::env::temp_dir().join(format!("r2{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d.to_string_lossy().into() }
#[test]
fn uneven_separates_censored_from_measured() {
    let u = smol::block_on(wl::uneven_smol(Duration::from_millis(300)));
    assert!(u.measured.len() + u.censored.len() >= 2_700);
    let o = async_runtime_latency::summarize_uneven("smol", "uneven", &u);
    let j = serde_json::to_value(&o).unwrap();
    assert_eq!(j["count"].as_u64().unwrap(), u.measured.len());
    assert_eq!(j["censored_count"].as_u64().unwrap(), u.censored.len());
}
#[test]
fn cli_uneven_reports_censored_count() {
    let d = dir(); let p = format!("{d}/u.json");
    let o = Command::new(bin()).args(["smol", "uneven", "0", "0.2", &p]).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    assert!(j["censored_count"].is_u64(), "{j}");
}
#[test]
fn ours_unavailable_core_refused() {
    let d = dir(); let p = format!("{d}/o.json");
    let o = Command::new(bin()).args(["ours", "wake", "0", "0.1", &p]).env("OURS_CORE", "999").output().unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!std::path::Path::new(&p).exists());
}
fn matrix(pin: &str, oc: Option<&str>) -> std::process::Output {
    let d = dir();
    let mut c = Command::new("bash");
    // The script takes a checksum of both programs, and a debug build leaves no hl_replay in target/release.
    c.arg("scripts/run_matrix.sh").env("PIN", pin).env("DATA_DIR", format!("{d}/m")).env("RUNS", "0").env("BIN", "/bin/false").env("REPLAY_BIN", "/bin/false");
    if let Some(v) = oc { c.env("OURS_CORE", v); } else { c.env_remove("OURS_CORE"); }
    c.output().unwrap()
}
#[test]
fn matrix_refuses_pin_core_zero_and_mismatched_ours_core() {
    assert_eq!(matrix("taskset -c 0", None).status.code(), Some(2));
    assert_eq!(matrix("taskset -c 1", Some("3")).status.code(), Some(2));
}
#[test]
fn matrix_refuses_cpu_lists_ranges_and_masks() {
    for pin in ["taskset -c 1,0", "taskset -c 1-3", "taskset 0x2", "taskset -c 2,3", "numactl -C 1"] {
        assert_eq!(matrix(pin, None).status.code(), Some(2), "PIN={pin} must be refused");
    }
    assert_eq!(matrix("taskset -c 1", Some("1")).status.code(), Some(0));
}
