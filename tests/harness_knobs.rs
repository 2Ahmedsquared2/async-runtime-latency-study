//! Harness switches: timer slack, linked allocator, and measured-section CPU time.
//! New record fields are appended after the existing JSON so older parsers keep their prefix.
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_async-runtime-latency")
}

fn run(
    runtime: &str,
    warmup_s: &str,
    measure_s: &str,
    env: &[(&str, &str)],
) -> (std::process::Output, String) {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("w1-knobs-{}-{n}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let mut c = Command::new(bin());
    c.args([runtime, "spawn", warmup_s, measure_s, out.to_str().unwrap()]);
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().unwrap();
    let text = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    (o, text)
}

fn trial(env: &[(&str, &str)]) -> (std::process::Output, String) {
    run("tokio-ct", "0.02", "0.05", env)
}

/// `text` is the existing object plus `new_keys` appended, in that order.
fn assert_appended(text: &str, new_keys: &[&str]) {
    let v: serde_json::Value = serde_json::from_str(text).unwrap();
    let mut old = v.as_object().unwrap().clone();
    for k in new_keys {
        assert!(old.remove(*k).is_some(), "missing {k} in {text}");
    }
    let base = serde_json::to_string(&serde_json::Value::Object(old)).unwrap();
    let prefix = &base[..base.len() - 1];
    assert!(
        text.starts_with(prefix),
        "existing fields changed\nprefix={prefix}\ntext={text}"
    );
    let mut rest = &text[prefix.len()..];
    for k in new_keys {
        let needle = format!(",\"{k}\":");
        let i = rest
            .find(&needle)
            .unwrap_or_else(|| panic!("{k} not appended in order in {rest}"));
        rest = &rest[i + needle.len()..];
    }
    assert!(rest.ends_with('}'));
}

#[test]
fn timerslack_refuses_a_non_integer() {
    for bad in ["nope", "1.5", "", "-1", "1ns", " 12", "12 "] {
        let err = async_runtime_latency::parse_timerslack_ns(bad).unwrap_err();
        assert!(
            err.contains("ARL_TIMERSLACK_NS") && err.contains("not an integer"),
            "{bad}: {err}"
        );
    }
    assert_eq!(
        async_runtime_latency::parse_timerslack_ns("50000").unwrap(),
        50_000
    );
}

#[test]
fn timerslack_refuses_zero() {
    let err = "ARL_TIMERSLACK_NS: 0 resets the thread to its default slack";
    assert_eq!(async_runtime_latency::parse_timerslack_ns("0").unwrap_err(), err);
    // "00" is the integer 0, so it resets slack the same way.
    assert_eq!(async_runtime_latency::parse_timerslack_ns("00").unwrap_err(), err);
    let (o, text) = trial(&[("ARL_TIMERSLACK_NS", "0")]);
    assert!(!o.status.success());
    assert_ne!(o.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(stderr.contains(err), "{stderr}");
    assert!(text.is_empty(), "a refused run must not write a record");
}

#[test]
fn timerslack_refuses_values_above_i32_max() {
    assert_eq!(
        async_runtime_latency::parse_timerslack_ns(&i32::MAX.to_string()).unwrap(),
        i32::MAX as u64
    );
    let over = (i32::MAX as u64) + 1;
    let over_s = over.to_string();
    let err = format!("ARL_TIMERSLACK_NS: {over} exceeds i32::MAX; glibc prctl returns an int");
    assert_eq!(
        async_runtime_latency::parse_timerslack_ns(&over_s).unwrap_err(),
        err
    );
    let huge = async_runtime_latency::parse_timerslack_ns(&u64::MAX.to_string()).unwrap_err();
    assert!(huge.contains("exceeds i32::MAX"), "{huge}");
    let (o, text) = trial(&[("ARL_TIMERSLACK_NS", &over_s)]);
    assert!(!o.status.success());
    assert_ne!(o.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(stderr.contains(&err), "{stderr}");
    assert!(text.is_empty(), "a refused run must not write a record");
}

#[test]
fn timerslack_non_integer_exits_nonzero() {
    let (o, text) = trial(&[("ARL_TIMERSLACK_NS", "nope")]);
    assert!(!o.status.success());
    assert_ne!(o.status.code(), Some(0));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("ARL_TIMERSLACK_NS") && err.contains("not an integer"),
        "{err}"
    );
    assert!(text.is_empty(), "a refused run must not write a record");
}

#[cfg(target_os = "linux")]
#[test]
fn timerslack_is_read_back_on_linux() {
    let prev = async_runtime_latency::apply_timerslack(None).unwrap();
    let got = async_runtime_latency::apply_timerslack(Some("12345")).unwrap();
    assert_eq!(
        got,
        Some(12345),
        "PR_GET_TIMERSLACK should return the value just set"
    );
    if let Some(p) = prev {
        async_runtime_latency::apply_timerslack(Some(&p.to_string())).unwrap();
    }
    let (o, text) = trial(&[("ARL_TIMERSLACK_NS", "12345")]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["timerslack_ns"].as_u64(), Some(12345));
    assert_appended(&text, &["timerslack_ns", "allocator", "cpu_ms", "measured_thread_vcsw"]);
}

#[cfg(not(target_os = "linux"))]
#[test]
fn timerslack_is_ignored_off_linux() {
    assert_eq!(async_runtime_latency::apply_timerslack(None).unwrap(), None);
    assert_eq!(
        async_runtime_latency::apply_timerslack(Some("12345")).unwrap(),
        None
    );
    let (o, text) = trial(&[("ARL_TIMERSLACK_NS", "12345")]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("warning") && err.contains("ARL_TIMERSLACK_NS"),
        "{err}"
    );
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v["timerslack_ns"].is_null(), "{v}");
    assert_appended(&text, &["timerslack_ns", "allocator", "cpu_ms", "measured_thread_vcsw"]);
}

#[test]
fn record_carries_timerslack_ns_after_existing_fields() {
    let (o, text) = trial(&[]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    #[cfg(not(target_os = "linux"))]
    assert!(
        !String::from_utf8_lossy(&o.stderr).contains("warning"),
        "unset slack must not warn"
    );
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v.get("timerslack_ns").is_some(), "{text}");
    assert_appended(&text, &["timerslack_ns", "allocator", "cpu_ms", "measured_thread_vcsw"]);
}

#[test]
fn record_names_the_linked_allocator() {
    let name = async_runtime_latency::tuned_rt::linked_allocator();
    assert_eq!(name, if cfg!(feature = "mimalloc") { "mimalloc" } else { "system" });
    let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    assert!(manifest.contains("optional = true"), "mimalloc stays an optional dependency");
    assert!(manifest.contains("mimalloc = [\"dep:mimalloc\"]"));
    assert!(!manifest.lines().any(|l| l.trim_start().starts_with("default")));
    let (o, text) = trial(&[]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["allocator"].as_str(), Some(name));
    assert_appended(&text, &["timerslack_ns", "allocator", "cpu_ms", "measured_thread_vcsw"]);
}

#[test]
fn cpu_ms_is_user_plus_sys() {
    assert_eq!(async_runtime_latency::cpu_ms_between(1_000_000, 1_500_000), 500);
    assert_eq!(async_runtime_latency::cpu_ms_between(0, 1_999), 1);
    assert_eq!(async_runtime_latency::cpu_ms_between(2_000, 1_000), 0);
    let before = async_runtime_latency::proc_cpu_us();
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_millis(40) {
        std::hint::spin_loop();
    }
    let ms = async_runtime_latency::cpu_ms_between(before, async_runtime_latency::proc_cpu_us());
    assert!(ms >= 1, "spin used {ms} ms of user+sys CPU");
}

#[test]
fn record_carries_cpu_ms_for_the_measured_section() {
    let (o, text) = trial(&[]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let cpu = v["cpu_ms"].as_u64().unwrap_or_else(|| panic!("cpu_ms missing: {text}"));
    assert!(v["allocator"].is_string(), "{text}");
    assert!(v.get("timerslack_ns").is_some(), "{text}");
    assert_appended(&text, &["timerslack_ns", "allocator", "cpu_ms", "measured_thread_vcsw"]);
    // spawn's measured loop is busy; 50 ms of it is more than 1 ms of CPU.
    assert!(cpu >= 1, "cpu_ms {cpu} for a 50 ms spawn measure");
}

#[test]
fn cpu_ms_excludes_warmup_on_busy_paths() {
    // 0.5 s warmup and 0.05 s measure. A busy loop that also counts warmup is about 550 ms.
    for rt in ["busypoll", "tokio-ct"] {
        let (o, text) = run(rt, "0.5", "0.05", &[]);
        assert!(o.status.success(), "{rt}: {}", String::from_utf8_lossy(&o.stderr));
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let cpu = v["cpu_ms"].as_u64().unwrap_or_else(|| panic!("{rt}: cpu_ms missing: {text}"));
        assert!(cpu >= 1, "{rt}: cpu_ms {cpu} was not set for a 50 ms measure");
        assert!(cpu < 300, "{rt}: cpu_ms {cpu} includes the 500 ms warmup");
    }
}

#[test]
fn busypoll_appends_timerslack_and_cpu_ms() {
    let (o, text) = run("busypoll", "0.02", "0.05", &[]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        v["allocator"].as_str(),
        Some(async_runtime_latency::tuned_rt::linked_allocator())
    );
    assert_eq!(
        text.matches("\"allocator\"").count(),
        1,
        "allocator is already in the adapter meta and must not be written twice: {text}"
    );
    assert_appended(&text, &["timerslack_ns", "cpu_ms", "measured_thread_vcsw"]);
}
