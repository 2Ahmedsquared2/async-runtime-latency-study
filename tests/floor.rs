//! Floor control: lowest cost the harness can see for each workload.
//! `floor` is not a runtime. These tests check that each named workload
//! records samples, that echo bytes survive the loopback pair, and that an
//! unknown workload is refused without a record.
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static CALLS: AtomicUsize = AtomicUsize::new(0);

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_async-runtime-latency")
}

fn out_path(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "floor-{tag}-{}-{}.json",
        std::process::id(),
        CALLS.fetch_add(1, Ordering::SeqCst)
    ))
}

fn run_floor(wl: &str) -> (std::process::Output, std::path::PathBuf) {
    let out = out_path(wl);
    let o = Command::new(bin())
        .args(["floor", wl, "0.02", "0.05", out.to_str().unwrap()])
        .output()
        .unwrap();
    (o, out)
}

fn record_of(out: &std::path::Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn each_workload_returns_samples_and_writes_runtime_floor() {
    for wl in ["spawn", "wake", "timer1ms", "echo64"] {
        let (o, path) = run_floor(wl);
        assert!(
            o.status.success(),
            "floor/{wl}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert!(path.exists(), "floor/{wl} wrote no record");
        let v = record_of(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(v["runtime"], "floor", "{wl}: {v}");
        assert_eq!(v["workload"], wl, "{wl}: {v}");
        assert!(
            v["count"].as_u64().unwrap() > 0,
            "floor/{wl} recorded nothing: {v}"
        );
        let p50 = v["p50"].as_u64().unwrap_or_else(|| panic!("{wl}: no p50: {v}"));
        match wl {
            "timer1ms" => {
                assert_eq!(v["early_wakeups"].as_u64(), Some(0), "timer1ms spin cannot be early: {v}");
                assert!(p50 < 1_000_000, "timer1ms p50 {p50} ns is not lateness: {v}");
            }
            "spawn" => {
                assert!(p50 < 10_000, "spawn p50 {p50} ns: {v}");
                // record_ns clamps every sample to at least 1, so a spawn that timed nothing shows exactly 1.
                assert!(p50 > 1, "spawn p50 {p50} ns: two clock reads are never free: {v}");
            }
            "wake" => assert!(p50 < 1_000_000, "wake p50 {p50} ns: {v}"),
            "echo64" => {
                assert!(p50 < 1_000_000, "echo64 p50 {p50} ns: {v}");
                // Four loopback socket calls are never under 0.5 us; a clock taken after the round trip gives ~40 ns.
                assert!(p50 > 500, "echo64 p50 {p50} ns is not a round trip: {v}");
            }
            _ => {}
        }
    }
}

#[test]
fn floor_wake_keeps_the_harness_event_listener_notify() {
    let s = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/floor.rs")).unwrap();
    assert!(s.contains("event_listener::Event"), "floor wake must keep the harness notify");
    assert!(s.contains(".listen()"), "waiter must register a listener before the notify");
    // The waiter learns of the wake through a flag waker, as a runtime task does, and must not spin-poll the
    // listener: that takes the listener's lock on every poll and fights notify(1) for it.
    assert!(s.contains("impl std::task::Wake for FlagWake"), "waiter must wait through a flag waker");
    assert!(!s.contains("Waker::noop()"), "waiter must not spin-poll the listener with Waker::noop");
    assert!(s.contains(".notify(1)"), "notifier must call notify(1) inside the timed window");
}

#[test]
fn echo_bytes_round_trip_unchanged() {
    let mut payload = [0u8; 64];
    for (i, b) in payload.iter_mut().enumerate() {
        *b = u8::try_from(i).unwrap().wrapping_mul(3).wrapping_add(7);
    }
    let got = async_runtime_latency::floor::echo64_roundtrip(&payload).unwrap();
    assert_eq!(got, payload);
}

#[test]
fn floor_refuses_timer_spinner_and_driven_knobs() {
    for knobs in [r#"{"timer":"timerfd"}"#, r#"{"spinner_us":1}"#, r#"{"driven":true}"#] {
        let out = out_path("knobs");
        let o = Command::new(bin())
            .args(["floor", "timer1ms", "0.02", "0.05", out.to_str().unwrap()])
            .env("ARL_KNOBS", knobs)
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(2), "{knobs}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(!out.exists(), "refused knob must not write a record: {}", out.display());
    }
}

#[test]
fn unknown_workload_is_refused_with_exit_2_and_no_record() {
    let out = out_path("unknown");
    let o = Command::new(bin())
        .args(["floor", "no-such-workload", "0.02", "0.05", out.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(
        !out.exists(),
        "unknown workload must not write a record: {}",
        out.display()
    );
}

#[cfg(target_os = "linux")]
#[test]
fn floor_wake_reports_one_notifier_thread() {
    let out = out_path("wake-threads");
    let o = Command::new(bin())
        .args(["floor", "wake", "0.02", "0.05", out.to_str().unwrap()])
        .env("ARL_REPORT_THREADS", "1")
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&out);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let e = String::from_utf8_lossy(&o.stderr);
    let n: u64 = e
        .lines()
        .find_map(|l| l.strip_prefix("notifier_threads="))
        .expect(&e)
        .trim()
        .parse()
        .unwrap();
    assert_eq!(n, 1, "{e}");
}

#[test]
fn floor_core_non_numeric_is_refused() {
    let out = out_path("core-nan");
    let o = Command::new(bin())
        .args(["floor", "spawn", "0", "0.05", out.to_str().unwrap()])
        .env("FLOOR_CORE", "nope")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!out.exists());
}

#[cfg(unix)]
#[test]
fn floor_core_non_utf8_is_refused() {
    use std::os::unix::ffi::OsStringExt;
    let out = out_path("core-utf8");
    let o = Command::new(bin())
        .args(["floor", "spawn", "0", "0.05", out.to_str().unwrap()])
        .env("FLOOR_CORE", std::ffi::OsString::from_vec(vec![0xff]))
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!out.exists());
}

#[cfg(target_os = "linux")]
#[test]
fn floor_core_zero_is_refused() {
    let out = out_path("core0");
    let o = Command::new(bin())
        .args(["floor", "spawn", "0", "0.05", out.to_str().unwrap()])
        .env("FLOOR_CORE", "0")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!out.exists());
}
