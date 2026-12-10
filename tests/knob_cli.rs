//! Knob-sweep pilot runtime: `tokio-knob` builds a tokio runtime from the
//! ARL_KNOBS JSON settings map (same keys as configs/tuned), never from the
//! frozen presets, and records the knobs in the output.
use std::process::Command;

fn run(knobs: &str) -> (std::process::Output, std::path::PathBuf) {
    let out = std::env::temp_dir().join(format!("knob-cli-{}-{}.json", knobs.len(), std::process::id()));
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["tokio-knob", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .env("ARL_KNOBS", knobs).output().unwrap();
    (o, out)
}

#[test]
fn tokio_knob_applies_and_records_knobs() {
    let (o, out) = run(r#"{"flavor":"multi_thread","worker_threads":2,"event_interval":31,"global_queue_interval":17}"#);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(v["knobs"]["event_interval"], 31);
    assert_eq!(v["knobs"]["global_queue_interval"], 17);
}

#[test]
fn tokio_knob_unknown_setting_is_refused() {
    let (o, _) = run(r#"{"flavor":"multi_thread","bogus":1}"#);
    assert!(!o.status.success());
}

#[test]
fn tokio_knob_missing_env_is_refused() {
    let out = std::env::temp_dir().join("knob-cli-missing.json");
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["tokio-knob", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .env_remove("ARL_KNOBS").output().unwrap();
    assert!(!o.status.success());
}
