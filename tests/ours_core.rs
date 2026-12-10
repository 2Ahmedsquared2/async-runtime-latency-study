// Latency item 6: `ours` must never pin to core 0 (the IRQ core) and must
// match the baseline pinning, so core 0 is refused and the run matrix
// records the core it used.
use std::process::Command;
fn bin() -> &'static str { env!("CARGO_BIN_EXE_async-runtime-latency") }
#[test]
fn ours_core_zero_refused() {
    let d = tempfile_dir();
    let out = Command::new(bin()).args(["ours", "wake", "0", "0.1", &format!("{d}/o.json")])
        .env("OURS_CORE", "0").output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!std::path::Path::new(&format!("{d}/o.json")).exists());
}
#[test]
fn env_capture_records_ours_core() {
    let out = Command::new("bash").arg("scripts/env_capture.sh")
        .env("OURS_CORE", "3").env("ENV_LABEL", "pilot/local, not AWS").output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("\"ours_core\": \"3\""), "{s}");
}
#[test]
fn run_matrix_derives_ours_core_from_pin() {
    let s = std::fs::read_to_string("scripts/run_matrix.sh").unwrap();
    assert!(s.contains("export OURS_CORE=$first"), "run_matrix must set OURS_CORE from PIN");
}
fn tempfile_dir() -> String {
    let d = std::env::temp_dir().join(format!("oc{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap(); d.to_string_lossy().into()
}
