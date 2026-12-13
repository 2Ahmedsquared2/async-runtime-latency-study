//! Round-2 io_uring knobs (configs/round2/trials): monoio sqpoll / coop_taskrun /
//! defer_taskrun / timer_1ms_fix and compio sqpoll. A kernel that refuses the ring
//! setup must exit 4 with "NOT RUN:" on stderr and write no result file, so the
//! analysis reports the cell as NOT RUN instead of measuring the baseline.
use std::process::{Command, Output};

fn run(rt: &str, wl: &str, knobs: &str, force_refuse: bool) -> (Output, std::path::PathBuf) {
    let out = std::env::temp_dir().join(format!("uring-{rt}-{wl}-{}-{}.json", knobs.len(), std::process::id()));
    let _ = std::fs::remove_file(&out);
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    c.args([rt, wl, "0.02", "0.1", out.to_str().unwrap()]).env("ARL_KNOBS", knobs);
    if force_refuse { c.env("ARL_FORCE_URING_REFUSE", "1"); } else { c.env_remove("ARL_FORCE_URING_REFUSE"); }
    (c.output().unwrap(), out)
}
fn stderr(o: &Output) -> String { String::from_utf8_lossy(&o.stderr).into_owned() }
/// Ran and recorded the knob, or the kernel refused it with the NOT RUN contract.
fn ran_or_not_run(rt: &str, wl: &str, knobs: &str, key: &str, val: &str) {
    let (o, out) = run(rt, wl, knobs, false);
    if o.status.code() == Some(4) { assert!(stderr(&o).starts_with("NOT RUN:"), "{}", stderr(&o)); assert!(!out.exists()); return; }
    assert!(o.status.success(), "{}", stderr(&o));
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(v["knobs"][key], serde_json::json!(val.parse::<serde_json::Value>().unwrap_or(val.into())));
}
fn refused_is_not_run(rt: &str, knobs: &str) {
    let (o, out) = run(rt, "spawn", knobs, true);
    assert_eq!(o.status.code(), Some(4), "{}", stderr(&o));
    assert!(stderr(&o).starts_with("NOT RUN:"), "{}", stderr(&o));
    assert!(!out.exists());
}

#[test]
fn monoio_sqpoll_runs_or_not_run() { ran_or_not_run("monoio-knob", "echo64", r#"{"uring":"sqpoll"}"#, "uring", "sqpoll"); }
#[test]
fn monoio_sqpoll_kernel_refusal_is_not_run() { refused_is_not_run("monoio-knob", r#"{"uring":"sqpoll"}"#); }
#[test]
fn monoio_unknown_uring_mode_is_refused() {
    let (o, _) = run("monoio-knob", "spawn", r#"{"uring":"bogus"}"#, false);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
}
#[test]
fn monoio_uring_mode_with_legacy_driver_is_refused() {
    let (o, _) = run("monoio-knob", "spawn", r#"{"driver":"legacy","uring":"sqpoll"}"#, false);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
}
#[test]
fn monoio_coop_taskrun_runs_or_not_run() { ran_or_not_run("monoio-knob", "echo64", r#"{"uring":"coop_taskrun"}"#, "uring", "coop_taskrun"); }
#[test]
fn monoio_coop_taskrun_kernel_refusal_is_not_run() { refused_is_not_run("monoio-knob", r#"{"uring":"coop_taskrun"}"#); }
#[test]
fn monoio_defer_taskrun_runs_or_not_run() {
    // DEFER_TASKRUN only posts completions on GETEVENTS: cover I/O, cross-thread wake and timers.
    for wl in ["echo64", "wake", "timer1ms"] { ran_or_not_run("monoio-knob", wl, r#"{"uring":"defer_taskrun"}"#, "uring", "defer_taskrun"); }
}
#[test]
fn monoio_defer_taskrun_kernel_refusal_is_not_run() { refused_is_not_run("monoio-knob", r#"{"uring":"defer_taskrun"}"#); }
/// monoio's timer wheel rounds to whole milliseconds, so stock timer1ms overshoots by
/// about 1 ms at p50. The fix sleeps on a timerfd read through the ring instead.
#[test]
fn monoio_timer_fix_removes_the_millisecond_overshoot() {
    for wl in ["timer1ms", "timer100us"] {
        let (o, out) = run("monoio-knob", wl, r#"{"timer_1ms_fix":true}"#, false);
        assert!(o.status.success(), "{}", stderr(&o));
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(v["knobs"]["timer_1ms_fix"], true);
        assert!(v["p50"].as_u64().unwrap() < 500_000, "{wl} p50 overshoot {} ns", v["p50"]);
    }
}
#[test]
fn monoio_timer_fix_needs_uring_driver() {
    let (o, _) = run("monoio-knob", "timer1ms", r#"{"driver":"legacy","timer_1ms_fix":true}"#, false);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
}
#[test]
fn compio_sqpoll_runs_or_not_run() { ran_or_not_run("compio-knob", "echo64", r#"{"uring":"sqpoll"}"#, "uring", "sqpoll"); }
#[test]
fn compio_sqpoll_kernel_refusal_is_not_run() { refused_is_not_run("compio-knob", r#"{"uring":"sqpoll"}"#); }
#[test]
fn compio_unknown_uring_mode_is_refused() {
    let (o, _) = run("compio-knob", "spawn", r#"{"uring":"defer_taskrun"}"#, false);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
}
