//! A known tokio setting with a value of the wrong type is refused. Dropping it would run the
//! baseline and record the setting as if it had been applied.
use async_runtime_latency::{tuned_config::TunedConfig, tuned_rt::tokio_runtime};
use serde_json::{json, Value};

fn build(key: &str, v: Value) -> Result<tokio::runtime::Runtime, String> {
    let mut settings = json!({ "flavor": "multi_thread" });
    settings[key] = v;
    let c: TunedConfig = serde_json::from_value(json!({ "runtime": "tokio", "use_case": "knob", "tier": "knob",
        "allocator": "system", "settings": settings, "rationale": "" })).unwrap();
    tokio_runtime(&c, 2)
}

#[test]
fn wrong_typed_values_are_refused() {
    for (k, v) in [("pinned", json!("true")), ("pinned", json!(1)), ("pinned_cores", json!("1")), ("pinned_cores", json!(true)),
        ("cfg", json!(true)), ("nodelay", json!("false")), ("worker_threads", json!("2")), ("flavor", json!(1))] {
        assert!(build(k, v.clone()).is_err(), "{k}={v} was accepted");
    }
}

#[test]
fn right_typed_values_are_accepted() {
    for (k, v) in [("pinned", json!(false)), ("pinned_cores", json!(1)), ("cfg", json!("tokio_unstable")), ("nodelay", json!(false)),
        ("worker_threads", json!("N"))] {
        assert!(build(k, v.clone()).is_ok(), "{k}={v}: {:?}", build(k, v.clone()).err());
    }
}
