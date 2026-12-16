// Latency item 7: `wake` must use one long-lived notifier thread, not one OS thread per sample.
use std::process::Command;
#[test]
fn wake_uses_one_notifier_thread() {
    let d = std::env::temp_dir().join(format!("wk{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("o.json");
    let out = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["tokio-ct", "wake", "0", "0.3", f.to_str().unwrap()])
        .env("ARL_REPORT_THREADS", "1").output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let e = String::from_utf8_lossy(&out.stderr);
    let n: u64 = e.lines().find_map(|l| l.strip_prefix("notifier_threads=")).expect(&e).trim().parse().unwrap();
    assert_eq!(n, 1, "{e}");
}

// CI/CD r1 (PR #26): the mini notifier must not inherit the runtime's core-1 pin.
#[test]
fn mini_notifier_not_on_runtime_core() {
    let d = std::env::temp_dir().join(format!("wkm{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("o.json");
    let out = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["mini", "wake", "0", "0.2", f.to_str().unwrap()])
        .env("MINI_STEP", "2").env("MINI_CORE", "1").env("ARL_REPORT_THREADS", "1").output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let e = String::from_utf8_lossy(&out.stderr);
    let a = e.lines().find_map(|l| l.strip_prefix("notifier_affinity=")).expect(&e).trim().to_string();
    assert!(!a.split(',').any(|c| c == "1"), "notifier shares runtime core: {a}");
}
