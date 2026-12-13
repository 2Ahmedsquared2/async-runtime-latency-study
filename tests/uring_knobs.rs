//! A1: io_uring setup knobs for monoio-knob and compio-knob. Each knob must be
//! accepted, recorded in the output, and a kernel refusal must exit 3 with "NOT RUN".
use std::process::Command;

fn run(rt: &str, wl: &str, knobs: &str) -> (std::process::Output, serde_json::Value) {
    let out = std::env::temp_dir().join(format!("uring-{}-{}-{}.json", rt, knobs.len(), std::process::id()));
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, wl, "0.02", "0.05", out.to_str().unwrap()]).env("ARL_KNOBS", knobs).output().unwrap();
    let v = std::fs::read_to_string(&out).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null);
    (o, v)
}
fn ok_or_not_run(rt: &str, wl: &str, knobs: &str, key: &str) {
    let (o, v) = run(rt, wl, knobs);
    let err = String::from_utf8_lossy(&o.stderr);
    if o.status.code() == Some(3) { assert!(err.contains("NOT RUN"), "{err}"); return; }
    assert!(o.status.success(), "{err}");
    assert!(!v["knobs"][key].is_null(), "knob {key} not recorded: {v}");
}

#[test] fn monoio_sqpoll() { ok_or_not_run("monoio-knob", "echo64", r#"{"sqpoll_idle_ms":10}"#, "sqpoll_idle_ms"); }
#[test] fn monoio_coop_taskrun() { ok_or_not_run("monoio-knob", "echo64", r#"{"coop_taskrun":true}"#, "coop_taskrun"); }
#[test] fn monoio_defer_taskrun() { ok_or_not_run("monoio-knob", "echo64", r#"{"defer_taskrun":true}"#, "defer_taskrun"); }
#[test] fn monoio_timerfd_timer() { ok_or_not_run("monoio-knob", "timer100us", r#"{"timer":"timerfd"}"#, "timer"); }
#[test] fn compio_sqpoll() { ok_or_not_run("compio-knob", "echo64", r#"{"sqpoll_idle_ms":10}"#, "sqpoll_idle_ms"); }
#[test] fn uring_knob_on_legacy_driver_is_refused() {
    let (o, _) = run("monoio-knob", "spawn", r#"{"driver":"legacy","coop_taskrun":true}"#);
    assert_eq!(o.status.code(), Some(2));
}
