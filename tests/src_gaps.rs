//! Small rules of the measuring code: one way to record a sample, early timer wake-ups are
//! counted, a completion belongs to the op that waits for it, a failed syscall is not ignored.
use async_runtime_latency::{mini, uring_fixed, workloads};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

// `Histogram::record` fails above 60 s and would end the run; `record_ns` keeps the sample as 60 s.
#[test]
fn every_sample_goes_through_record_ns() {
    let mut direct = Vec::new();
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_none_or(|e| e != "rs") || p.ends_with("workloads.rs") { continue; }
        for (i, l) in std::fs::read_to_string(&p).unwrap().lines().enumerate() {
            if l.contains(".record(") { direct.push(format!("{}:{}", p.display(), i + 1)); }
        }
    }
    assert!(direct.is_empty(), "records without record_ns: {direct:?}");
}

// A notifier started any other way inherits the measured thread's one-core pin, and its wake
// numbers cannot be compared with the rest. Every notifier loops over `rx`.
#[test]
fn every_wake_notifier_is_placed_by_spawn_notifier() {
    for f in ["main.rs", "adapters.rs", "floor.rs"] {
        let s = std::fs::read_to_string(format!("{}/src/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let (loops, placed) = (s.matches("for () in rx").count(), s.matches("placement::spawn_notifier(").count());
        assert!(loops > 0, "{f}: no notifier found");
        assert_eq!(placed, loops, "{f}: {loops} notifiers, {placed} placed by spawn_notifier");
    }
}

#[test]
fn early_wakeup_is_counted_and_its_recorded_value_stays_the_same() {
    let d = Duration::from_micros(100);
    let early = AtomicU64::new(0);
    assert_eq!(workloads::timer_late_ns(Duration::from_micros(130), d, &early), 30_000);
    assert_eq!(workloads::timer_late_ns(d, d, &early), 0, "exactly on time is not early");
    assert_eq!(early.load(Relaxed), 0);
    assert_eq!(workloads::timer_late_ns(d - Duration::from_nanos(1), d, &early), 0);
    assert_eq!(workloads::timer_late_ns(Duration::ZERO, d, &early), 0);
    assert_eq!(early.load(Relaxed), 2);
}

fn run(rt: &str, wl: &str) -> serde_json::Value {
    let out = std::env::temp_dir().join(format!("gaps-{rt}-{wl}-{}.json", std::process::id()));
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, wl, "0.02", "0.05", out.to_str().unwrap()]).env("MINI_STEP", "1").output().unwrap();
    assert!(o.status.success(), "{rt}/{wl}: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap()
}

#[test]
fn timer_cells_report_early_wakeups_and_other_cells_do_not() {
    for rt in ["tokio-ct", "smol", "mini", "glommio-knob", "monoio-knob", "compio-knob", "busypoll", "floor"] {
        for wl in ["timer100us", "timer1ms"] {
            if rt == "floor" && wl == "timer100us" { continue; }
            let v = run(rt, wl);
            let n = v["early_wakeups"].as_u64().unwrap_or_else(|| panic!("{rt}/{wl}: no early_wakeups"));
            assert!(n <= v["count"].as_u64().unwrap(), "{rt}/{wl}: {n} early of {}", v["count"]);
        }
    }
    assert!(run("busypoll", "spawn").get("early_wakeups").is_none());
}

#[test]
fn mini_echo_round_trips_both_sizes() {
    for wl in ["echo64", "echo4k"] { assert!(run("mini", wl)["count"].as_u64().unwrap() > 0, "{wl}"); }
}

#[test]
fn a_completion_of_another_op_is_refused() {
    assert_eq!(uring_fixed::check_completion(7, 7), Ok(()));
    assert!(uring_fixed::check_completion(7, 6).is_err());
    assert!(uring_fixed::check_completion(7, 0).is_err());
}

#[test]
fn mini_reports_a_failed_syscall_unless_it_is_harmless() {
    assert_eq!(mini::check_call("ok", 8, libc::EAGAIN), Ok(()));
    // SAFETY: closing an invalid descriptor only fails with EBADF.
    let r = unsafe { libc::close(-1) };
    let e = mini::check_call("close", r as i64, libc::EAGAIN).unwrap_err();
    assert!(e.starts_with("mini: close: "), "{e}");
    // SAFETY: as above.
    let r = unsafe { libc::close(-1) };
    assert_eq!(mini::check_call("close", r as i64, libc::EBADF), Ok(()));
}
