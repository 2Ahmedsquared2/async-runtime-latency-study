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
    let (o, text) = run(rt, wl, "0.2", "0.2", Some(knobs));
    assert!(o.status.success(), "{rt}/{wl} {knobs}: {}", String::from_utf8_lossy(&o.stderr));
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
    ] {
        let v = record(rt, "timer1ms", knobs);
        assert_eq!(v["knobs"]["timer"], "timerfd", "{rt}: {v}");
        assert!(v["count"].as_u64().unwrap() > 0, "{rt}: {v}");
        assert!(v.get("p50").is_some(), "timer lateness missing: {v}");
        assert!(v.get("early_wakeups").is_some(), "{rt}: {v}");
    }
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
