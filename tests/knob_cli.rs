//! Knob-sweep pilot runtime: `tokio-knob` builds a tokio runtime from the
//! ARL_KNOBS JSON settings map (same keys as configs/tuned), never from the
//! frozen presets, and records the knobs in the output.
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static CALLS: AtomicUsize = AtomicUsize::new(0);

/// Every call gets its own output file: tests run in parallel threads of one process, and two calls with
/// the same knobs (or the same length of knobs) must not write one file. Callers remove it with `read_and_remove`.
fn run(knobs: &str) -> (std::process::Output, std::path::PathBuf) {
    let out = std::env::temp_dir().join(format!("knob-cli-{}-{}.json", std::process::id(), CALLS.fetch_add(1, Ordering::SeqCst)));
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["tokio-knob", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .env("ARL_KNOBS", knobs).output().unwrap();
    (o, out)
}

fn read_and_remove(out: &std::path::Path) -> serde_json::Value {
    let text = std::fs::read_to_string(out).unwrap();
    let _ = std::fs::remove_file(out);
    serde_json::from_str(&text).unwrap()
}

#[test]
fn tokio_knob_applies_and_records_knobs() {
    let (o, out) = run(r#"{"flavor":"multi_thread","worker_threads":2,"event_interval":31,"global_queue_interval":17}"#);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v = read_and_remove(&out);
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

#[test]
fn tokio_knob_worker_driven_measures_on_a_worker_and_records_it() {
    for wl in ["spawn", "wake", "timer1ms", "echo64"] {
        let out = std::env::temp_dir().join(format!("knob-cli-wd-{wl}-{}.json", std::process::id()));
        let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
            .args(["tokio-knob", wl, "0.02", "0.05", out.to_str().unwrap()])
            .env("ARL_KNOBS", r#"{"flavor":"multi_thread","worker_driven":true}"#).output().unwrap();
        assert!(o.status.success(), "{wl}: {}", String::from_utf8_lossy(&o.stderr));
        let v = read_and_remove(&out);
        assert_eq!(v["knobs"]["worker_driven"], true);
        assert!(v["measure_thread"].as_str().unwrap().contains("worker"), "{wl}: {}", v["measure_thread"]);
    }
}

#[test]
fn next_screening_trials_are_accepted_and_only_the_driven_one_records_a_thread() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/configs/screening-next/screening.trials")).unwrap();
    let mut names = vec![];
    for l in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let f: Vec<&str> = l.split('|').collect();
        assert_eq!(f.len(), 4, "{l}");
        assert_eq!(f[2], "tokio-knob", "{l}");
        let knobs = f[3].strip_prefix("ARL_KNOBS=").unwrap_or_else(|| panic!("{l}"));
        let (o, out) = run(knobs);
        assert!(o.status.success(), "{}: {}", f[0], String::from_utf8_lossy(&o.stderr));
        let v = read_and_remove(&out);
        assert_eq!(v.get("measure_thread").is_some(), f[0] == "tokio-worker-driven", "{}", f[0]);
        names.push(f[0].to_string());
    }
    assert_eq!(names, ["tokio-base", "tokio-ct", "tokio-worker-driven"]);
}

#[test]
fn tokio_knob_default_output_has_no_measure_thread_key() {
    let (o, out) = run(r#"{"flavor":"multi_thread"}"#);
    assert!(o.status.success());
    let v = read_and_remove(&out);
    assert!(v.get("measure_thread").is_none());
}

#[test]
fn tokio_knob_worker_driven_on_current_thread_is_refused() {
    let (o, _) = run(r#"{"flavor":"current_thread","worker_driven":true}"#);
    assert!(!o.status.success());
}
