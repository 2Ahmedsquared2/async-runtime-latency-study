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

fn knob_cfg(settings: serde_json::Value) -> async_runtime_latency::tuned_config::TunedConfig {
    serde_json::from_value(serde_json::json!({"runtime":"tokio","use_case":"knob","tier":"knob",
        "allocator": tuned_rt::linked_allocator(), "settings": settings, "rationale": ""})).unwrap()
}

fn thread_name() -> String { std::thread::current().name().unwrap_or("").to_string() }

#[test]
fn worker_driven_runs_the_future_on_a_runtime_worker() {
    let c = knob_cfg(serde_json::json!({"flavor":"multi_thread","worker_threads":2,"worker_driven":true}));
    let rt = tuned_rt::tokio_runtime(&c, 2).unwrap();
    assert!(tuned_rt::worker_driven(&c.settings).unwrap());
    let caller = std::thread::current().id();
    let (name, id, in_runtime) = tuned_rt::block_on_driven(&rt, true, async {
        (thread_name(), std::thread::current().id(), tokio::runtime::Handle::try_current().is_ok())
    });
    // The test thread's own name contains "worker", so the name alone proves nothing: also a different thread.
    // tokio 1.54 names its workers "tokio-rt-worker" (older ones "tokio-runtime-worker").
    assert!(name.starts_with("tokio-rt-worker") || name.starts_with("tokio-runtime-worker"), "ran on {name:?}");
    assert_ne!(id, caller, "ran on the calling thread");
    assert!(in_runtime);
    assert_eq!(tuned_rt::last_driven_thread().unwrap(), name);
}

#[test]
fn the_calling_thread_is_not_a_runtime_worker() {
    // Guards the test above: block_on without a spawn runs on the caller, which is not a tokio worker.
    let c = knob_cfg(serde_json::json!({"flavor":"multi_thread","worker_threads":2}));
    let rt = tuned_rt::tokio_runtime(&c, 2).unwrap();
    let name = tuned_rt::block_on_driven(&rt, false, async { thread_name() });
    assert!(!name.starts_with("tokio-rt-worker") && !name.starts_with("tokio-runtime-worker"), "{name:?}");
}

#[test]
fn a_frozen_tuned_config_with_worker_driven_is_refused() {
    let c = knob_cfg(serde_json::json!({"flavor":"multi_thread","worker_driven":true}));
    assert!(tuned_rt::refuse_worker_driven(&c).unwrap_err().contains("worker_driven"));
    let c = knob_cfg(serde_json::json!({"flavor":"current_thread","pin_core":0}));
    assert!(tuned_rt::refuse_worker_driven(&c).unwrap_err().contains("pin_core"));
    let c = knob_cfg(serde_json::json!({"flavor":"multi_thread"}));
    assert!(tuned_rt::refuse_worker_driven(&c).is_ok());
}

#[test]
fn load_frozen_refuses_a_frozen_config_that_sets_worker_driven() {
    // A config that IS in the lock, so only the worker_driven refusal can make load_frozen fail.
    let tmp = std::env::temp_dir().join(format!("tunedrt-wd-{}", std::process::id()));
    std::fs::create_dir_all(tmp.join("tokio")).unwrap();
    let (_, dir) = dirs();
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("tokio/u6.json")).unwrap()).unwrap();
    v["settings"]["worker_driven"] = serde_json::json!(true);
    std::fs::write(tmp.join("tokio/u6.json"), serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let lock = tmp.join("FROZEN.lock");
    std::fs::write(&lock, async_runtime_latency::freeze::lock_line(&tmp, "tokio/u6.json").unwrap()).unwrap();
    // The same file with the key removed loads, so the failure below is the key and nothing else.
    v["settings"].as_object_mut().unwrap().remove("worker_driven");
    std::fs::create_dir_all(tmp.join("ok/tokio")).unwrap();
    std::fs::write(tmp.join("ok/tokio/u6.json"), serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let ok_lock = tmp.join("ok.lock");
    std::fs::write(&ok_lock, async_runtime_latency::freeze::lock_line(&tmp.join("ok"), "tokio/u6.json").unwrap()).unwrap();
    assert!(tuned_rt::load_frozen(&ok_lock, &tmp.join("ok"), "tokio", "u6").is_ok());
    let e = tuned_rt::load_frozen(&lock, &tmp, "tokio", "u6").unwrap_err();
    assert!(e.contains("worker_driven"), "{e}");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn not_worker_driven_stays_on_the_calling_thread() {
    let c = knob_cfg(serde_json::json!({"flavor":"multi_thread","worker_threads":2}));
    let rt = tuned_rt::tokio_runtime(&c, 2).unwrap();
    assert!(!tuned_rt::worker_driven(&c.settings).unwrap());
    let here = thread_name();
    assert_eq!(tuned_rt::block_on_driven(&rt, false, async { thread_name() }), here);
}

#[test]
fn a_spawn_from_the_driven_future_is_worker_local() {
    // With one worker the child can only run on the worker the parent is on; no hop to the caller thread exists.
    let c = knob_cfg(serde_json::json!({"flavor":"multi_thread","worker_threads":1,"worker_driven":true}));
    let rt = tuned_rt::tokio_runtime(&c, 1).unwrap();
    let (a, b) = tuned_rt::block_on_driven(&rt, true, async { (thread_name(), tokio::spawn(async { thread_name() }).await.unwrap()) });
    assert_eq!(a, b);
}

#[test]
fn worker_driven_needs_multi_thread_and_a_bool() {
    assert!(!tuned_rt::worker_driven(&knob_cfg(serde_json::json!({"flavor":"multi_thread"})).settings).unwrap());
    assert!(tuned_rt::worker_driven(&knob_cfg(serde_json::json!({"flavor":"multi_thread","worker_driven":"yes"})).settings).is_err());
    let c = knob_cfg(serde_json::json!({"flavor":"current_thread","worker_driven":true}));
    assert!(tuned_rt::tokio_runtime(&c, 1).is_err());
}

#[test]
fn a_panic_in_the_driven_future_reaches_the_caller() {
    let c = knob_cfg(serde_json::json!({"flavor":"multi_thread","worker_threads":1,"worker_driven":true}));
    let rt = tuned_rt::tokio_runtime(&c, 1).unwrap();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tuned_rt::block_on_driven(&rt, true, async { panic!("boom") })));
    assert!(r.is_err());
}
