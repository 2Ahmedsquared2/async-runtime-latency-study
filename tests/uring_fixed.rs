//! A2: registered buffers (io_uring register_buffers + READ_FIXED/WRITE_FIXED) as a raw
//! io_uring echo pair (runtime `uring-fixed`). `registered:false` is its own base (same
//! raw ring, plain READ/WRITE). A kernel refusal exits 3 with "NOT RUN"; bad config exits 2.
use std::process::Command;

fn run(wl: &str, knobs: &str) -> (std::process::Output, serde_json::Value) {
    let out = std::env::temp_dir().join(format!("uring-fixed-{}-{}-{}.json", wl, knobs.len(), std::process::id()));
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["uring-fixed", wl, "0.02", "0.05", out.to_str().unwrap()]).env("ARL_KNOBS", knobs).output().unwrap();
    let v = std::fs::read_to_string(&out).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null);
    (o, v)
}
fn ok_or_not_run(wl: &str, knobs: &str) {
    let (o, v) = run(wl, knobs);
    let err = String::from_utf8_lossy(&o.stderr);
    if o.status.code() == Some(3) { assert!(err.contains("NOT RUN"), "{err}"); return; }
    assert!(o.status.success(), "{err}");
    assert!(!v["knobs"]["registered"].is_null(), "knob not recorded: {v}");
    assert!(v["count"].as_u64().unwrap_or(0) > 0, "no samples: {v}");
    assert!(v["p50"].as_u64().unwrap_or(u64::MAX) < 10_000_000, "echo p50 >= 10 ms: {v}");
}

#[test] fn regbuf_echo64() { ok_or_not_run("echo64", r#"{"registered":true}"#); }
#[test] fn regbuf_echo4k() { ok_or_not_run("echo4k", r#"{"registered":true}"#); }
#[test] fn plain_base_echo64() { ok_or_not_run("echo64", r#"{"registered":false}"#); }
#[test] fn regbuf_with_pin_and_entries() { ok_or_not_run("echo64", r#"{"registered":true,"pin_core":0,"entries":8,"nodelay":true}"#); }

#[test] fn missing_registered_key_is_bad_config() { assert_eq!(run("echo64", "{}").0.status.code(), Some(2)); }
#[test] fn unknown_key_is_bad_config() { assert_eq!(run("echo64", r#"{"registered":true,"bogus":1}"#).0.status.code(), Some(2)); }
#[test] fn non_echo_workload_is_bad_config() { assert_eq!(run("spawn", r#"{"registered":true}"#).0.status.code(), Some(2)); }
#[test] fn bad_entries_is_bad_config_not_not_run() {
    for e in ["0", "3", "65536"] { assert_eq!(run("echo64", &format!(r#"{{"registered":true,"entries":{e}}}"#)).0.status.code(), Some(2), "entries={e}"); }
}

#[test] fn only_einval_eperm_enosys_are_kernel_refusals() {
    use async_runtime_latency::adapters::uring_refusal;
    for c in [libc::EINVAL, libc::EPERM, libc::ENOSYS] {
        assert!(uring_refusal("register_buffers", std::io::Error::from_raw_os_error(c)).starts_with("NOT RUN: "), "{c}");
    }
    for c in [libc::ENOMEM, libc::EBADF, libc::EFAULT] {
        assert!(!uring_refusal("register_buffers", std::io::Error::from_raw_os_error(c)).starts_with("NOT RUN"), "{c}");
    }
}

#[test] fn round2_trials_have_live_uring_pair_with_own_base() {
    let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/configs/round2/trials")).unwrap();
    let live: Vec<_> = t.lines().filter(|l| !l.starts_with('#')).collect();
    assert!(live.iter().any(|l| l.starts_with("uring-base|") && l.contains("|uring-fixed|") && l.contains(r#""registered":false"#)), "{t}");
    assert!(live.iter().any(|l| l.starts_with("uring-regbuf|") && l.contains("|uring-fixed|") && l.contains(r#""registered":true"#)), "{t}");
}

// Review round 1: malformed optional knobs must be bad config, never silently defaulted.
#[test] fn malformed_optional_knobs_are_bad_config() {
    for k in [r#"{"registered":true,"nodelay":"false"}"#, r#"{"registered":true,"pin_core":"nope"}"#, r#"{"registered":"yes"}"#] {
        assert_eq!(run("echo64", k).0.status.code(), Some(2), "{k}");
    }
}
