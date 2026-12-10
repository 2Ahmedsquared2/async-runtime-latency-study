use async_runtime_latency::tuned_rt;
use std::path::Path;

fn dirs() -> (std::path::PathBuf, std::path::PathBuf) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    (root.join("configs/FROZEN.lock"), root.join("configs/tuned"))
}

#[test]
fn frozen_tokio_u1_builds_and_runs() {
    let (lock, dir) = dirs();
    let c = tuned_rt::load_frozen(&lock, &dir, "tokio", "u1").unwrap();
    let rt = tuned_rt::tokio_runtime(&c, 2).unwrap();
    assert_eq!(rt.block_on(async { 7 }), 7);
}

#[test]
fn frozen_tokio_u6_multi_thread_builds() {
    let (lock, dir) = dirs();
    let c = tuned_rt::load_frozen(&lock, &dir, "tokio", "u6").unwrap();
    let rt = tuned_rt::tokio_runtime(&c, 2).unwrap();
    assert_eq!(rt.block_on(async { tokio::spawn(async { 3 }).await.unwrap() }), 3);
}

#[test]
fn unfrozen_config_is_refused() {
    let tmp = std::env::temp_dir().join(format!("tunedrt-{}", std::process::id()));
    std::fs::create_dir_all(tmp.join("tokio")).unwrap();
    let (lock, dir) = dirs();
    let mut s = std::fs::read_to_string(dir.join("tokio/u1.json")).unwrap();
    s.push(' ');
    std::fs::write(tmp.join("tokio/u1.json"), s).unwrap();
    assert!(tuned_rt::load_frozen(&lock, &tmp, "tokio", "u1").is_err());
}

#[test]
fn unstable_setting_refused_without_cfg() {
    let (lock, dir) = dirs();
    let c = tuned_rt::load_frozen(&lock, &dir, "tokio", "u3").unwrap();
    let r = tuned_rt::tokio_runtime(&c, 2);
    if cfg!(tokio_unstable) { assert!(r.is_ok()) } else { assert!(r.is_err()) }
}

#[test]
fn check_allocator_refuses_a_mismatch() {
    let mut c: async_runtime_latency::tuned_config::TunedConfig = serde_json::from_value(serde_json::json!({"runtime":"tokio","use_case":"u1","tier":"tuned","allocator":"x","settings":{},"rationale":""})).unwrap();
    c.allocator = "jemalloc".into();
    assert!(async_runtime_latency::tuned_rt::check_allocator(&c).is_err());
    c.allocator = async_runtime_latency::tuned_rt::linked_allocator().into();
    assert!(async_runtime_latency::tuned_rt::check_allocator(&c).is_ok());
}
