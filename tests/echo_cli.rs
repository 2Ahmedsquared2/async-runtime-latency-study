//! The harness's echo workloads run on the fixed 100 µs schedule (coordinated omission):
//! a 0.3 s measurement records ~3000 due round trips, not as many as a closed loop finishes.
use std::process::Command;

fn count(rt: &str, wl: &str) -> u64 {
    let out = std::env::temp_dir().join(format!("echo-cli-{rt}-{wl}-{}.json", std::process::id()));
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, wl, "0.02", "0.3", out.to_str().unwrap()]).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap();
    j["count"].as_u64().unwrap()
}

#[test]
fn harness_echo_uses_fixed_schedule() {
    for rt in ["tokio-ct", "tokio-mt", "smol"] {
        for wl in ["echo64", "echo4k"] {
            let n = count(rt, wl);
            assert!((2700..=3300).contains(&n), "{rt} {wl}: {n} samples, expected ~3000");
        }
    }
}
