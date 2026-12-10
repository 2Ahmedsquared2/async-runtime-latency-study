//! glommio-knob, monoio-knob and busypoll (no-runtime control) must run the
//! same workloads as tokio/smol and record their ARL_KNOBS settings.
use std::process::Command;
fn run(rt: &str, wl: &str, knobs: &str) -> std::process::Output {
    let out = std::env::temp_dir().join(format!("adapt-{rt}-{wl}-{}.json", std::process::id()));
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, wl, "0.02", "0.1", out.to_str().unwrap()]).env("ARL_KNOBS", knobs).output().unwrap();
    if o.status.success() {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert!(v["count"].as_u64().unwrap() > 0, "{rt}/{wl} recorded nothing");
        assert!(v["knobs"].is_object(), "{rt}/{wl} did not record knobs");
    }
    o
}
#[test]
fn new_runtimes_run_all_core_workloads() {
    for rt in ["glommio-knob", "monoio-knob", "compio-knob", "busypoll"] {
        for wl in ["spawn", "wake", "timer1ms", "echo64"] {
            let o = run(rt, wl, "{}");
            assert!(o.status.success(), "{rt}/{wl}: {}", String::from_utf8_lossy(&o.stderr));
        }
    }
}
#[test]
fn new_runtimes_refuse_unknown_knob() {
    for rt in ["glommio-knob", "monoio-knob", "compio-knob", "busypoll"] { assert!(!run(rt, "spawn", r#"{"bogus":1}"#).status.success(), "{rt}"); }
}
#[test]
fn monoio_legacy_driver_and_nodelay_knob() {
    assert!(run("monoio-knob", "echo64", r#"{"driver":"legacy"}"#).status.success());
    assert!(run("tokio-knob", "echo64", r#"{"flavor":"multi_thread","nodelay":false}"#).status.success());
}
