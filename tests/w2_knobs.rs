//! W2 knobs: timerfd sleeps, a post-wake spinner, and tokio's driven position.
//! Each run is a fresh process of the harness binary, the same way `harness_knobs` does it.
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_async-runtime-latency")
}

fn run(rt: &str, wl: &str, warmup: &str, measure: &str, knobs: Option<&str>) -> (std::process::Output, String) {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Relaxed);
    let out = std::env::temp_dir().join(format!("w2-knobs-{}-{n}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let mut c = Command::new(bin());
    c.args([rt, wl, warmup, measure, out.to_str().unwrap()]);
    match knobs {
        Some(k) => {
            c.env("ARL_KNOBS", k);
        }
        None => {
            c.env_remove("ARL_KNOBS");
        }
    }
    let o = c.output().unwrap();
    let text = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    (o, text)
}

fn refuse(rt: &str, wl: &str, knobs: &str) -> String {
    let (o, text) = run(rt, wl, "0.02", "0.05", Some(knobs));
    assert_eq!(o.status.code(), Some(2), "{rt}/{wl} {knobs}: {}", String::from_utf8_lossy(&o.stderr));
    assert!(text.is_empty(), "a refused run must not write a record: {text}");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn record(rt: &str, wl: &str, knobs: &str) -> serde_json::Value {
    record_for(rt, wl, "0.2", "0.2", Some(knobs))
}

fn record_for(rt: &str, wl: &str, warmup: &str, measure: &str, knobs: Option<&str>) -> serde_json::Value {
    let (o, text) = run(rt, wl, warmup, measure, knobs);
    assert!(o.status.success(), "{rt}/{wl} {knobs:?}: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rt}/{wl}: {e}: {text}"))
}

#[test]
fn unknown_timer_value_is_refused() {
    for rt in ["tokio-knob", "smol"] {
        let knobs = if rt == "tokio-knob" {
            r#"{"flavor":"multi_thread","timer":"wheel"}"#
        } else {
            r#"{"timer":"wheel"}"#
        };
        let err = refuse(rt, "timer1ms", knobs);
        assert!(err.contains("timer") && err.contains("wheel"), "{rt}: {err}");
    }
}

#[test]
fn unknown_spinner_us_value_is_refused() {
    let err = refuse("smol", "wake", r#"{"spinner_us":"sometimes"}"#);
    assert!(err.contains("spinner_us"), "{err}");
    let err = refuse("tokio-knob", "wake", r#"{"flavor":"multi_thread","driven":true,"spinner_us":true}"#);
    assert!(err.contains("spinner_us"), "{err}");
}

#[test]
fn spinner_us_above_the_bound_is_refused() {
    for (rt, wl, k) in [
        ("monoio-knob", "timer1ms", r#"{"timer":"timerfd","spinner_us":18446744073709551614}"#),
        ("monoio-knob", "timer1ms", r#"{"timer":"timerfd","spinner_us":120000000}"#),
        ("glommio-knob", "timer1ms", r#"{"spinner_us":18446744073709551614}"#),
        ("smol", "timer1ms", r#"{"spinner_us":1000001}"#),
    ] {
        let err = refuse(rt, wl, k);
        assert!(err.contains("bound"), "{rt} {k}: {err}");
    }
}

#[test]
fn unknown_driven_value_is_refused() {
    let err = refuse("tokio-knob", "spawn", r#"{"flavor":"multi_thread","driven":"worker"}"#);
    assert!(err.contains("driven"), "{err}");
}

#[test]
fn timer_on_the_wrong_workload_or_runtime_is_refused() {
    let err = refuse("tokio-knob", "spawn", r#"{"flavor":"multi_thread","timer":"timerfd"}"#);
    assert!(err.contains("timer") && err.contains("timer1ms"), "{err}");
    let err = refuse("smol", "timer100us", r#"{"timer":"timerfd"}"#);
    assert!(err.contains("timer"), "{err}");
    let err = refuse("glommio-knob", "timer1ms", r#"{"timer":"timerfd"}"#);
    assert!(err.contains("timer") || err.contains("unsupported"), "{err}");
}

#[cfg(target_os = "linux")]
#[test]
fn timerfd_on_tokio_and_smol_timer1ms_writes_lateness() {
    for (rt, knobs) in [
        ("tokio-knob", r#"{"flavor":"multi_thread","timer":"timerfd"}"#),
        ("smol", r#"{"timer":"timerfd"}"#),
        ("monoio-knob", r#"{"timer":"timerfd"}"#),
    ] {
        let v = record(rt, "timer1ms", knobs);
        assert_eq!(v["knobs"]["timer"], "timerfd", "{rt}: {v}");
        assert!(v["count"].as_u64().unwrap() > 0, "{rt}: {v}");
        assert!(v.get("p50").is_some(), "timer lateness missing: {v}");
        assert!(v.get("early_wakeups").is_some(), "{rt}: {v}");
        // A wheel-timer run would not take these fields, and would not match the sample count.
        assert_eq!(v["timer_source"], "timerfd", "{rt}: {v}");
        assert_eq!(
            v["timerfd_reads"].as_u64(),
            v["count"].as_u64(),
            "{rt}: timerfd reads must equal the sample count: {v}"
        );
    }
}

#[test]
fn timerfd_is_armed_with_abstime() {
    let w2 = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/w2.rs")).unwrap();
    assert!(
        w2.contains("TFD_TIMER_ABSTIME"),
        "timerfd must be armed with TFD_TIMER_ABSTIME so the arming syscall sits outside measured lateness"
    );
    let adapters = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/adapters.rs")).unwrap();
    assert!(
        adapters.contains("timerfd_arm_deadline"),
        "monoio timerfd must arm through the ABSTIME helper"
    );
}

#[cfg(not(target_os = "linux"))]
#[test]
fn timerfd_off_linux_is_not_run() {
    for (rt, knobs) in [
        ("tokio-knob", r#"{"flavor":"multi_thread","timer":"timerfd"}"#),
        ("smol", r#"{"timer":"timerfd"}"#),
    ] {
        let (o, text) = run(rt, "timer1ms", "0.02", "0.05", Some(knobs));
        assert_eq!(o.status.code(), Some(3), "{rt}: {}", String::from_utf8_lossy(&o.stderr));
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("NOT RUN"), "{rt}: {err}");
        assert!(text.is_empty(), "NOT RUN must not write a record: {text}");
    }
}

#[test]
fn spinner_us_on_tokio_without_driven_is_refused() {
    let err = refuse(
        "tokio-knob",
        "wake",
        r#"{"flavor":"multi_thread","spinner_us":50}"#,
    );
    assert!(err.contains("spinner_us") && err.contains("driven"), "{err}");
    assert!(
        err.contains("block_on") && err.contains("park"),
        "refusal must say why block_on still parks: {err}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn spinner_us_50_on_smol_wake_raises_cpu_ms() {
    let base = record("smol", "wake", "{}");
    let spun = record("smol", "wake", r#"{"spinner_us":50}"#);
    assert_eq!(spun["knobs"]["spinner_us"], 50, "{spun}");
    let base_cpu = base["cpu_ms"].as_u64().expect("cpu_ms");
    let spun_cpu = spun["cpu_ms"].as_u64().expect("cpu_ms");
    assert!(
        spun_cpu > base_cpu,
        "spinner cpu_ms {spun_cpu} was not above spinner-free {base_cpu}"
    );
}

#[test]
fn tokio_record_names_block_on_and_worker_positions() {
    let v = record("tokio-knob", "spawn", r#"{"flavor":"multi_thread"}"#);
    assert_eq!(v["position"], "block_on", "{v}");
    let v = record("tokio-knob", "spawn", r#"{"flavor":"multi_thread","driven":true}"#);
    assert_eq!(v["position"], "worker", "{v}");
    assert_eq!(v["knobs"]["driven"], true, "{v}");
}

#[test]
fn smol_uneven_with_knobs_writes_censored_count() {
    let base = record_for("smol", "uneven", "0", "0.2", None);
    let knobs = record("smol", "uneven", "{}");
    assert!(base["censored_count"].is_u64(), "base smol uneven: {base}");
    assert!(
        knobs["censored_count"].as_u64().is_some(),
        "smol uneven with knobs must keep censored_count: {knobs}"
    );
    let mut base_keys: Vec<_> = base.as_object().unwrap().keys().cloned().collect();
    let mut knob_keys: Vec<_> = knobs.as_object().unwrap().keys().cloned().collect();
    knob_keys.retain(|k| k != "knobs");
    base_keys.sort();
    knob_keys.sort();
    assert_eq!(knob_keys, base_keys, "smol uneven with knobs must keep the same record keys as the base cell");
}

#[test]
fn workloads_read_elapsed_before_mark_wake() {
    let s = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/workloads.rs")).unwrap();
    assert!(
        !s.contains("mark_wake();\n        record_ns(&mut h, t.elapsed()")
            && !s.contains("mark_wake();\n        record_ns(&mut h, due.elapsed()"),
        "elapsed time must be read before mark_wake so the sample does not include the wake stamp"
    );
    let w2 = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/w2.rs")).unwrap();
    assert!(
        w2.contains("SPINNER_ON.load") || w2.contains("spinner_on.load"),
        "mark_wake must return after one relaxed load when no spinner is active"
    );
}

#[test]
fn monoio_spinner_on_wake_is_refused() {
    for k in [r#"{"spinner_us":50}"#, r#"{"spinner_us":"forever"}"#] {
        let err = refuse("monoio-knob", "wake", k);
        assert!(err.contains("spinner_us") && err.contains("park"), "{k}: {err}");
    }
}

#[test]
fn glommio_spinner_on_wake_is_refused() {
    for k in [r#"{"spinner_us":50}"#, r#"{"spinner_us":1000}"#, r#"{"spinner_us":"forever"}"#] {
        let err = refuse("glommio-knob", "wake", k);
        assert!(
            err.contains("spinner_us") && (err.contains("park") || err.contains("preempt")),
            "{k}: {err}"
        );
    }
}

#[test]
fn forever_spinner_on_monoio_and_glommio_is_refused() {
    for (rt, knobs) in [
        ("monoio-knob", r#"{"timer":"timerfd","spinner_us":"forever"}"#),
        ("glommio-knob", r#"{"spinner_us":"forever"}"#),
    ] {
        let err = refuse(rt, "timer1ms", knobs);
        assert!(
            err.contains("park") && err.contains("preemption") && err.contains("starves"),
            "{rt}: refusal must say a never-ending spinner starves park or preemption: {err}"
        );
    }
}

#[test]
fn tokio_timer_or_driven_without_flavor_is_refused() {
    let err = refuse("tokio-knob", "timer1ms", r#"{"timer":"timerfd"}"#);
    assert!(err.contains("flavor"), "timer without flavor: {err}");
    assert!(
        !err.contains("unknown flavor"),
        "missing flavor must be named, not reported as unknown flavor None: {err}"
    );
    let err = refuse("tokio-knob", "wake", r#"{"driven":true}"#);
    assert!(err.contains("flavor"), "driven without flavor: {err}");
    assert!(
        !err.contains("unknown flavor"),
        "missing flavor must be named, not reported as unknown flavor None: {err}"
    );
}

#[test]
fn spinner_past_the_timer_interval_is_refused_on_monoio_and_glommio() {
    for (rt, wl, k) in [
        ("glommio-knob", "timer100us", r#"{"spinner_us":1000}"#),
        ("glommio-knob", "timer1ms", r#"{"spinner_us":2000}"#),
        ("monoio-knob", "timer1ms", r#"{"timer":"timerfd","spinner_us":2000}"#),
        ("glommio-knob", "echo64", r#"{"spinner_us":50}"#),
        ("monoio-knob", "echo64", r#"{"spinner_us":50}"#),
        ("glommio-knob", "spawn", r#"{"spinner_us":50}"#),
    ] {
        let err = refuse(rt, wl, k);
        assert!(err.contains("spinner_us") && err.contains("spin window closes"), "{rt} {wl} {k}: {err}");
    }
}

#[test]
fn monoio_spinner_on_builtin_timer_is_refused() {
    for wl in ["timer1ms", "timer100us"] {
        let err = refuse("monoio-knob", wl, r#"{"spinner_us":50}"#);
        assert!(
            err.contains("spinner_us") && err.contains("timerfd"),
            "{wl}: refusal must say the builtin timer needs timerfd: {err}"
        );
        let err = refuse("monoio-knob", wl, r#"{"spinner_us":"forever"}"#);
        assert!(err.contains("timerfd"), "{wl} forever: {err}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn monoio_spinner_with_timerfd_on_timer1ms_runs() {
    let v = record("monoio-knob", "timer1ms", r#"{"timer":"timerfd","spinner_us":50}"#);
    assert!(v["count"].as_u64().unwrap() > 0, "{v}");
}

#[test]
fn tokio_spinner_without_one_worker_is_refused() {
    let err = refuse(
        "tokio-knob",
        "wake",
        r#"{"flavor":"multi_thread","driven":true,"spinner_us":50}"#,
    );
    assert!(
        err.contains("worker_threads") && err.contains("epoll_wait"),
        "refusal must say why one worker is required: {err}"
    );
    let err = refuse(
        "tokio-knob",
        "wake",
        r#"{"flavor":"multi_thread","driven":true,"worker_threads":2,"spinner_us":50}"#,
    );
    assert!(err.contains("worker_threads"), "{err}");
}

#[cfg(target_os = "linux")]
fn vcsw(v: &serde_json::Value) -> u64 {
    v["measured_thread_vcsw"]
        .as_u64()
        .unwrap_or_else(|| panic!("measured_thread_vcsw missing: {v}"))
}

#[cfg(target_os = "linux")]
fn n_samples(v: &serde_json::Value) -> u64 {
    v["count"]
        .as_u64()
        .unwrap_or_else(|| panic!("count missing: {v}"))
}

#[cfg(target_os = "linux")]
#[test]
fn spinner_cuts_parks() {
    // timer1ms parks about once per sample. A 1000 us spinner covers the 1 ms
    // sleep, so vcsw falls well below the spinner-free count. Diagnostic
    // art2-r2-1797660779-96856: smol 478 -> 1, glommio 472 -> 1, monoio-timerfd 480 -> 1.
    for (rt, base_knobs, spin_knobs) in [
        ("smol", "{}", r#"{"spinner_us":1000}"#),
        ("glommio-knob", "{}", r#"{"spinner_us":1000}"#),
        (
            "monoio-knob",
            r#"{"timer":"timerfd"}"#,
            r#"{"timer":"timerfd","spinner_us":1000}"#,
        ),
    ] {
        let base = record_for(rt, "timer1ms", "0.1", "0.3", Some(base_knobs));
        let spun = record_for(rt, "timer1ms", "0.1", "0.3", Some(spin_knobs));
        let b = vcsw(&base);
        let s = vcsw(&spun);
        assert!(b > 0, "{rt}: spinner-free timer1ms should park, vcsw={b}: {base}");
        assert!(
            s < b / 10,
            "{rt}: spinner_us=1000 vcsw {s} was not under a tenth of spinner-free {b}"
        );
    }
    // tokio driven with one worker: forever on wake, not timer1ms.
    // Diagnostic: vcsw 70734 -> 0.
    let base = record_for(
        "tokio-knob",
        "wake",
        "0.1",
        "0.3",
        Some(r#"{"flavor":"multi_thread","driven":true,"worker_threads":1}"#),
    );
    let spun = record_for(
        "tokio-knob",
        "wake",
        "0.1",
        "0.3",
        Some(r#"{"flavor":"multi_thread","driven":true,"worker_threads":1,"spinner_us":"forever"}"#),
    );
    let b = vcsw(&base);
    let s = vcsw(&spun);
    assert!(b > 0, "tokio-knob: spinner-free driven wake should park, vcsw={b}: {base}");
    assert!(
        s < b / 10,
        "tokio-knob: forever spinner vcsw {s} was not under a tenth of spinner-free {b}"
    );
    // compio is left out: its driver still waits until the next timer, so vcsw
    // stays high with a spinner (diagnostic timer1ms spinner_us=1000: vcsw 785).
}

#[cfg(target_os = "linux")]
#[test]
fn spinner_stops() {
    // On timer1ms, 50 us is shorter than the 1 ms sleep, so the thread still
    // parks every sample (vcsw about n). 1000 us covers the sleep, so parks go away.
    // Diagnostic: smol 50 us vcsw 483 n 483, 1000 us vcsw 1 n 500; glommio 475/475 and 1/499.
    for rt in ["smol", "glommio-knob"] {
        let short = record_for(rt, "timer1ms", "0.1", "0.3", Some(r#"{"spinner_us":50}"#));
        let long = record_for(rt, "timer1ms", "0.1", "0.3", Some(r#"{"spinner_us":1000}"#));
        let n_short = n_samples(&short);
        let v_short = vcsw(&short);
        assert!(
            v_short >= n_short / 2,
            "{rt}: spinner_us=50 vcsw {v_short} was under half of n {n_short}; the thread should still park every sample"
        );
        let n_long = n_samples(&long);
        let v_long = vcsw(&long);
        assert!(
            v_long < n_long / 10,
            "{rt}: spinner_us=1000 vcsw {v_long} was not under a tenth of n {n_long}"
        );
    }
}
