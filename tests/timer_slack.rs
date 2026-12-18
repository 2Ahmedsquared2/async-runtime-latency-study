//! ARL_TIMER_SLACK_NS sets the kernel timer slack (prctl PR_SET_TIMERSLACK) before any runtime
//! starts, so every thread the runtime creates inherits it. It is read back and recorded.
use std::process::Command;

fn run(slack: &str, rt: &str) -> (std::process::Output, std::path::PathBuf) {
    let out = std::env::temp_dir().join(format!("slack-{}-{}-{}.json", std::process::id(), rt, slack.len()));
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    c.args([rt, "spawn", "0.02", "0.05", out.to_str().unwrap()]);
    c.env("ARL_TIMER_SLACK_NS", slack);
    (c.output().unwrap(), out)
}

#[test]
fn bad_values_are_refused() {
    // 0 means "reset to the default 50 us" to the kernel; it would measure the baseline under a knob name.
    for bad in ["0", "abc", "-1", "1.5", "", "2147483648", "4294967297"] {
        let (o, _) = run(bad, "tokio-mt");
        assert_eq!(o.status.code(), Some(2), "{bad:?}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(String::from_utf8_lossy(&o.stderr).contains("ARL_TIMER_SLACK_NS"), "{bad:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn slack_is_set_read_back_and_recorded_for_every_runtime() {
    for rt in ["tokio-mt", "tokio-ct", "smol"] {
        let (o, out) = run("1", rt);
        assert!(o.status.success(), "{rt}: {}", String::from_utf8_lossy(&o.stderr));
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let _ = std::fs::remove_file(&out);
        assert_eq!(v["timer_slack_ns"], 1, "{rt}");
    }
}

#[cfg(not(target_os = "linux"))]
#[test]
fn off_linux_the_knob_is_refused_not_ignored() {
    let (o, _) = run("1", "tokio-mt");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("Linux"));
}
