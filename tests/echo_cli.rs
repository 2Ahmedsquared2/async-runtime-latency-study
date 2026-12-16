//! A3: one echo loop for all runtimes. Every runtime runs the same closed loop
//! (write, read back, record; no timer pacing), so a 0.3 s measurement finishes far
//! more round trips than the old 100 µs schedule's ~3000.
use std::process::Command;

fn count(rt: &str, wl: &str, knobs: Option<&str>) -> u64 {
    let out = std::env::temp_dir().join(format!("echo-cli-{rt}-{wl}-{}.json", std::process::id()));
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    c.args([rt, wl, "0.02", "0.3", out.to_str().unwrap()]);
    if let Some(k) = knobs { c.env("ARL_KNOBS", k); }
    let o = c.output().unwrap();
    assert!(o.status.success(), "{rt} {wl}: {}", String::from_utf8_lossy(&o.stderr));
    let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap();
    j["count"].as_u64().unwrap()
}

#[test]
fn echo_is_closed_loop_on_every_epoll_runtime() {
    for (rt, k) in [("tokio-ct", None), ("tokio-mt", None), ("smol", None), ("tokio-knob", Some(r#"{"flavor":"multi_thread"}"#))] {
        for wl in ["echo64", "echo4k"] {
            let n = count(rt, wl, k);
            assert!(n > 4000, "{rt} {wl}: {n} samples; a paced (timer) loop gives ~3000, closed loop must exceed it");
        }
    }
}
