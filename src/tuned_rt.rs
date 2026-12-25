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
    let c = tuned_config::load(dir, runtime, use_case)?;
    refuse_worker_driven(&c)?;
    Ok(c)
}

/// `worker_driven` is applied only by the `tokio-knob` runtime. A frozen tuned config that sets it would be
/// accepted by `tokio_runtime` and then ignored, so it is refused here instead. `pin_core` too: `pin_mode` would record "none".
pub fn refuse_worker_driven(c: &TunedConfig) -> Result<(), String> {
    match ["worker_driven", "pin_core"].into_iter().find(|k| c.settings.contains_key(*k)) {
        Some(k) => Err(format!("{k} is applied only by tokio-knob, not by a frozen tuned config")),
        None => Ok(()),
    }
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
            "pin_core" if v.is_u64() => {}
            "cfg" if v.is_string() => {}
            // Applied by the caller through `block_on_driven`; read by `worker_driven`. Multi-thread only.
            "worker_driven" if v.is_boolean() && s.get("flavor").and_then(Value::as_str) == Some("multi_thread") => {}
            // W2: `driven` is the trials-line name for the same worker-driven position.
            "driven" if v == &Value::Bool(false) => {}
            "driven" if v == &Value::Bool(true) && s.get("flavor").and_then(Value::as_str) == Some("multi_thread") => {}
            "driven" if v.is_boolean() => return Err("driven=true needs flavor=multi_thread".into()),
            "driven" => return Err(format!("driven: expected a bool, got {v}")),
            // Applied by the caller on timer1ms; Linux timerfd instead of tokio::time::sleep.
            "timer" if v.is_string() => {}
            // Applied by the caller together with driven=true.
            "spinner_us" if v.is_u64() || v.as_str() == Some("forever") => {}
            "spinner_us" => return Err(format!("unsupported value spinner_us={v}")),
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
    if let Some(core) = s.get("pin_core").and_then(Value::as_u64) {
        let current = s.get("flavor").and_then(Value::as_str) == Some("current_thread");
        let force_fail = forced_pin_fail(if current { "block_on" } else { "worker" });
        let pin = move || !force_fail && core < libc::CPU_SETSIZE as u64 && core_affinity::set_for_current(core_affinity::CoreId { id: core as usize });
        if current {
            // The caller's thread: it calls `block_on`, and there everything runs.
            if !pin() { return Err(format!("could not pin the block_on thread to core {core}")); }
        } else {
            b.on_thread_start(move || if !pin() {
                eprintln!("knob refused: could not pin the worker to core {core}");
                std::process::exit(2);
            });
        }
    }
    b.enable_all().build().map_err(|e| e.to_string())
}

/// Whether the measuring future runs on a runtime worker (`"worker_driven": true`) instead of in
/// `block_on` on the calling thread, which is not a worker of a multi-thread runtime. Default false.
pub fn worker_driven(settings: &serde_json::Map<String, Value>) -> Result<bool, String> {
    match settings.get("worker_driven") {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(v) => Err(format!("worker_driven: expected a bool, got {v}")),
    }
}

static DRIVEN_THREAD: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Name of the thread the last worker-driven future started on, for the output record.
pub fn last_driven_thread() -> Option<String> {
    DRIVEN_THREAD.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Run `f` to completion. With `worker` false this is exactly `rt.block_on(f)`. With `worker` true,
/// `f` is spawned onto the runtime and awaited, so it runs on a worker thread: its own spawns then
/// go to the worker's local queue (other workers may still steal them), instead of every spawn
/// going through the remote (inject) queue and a cross-thread unpark. A panic in `f` is re-raised here.
pub fn block_on_driven<F>(rt: &tokio::runtime::Runtime, worker: bool, f: F) -> F::Output
where F: std::future::Future + Send + 'static, F::Output: Send + 'static {
    if !worker { return rt.block_on(f); }
    let joined = rt.block_on(async move {
        tokio::spawn(async move {
            *DRIVEN_THREAD.lock().unwrap_or_else(|e| e.into_inner()) = std::thread::current().name().map(str::to_owned);
            f.await
        }).await
    });
    match joined {
        Ok(v) => v,
        Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
        Err(e) => panic!("worker-driven task ended without a result: {e}"),
    }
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
