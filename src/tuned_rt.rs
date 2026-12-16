//! Step 2: build a runtime from a frozen tier-2 config. A config whose
//! SHA-256 is not in `configs/FROZEN.lock` is refused (spec B1). Settings
//! that need `--cfg tokio_unstable` are refused in a normal build rather
//! than silently dropped. Thread pinning (`pinned`, `pinned_cores`) and
//! per-core replication (`current_thread_per_core`) are applied by the caller.
use crate::{freeze, tuned_config::{self, TunedConfig}};
use serde_json::Value;
use std::path::Path;

pub fn load_frozen(lock: &Path, dir: &Path, runtime: &str, use_case: &str) -> Result<TunedConfig, String> {
    freeze::verify(lock, dir, &format!("{runtime}/{use_case}.json"))?;
    tuned_config::load(dir, runtime, use_case)
}

fn num(v: &Value, n: usize, k: &str) -> Result<usize, String> {
    match v {
        Value::String(s) if s == "N" => Ok(n),
        Value::Number(x) => x.as_u64().map(|x| x as usize).ok_or(format!("{k}: bad number")),
        _ => Err(format!("{k}: expected number or \"N\"")),
    }
}

/// `n` = cores available to the cell (resolves `"N"`).
pub fn tokio_runtime(c: &TunedConfig, n: usize) -> Result<tokio::runtime::Runtime, String> {
    if c.runtime != "tokio" { return Err(format!("not a tokio config: {}", c.runtime)); }
    let s = &c.settings;
    let mut b = match s.get("flavor").and_then(Value::as_str) {
        Some("multi_thread") => tokio::runtime::Builder::new_multi_thread(),
        Some("current_thread_per_core") => return Err("current_thread_per_core (one runtime per core) is not applied by this harness yet".into()),
        Some("current_thread") => tokio::runtime::Builder::new_current_thread(),
        f => return Err(format!("unknown flavor {f:?}")),
    };
    for (k, v) in s {
        match k.as_str() {
            "flavor" => {} // read above
            // Applied by the caller or below; a wrong type falls to the error, it would be read as "not set".
            "pinned" if v.is_boolean() => {}
            "pinned_cores" if v.is_u64() => {}
            "cfg" if v.is_string() => {}
            "nodelay" if v.is_boolean() => {} // applied by the echo workload (workloads::NODELAY)
            "runtimes" | "so_reuseport" => return Err(format!("{k} (one runtime per core) is not applied by this harness yet")),
            "worker_threads" => { b.worker_threads(num(v, n, k)?); }
            "event_interval" => { b.event_interval(num(v, n, k)? as u32); }
            "global_queue_interval" => { b.global_queue_interval(num(v, n, k)? as u32); }
            "max_blocking_threads" => { b.max_blocking_threads(num(v, n, k)?); }
            "thread_keep_alive_ms" => { b.thread_keep_alive(std::time::Duration::from_millis(num(v, n, k)? as u64)); }
            "lifo_slot" if v == &Value::Bool(true) => {} // tokio default
            "disable_lifo_slot" if v == &Value::Bool(true) => {
                #[cfg(tokio_unstable)]
                { b.disable_lifo_slot(); }
                #[cfg(not(tokio_unstable))]
                return Err("disable_lifo_slot needs RUSTFLAGS=--cfg tokio_unstable".into());
            }
            _ => return Err(format!("unsupported tokio setting {k}={v}")),
        }
    }
    if s.get("pinned") == Some(&Value::Bool(true)) {
        // one worker per core, round robin over the cores this process may use
        let ids = core_affinity::get_core_ids().unwrap_or_default();
        if ids.is_empty() { return Err("pinned=true but no core ids are available".into()); }
        let force_fail = forced_pin_fail("worker");
        let next = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        b.on_thread_start(move || {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if force_fail || !core_affinity::set_for_current(ids[i % ids.len()]) {
                eprintln!("tuned config refused: could not pin worker {i}");
                std::process::exit(2);
            }
        });
    }
    b.enable_all().build().map_err(|e| e.to_string())
}

/// How the config pins threads, for the output record. For `pinned_cores: 1`
/// (current_thread) the caller pins the thread that calls `block_on`.
pub fn pin_mode(c: &TunedConfig) -> &'static str {
    let s = &c.settings;
    if s.get("pinned") == Some(&Value::Bool(true)) { "per_worker_round_robin" }
    else if s.get("pinned_cores").is_some() { "block_on_thread" }
    else { "none" }
}

/// Allocator this binary links: "mimalloc" with the `mimalloc` feature, else "system".
pub fn linked_allocator() -> &'static str {
    if cfg!(feature = "mimalloc") { "mimalloc" } else { "system" }
}

/// Refuse a config whose allocator differs from the one this binary links.
pub fn check_allocator(c: &TunedConfig) -> Result<(), String> {
    let have = linked_allocator();
    if c.allocator == have { Ok(()) } else {
        Err(format!("config requests allocator {} but this binary links {have}; build with --features {}", c.allocator, c.allocator))
    }
}

/// Test hook: `ARL_FORCE_PIN_FAIL=worker|block_on` makes that pin attempt fail,
/// so the refusal path can be tested on machines where pinning always works.
pub fn forced_pin_fail(which: &str) -> bool {
    std::env::var("ARL_FORCE_PIN_FAIL").map(|v| v == which).unwrap_or(false)
}
