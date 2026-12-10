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
        Some("current_thread" | "current_thread_per_core") => tokio::runtime::Builder::new_current_thread(),
        f => return Err(format!("unknown flavor {f:?}")),
    };
    for (k, v) in s {
        match k.as_str() {
            "flavor" | "pinned" | "pinned_cores" | "runtimes" | "so_reuseport" | "cfg" => {}
            "worker_threads" => { b.worker_threads(num(v, n, k)?); }
            "event_interval" => { b.event_interval(num(v, n, k)? as u32); }
            "global_queue_interval" => { b.global_queue_interval(num(v, n, k)? as u32); }
            "max_blocking_threads" => { b.max_blocking_threads(num(v, n, k)?); }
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
    b.enable_all().build().map_err(|e| e.to_string())
}
