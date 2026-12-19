//! W3: io_uring ring flags, SQPOLL, registered files and linked send/recv for
//! `uring-fixed`, plus `sq_thread_cpu` on monoio-knob. Unknown values are refused
//! (exit 2). A kernel refusal of a setup flag is `NOT RUN` (exit 3).
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_async-runtime-latency")
}

fn run(rt: &str, wl: &str, warmup: &str, measure: &str, knobs: &str) -> (std::process::Output, String) {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Relaxed);
    let out = std::env::temp_dir().join(format!("w3-ring-{}-{n}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(bin())
        .args([rt, wl, warmup, measure, out.to_str().unwrap()])
        .env("ARL_KNOBS", knobs)
        .output()
        .unwrap();
    let text = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    (o, text)
}

fn refuse(rt: &str, knobs: &str) -> String {
    let (o, text) = run(rt, "echo64", "0.02", "0.05", knobs);
    assert_eq!(o.status.code(), Some(2), "{rt} {knobs}: {}", String::from_utf8_lossy(&o.stderr));
    assert!(text.is_empty(), "a refused run must not write a record: {text}");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Kernel release from /proc, as (major, minor); false when it cannot be read.
fn kernel_at_least(major: u32, minor: u32) -> bool {
    let Ok(r) = std::fs::read_to_string("/proc/sys/kernel/osrelease") else { return false; };
    let mut it = r.trim().split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0));
    let (a, b) = (it.next().unwrap_or(0), it.next().unwrap_or(0));
    (a, b) >= (major, minor)
}

/// Short echo64 run. `None` means the kernel refused the ring (`NOT RUN`, exit 3).
fn record_or_not_run(rt: &str, knobs: &str) -> Option<serde_json::Value> {
    let (o, text) = run(rt, "echo64", "0.1", "0.3", knobs);
    let err = String::from_utf8_lossy(&o.stderr);
    if o.status.code() == Some(3) {
        assert!(err.contains("NOT RUN"), "{rt} {knobs}: {err}");
        assert!(text.is_empty(), "NOT RUN must not write a record: {text}");
        // Every W3 flag exists from Linux 6.1 (DEFER_TASKRUN is the newest), so on such a kernel
        // a NOT RUN is a failure, not a skip: a passing test must have run the flag.
        assert!(!kernel_at_least(6, 1), "{rt} {knobs}: NOT RUN on a 6.1+ kernel: {err}");
        eprintln!("NOT RUN (kernel older than 6.1): {rt} {knobs}");
        return None;
    }
    assert!(o.status.success(), "{rt} {knobs}: {err}");
    Some(serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rt} {knobs}: {e}: {text}")))
}

fn probe_list(v: &serde_json::Value, key: &str) -> Vec<String> {
    v["uring_probe"][key]
        .as_array()
        .unwrap_or_else(|| panic!("uring_probe.{key} missing: {v}"))
        .iter()
        .map(|f| f.as_str().unwrap_or_else(|| panic!("{key} entry is not a string: {v}")).to_string())
        .collect()
}

fn probe_flags(v: &serde_json::Value) -> Vec<String> {
    probe_list(v, "flags")
}

fn probe_requested(v: &serde_json::Value) -> Vec<String> {
    probe_list(v, "requested")
}

fn enters_per_rt(v: &serde_json::Value) -> f64 {
    v["enters_per_rt"]
        .as_f64()
        .or_else(|| v["uring_probe"]["enters_per_rt"].as_f64())
        .unwrap_or_else(|| panic!("enters_per_rt missing: {v}"))
}

#[test]
fn unknown_uring_fixed_ring_values_are_refused() {
    for k in [
        r#"{"registered":true,"defer_taskrun":"yes"}"#,
        r#"{"registered":true,"defer_taskrun":1}"#,
        r#"{"registered":true,"single_issuer":"true"}"#,
        r#"{"registered":true,"coop_taskrun":1}"#,
        r#"{"registered":true,"sqpoll_idle_ms":"10"}"#,
        r#"{"registered":true,"sqpoll_idle_ms":true}"#,
        r#"{"registered":true,"sqpoll_idle_ms":4294967296}"#,
        r#"{"registered":true,"sq_thread_cpu":"0"}"#,
        r#"{"registered":true,"sqpoll_idle_ms":10,"sq_thread_cpu":4294967296}"#,
        r#"{"registered":true,"registered_files":1}"#,
        r#"{"registered":true,"registered_files":"yes"}"#,
        r#"{"registered":true,"linked":"yes"}"#,
        r#"{"registered":true,"linked":1}"#,
    ] {
        let err = refuse("uring-fixed", k);
        assert!(
            err.contains("unsupported") || err.contains("exceeds") || err.contains("must be"),
            "{k}: {err}"
        );
    }
}

#[test]
fn unknown_monoio_sq_thread_cpu_value_is_refused() {
    let err = refuse("monoio-knob", r#"{"sqpoll_idle_ms":10,"sq_thread_cpu":"0"}"#);
    assert!(err.contains("sq_thread_cpu") || err.contains("unsupported"), "{err}");
    let err = refuse("monoio-knob", r#"{"sqpoll_idle_ms":10,"sq_thread_cpu":true}"#);
    assert!(err.contains("sq_thread_cpu") || err.contains("unsupported"), "{err}");
}

#[test]
fn sqpoll_with_coop_taskrun_is_bad_config_not_not_run() {
    let err = refuse("uring-fixed", r#"{"registered":false,"sqpoll_idle_ms":2000,"coop_taskrun":true}"#);
    assert!(err.contains("coop_taskrun") && err.contains("sqpoll") && !err.contains("NOT RUN"), "{err}");
    let err = refuse("monoio-knob", r#"{"sqpoll_idle_ms":10,"coop_taskrun":true}"#);
    assert!(err.contains("coop_taskrun") && err.contains("sqpoll") && !err.contains("NOT RUN"), "{err}");
}

#[test]
fn sq_thread_cpu_without_sqpoll_is_refused() {
    let err = refuse("uring-fixed", r#"{"registered":true,"sq_thread_cpu":0}"#);
    assert!(err.contains("sq_thread_cpu") && err.contains("sqpoll"), "{err}");
    let err = refuse("monoio-knob", r#"{"sq_thread_cpu":0}"#);
    assert!(err.contains("sq_thread_cpu") && err.contains("sqpoll"), "{err}");
}

#[cfg(target_os = "linux")]
#[test]
fn each_setup_flag_is_in_the_probe_or_not_run() {
    let cases = [
        (r#"{"registered":false,"coop_taskrun":true}"#, "coop_taskrun"),
        (r#"{"registered":false,"single_issuer":true}"#, "single_issuer"),
        (r#"{"registered":false,"defer_taskrun":true}"#, "defer_taskrun"),
        (r#"{"registered":false,"sqpoll_idle_ms":2000}"#, "sqpoll"),
        (r#"{"registered":false,"sqpoll_idle_ms":2000,"sq_thread_cpu":0}"#, "sq_thread_cpu"),
        (r#"{"registered":true,"registered_files":true}"#, "registered_files"),
        (r#"{"registered":false,"linked":true}"#, "linked"),
    ];
    for (knobs, flag) in cases {
        let Some(v) = record_or_not_run("uring-fixed", knobs) else { continue };
        // sqpoll and single_issuer are read back from the kernel params; the rest
        // cannot be, so they belong under requested, not flags.
        let proved = flag == "sqpoll" || flag == "single_issuer";
        let listed = if proved { probe_flags(&v) } else { probe_requested(&v) };
        assert!(listed.iter().any(|f| f == flag), "{knobs}: {flag} not in {listed:?}: {v}");
        if !proved {
            let flags = probe_flags(&v);
            assert!(
                !flags.iter().any(|f| f == flag),
                "{knobs}: {flag} listed as a kernel fact in flags {flags:?}: {v}"
            );
        }
        if flag == "defer_taskrun" {
            let flags = probe_flags(&v);
            assert!(
                flags.iter().any(|f| f == "single_issuer"),
                "defer_taskrun must also set single_issuer: {flags:?}: {v}"
            );
        }
        if flag == "sqpoll" || flag == "sq_thread_cpu" {
            assert_eq!(v["uring_probe"]["sqpoll"], true, "{knobs}: {v}");
            assert!(
                v["uring_probe"]["rings"][0]["sq_thread"].as_i64().unwrap_or(-1) > 0,
                "{knobs}: no SQ thread: {v}"
            );
        }
        assert!(v["count"].as_u64().unwrap_or(0) > 0, "{knobs}: no samples: {v}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linked_true_keeps_enters_near_one_per_round_trip() {
    let Some(v) = record_or_not_run("uring-fixed", r#"{"registered":false,"linked":true}"#) else { return };
    let e = enters_per_rt(&v);
    assert!(e <= 1.0 + 0.05, "linked enters_per_rt {e} > 1.05: {v}");
}

#[cfg(target_os = "linux")]
#[test]
fn sqpoll_cq_spin_keeps_enters_well_under_one() {
    let Some(v) = record_or_not_run("uring-fixed", r#"{"registered":false,"sqpoll_idle_ms":2000}"#) else { return };
    assert_eq!(v["uring_probe"]["sqpoll"], true, "{v}");
    let e = enters_per_rt(&v);
    assert!(e < 0.5, "SQPOLL CQ spin enters_per_rt {e} was not well under 1: {v}");
}

#[cfg(target_os = "linux")]
#[test]
fn monoio_sq_thread_cpu_with_sqpoll_runs_or_not_run() {
    let Some(v) = record_or_not_run("monoio-knob", r#"{"sqpoll_idle_ms":10,"sq_thread_cpu":0}"#) else { return };
    assert_eq!(v["knobs"]["sq_thread_cpu"], 0, "{v}");
    assert!(
        v["uring_probe"]["rings"][0]["sq_thread"].as_i64().unwrap_or(-1) > 0,
        "monoio sq_thread_cpu: no SQ thread: {v}"
    );
}
