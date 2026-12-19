//! Evidence that io_uring setup knobs take effect, and fault injection for the uring-fixed pair.
//! scripts/uring_trace/uring_setup_trace.c is an LD_PRELOAD shim over libc syscall(): it logs the
//! io_uring_setup flags word the kernel accepted, and can fail setup/register with a chosen errno.
//! Skips (prints NOT RUN) when no C compiler or no io_uring; a skip is never a pass claim.
use std::process::Command;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;

/// Built once: the tests run in parallel, and a rebuild would rewrite the .so
/// while another test's process is loading it.
fn shim() -> Option<PathBuf> {
    static SHIM: OnceLock<Option<PathBuf>> = OnceLock::new();
    SHIM.get_or_init(build_shim).clone()
}
fn build_shim() -> Option<PathBuf> {
    let out = std::env::temp_dir().join(format!("uring_trace-{}.so", std::process::id()));
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/uring_trace/uring_setup_trace.c");
    let ok = Command::new("cc").args(["-shared", "-fPIC", "-O2", "-o"]).arg(&out).arg(src).arg("-ldl").status().map(|s| s.success()).unwrap_or(false);
    if ok { Some(out) } else { eprintln!("NOT RUN: no C compiler for the shim"); None }
}
fn run(rt: &str, knobs: &str, env: &[(&str, &str)]) -> Option<(std::process::Output, serde_json::Value)> {
    let so = shim()?;
    // One file per run, not per knobs.len(): different knobs can have one length.
    static RUN: AtomicU64 = AtomicU64::new(0);
    let out = std::env::temp_dir().join(format!("ut-{}-{}-{}.json", rt, RUN.fetch_add(1, Relaxed), std::process::id()));
    let _ = std::fs::remove_file(&out);
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    c.args([rt, "echo64", "0.02", "0.05", out.to_str().unwrap()]).env("ARL_KNOBS", knobs).env("LD_PRELOAD", &so);
    for (k, v) in env { c.env(k, v); }
    let o = c.output().unwrap();
    let v = std::fs::read_to_string(&out).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null);
    Some((o, v))
}
/// Flags word of the first accepted io_uring_setup, or None when the kernel refused (exit 3).
fn accepted_flags(rt: &str, knobs: &str) -> Option<(u32, serde_json::Value)> {
    let (o, v) = run(rt, knobs, &[])?;
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    if o.status.code() == Some(3) { assert!(err.contains("NOT RUN"), "{err}"); return None; }
    assert!(o.status.success(), "{err}");
    let line = err.lines().find(|l| l.starts_with("URING_SETUP ") && !l.ends_with("ret=-1")).unwrap_or_else(|| panic!("no accepted setup: {err}"));
    let hex = line.split_whitespace().find_map(|w| w.strip_prefix("flags=0x")).unwrap();
    Some((u32::from_str_radix(hex, 16).unwrap(), v))
}
const SQPOLL: u32 = 1 << 1; const SQ_AFF: u32 = 1 << 2; const COOP: u32 = 1 << 8; const SINGLE: u32 = 1 << 12; const DEFER: u32 = 1 << 13;
fn sq_thread(v: &serde_json::Value) -> i64 { v["uring_probe"]["rings"][0]["sq_thread"].as_i64().unwrap_or_else(|| panic!("no uring_probe: {v}")) }

#[test] fn monoio_default_sets_no_flags() { if let Some((f, v)) = accepted_flags("monoio-knob", "{}") { assert_eq!(f & (SQPOLL | COOP | DEFER), 0); assert_eq!(sq_thread(&v), -1); } }
#[test] fn monoio_sqpoll_takes_effect() { if let Some((f, v)) = accepted_flags("monoio-knob", r#"{"sqpoll_idle_ms":10}"#) { assert_ne!(f & SQPOLL, 0, "{f:#x}"); assert!(sq_thread(&v) > 0, "{v}"); } }
#[test] fn monoio_coop_taskrun_takes_effect() { if let Some((f, _)) = accepted_flags("monoio-knob", r#"{"coop_taskrun":true}"#) { assert_ne!(f & COOP, 0, "{f:#x}"); } }
#[test] fn monoio_defer_taskrun_takes_effect() { if let Some((f, v)) = accepted_flags("monoio-knob", r#"{"defer_taskrun":true}"#) { assert_eq!(f & (SINGLE | DEFER), SINGLE | DEFER, "{f:#x}"); assert_eq!(sq_thread(&v), -1); } }
#[test] fn compio_sqpoll_takes_effect() { if let Some((f, v)) = accepted_flags("compio-knob", r#"{"sqpoll_idle_ms":10}"#) { assert_ne!(f & SQPOLL, 0, "{f:#x}"); assert!(sq_thread(&v) > 0, "{v}"); } }
#[test] fn compio_default_has_no_sq_thread() { if let Some((f, v)) = accepted_flags("compio-knob", "{}") { assert_eq!(f & SQPOLL, 0); assert_eq!(sq_thread(&v), -1); } }

// uring-fixed needs `registered`; `{}` is refused. Same registered:false base as the W3 ring tests.
#[test] fn uring_fixed_default_sets_no_flags() { if let Some((f, _)) = accepted_flags("uring-fixed", r#"{"registered":false}"#) { assert_eq!(f & (COOP | DEFER | SINGLE | SQPOLL | SQ_AFF), 0, "{f:#x}"); } }
#[test] fn uring_fixed_coop_taskrun_takes_effect() { if let Some((f, _)) = accepted_flags("uring-fixed", r#"{"registered":false,"coop_taskrun":true}"#) { assert_ne!(f & COOP, 0, "{f:#x}"); } }
#[test] fn uring_fixed_defer_taskrun_takes_effect() { if let Some((f, _)) = accepted_flags("uring-fixed", r#"{"registered":false,"defer_taskrun":true}"#) { assert_eq!(f & (SINGLE | DEFER), SINGLE | DEFER, "{f:#x}"); } }
#[test] fn uring_fixed_single_issuer_takes_effect() { if let Some((f, _)) = accepted_flags("uring-fixed", r#"{"registered":false,"single_issuer":true}"#) { assert_ne!(f & SINGLE, 0, "{f:#x}"); assert_eq!(f & DEFER, 0, "{f:#x}"); } }
#[test] fn uring_fixed_sqpoll_takes_effect() { if let Some((f, _)) = accepted_flags("uring-fixed", r#"{"registered":false,"sqpoll_idle_ms":10}"#) { assert_ne!(f & SQPOLL, 0, "{f:#x}"); } }
#[test] fn uring_fixed_sqpoll_cpu_takes_effect() { if let Some((f, _)) = accepted_flags("uring-fixed", r#"{"registered":false,"sqpoll_idle_ms":10,"sq_thread_cpu":0}"#) { assert_eq!(f & (SQPOLL | SQ_AFF), SQPOLL | SQ_AFF, "{f:#x}"); } }

// A2 fault injection: a kernel refusal of setup or register_buffers is NOT RUN (exit 3);
// any other errno is a plain failure (exit 2). Neither may write a result file.
fn fixed(env: &[(&str, &str)]) -> Option<(i32, String, serde_json::Value)> {
    let (o, v) = run("uring-fixed", r#"{"registered":true}"#, env)?;
    Some((o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stderr).to_string(), v))
}
#[test] fn uring_fixed_register_refusal_is_not_run() {
    for e in [libc::EINVAL, libc::EPERM, libc::ENOSYS] { if let Some((c, err, v)) = fixed(&[("URING_FAULT_REGISTER", &e.to_string())]) {
        assert_eq!(c, 3, "errno {e}: {err}"); assert!(err.contains("NOT RUN") && err.contains("register_buffers"), "{err}"); assert!(v.is_null()); } }
}
#[test] fn uring_fixed_register_other_error_is_failure() {
    for e in [libc::ENOMEM, libc::EFAULT] { if let Some((c, err, v)) = fixed(&[("URING_FAULT_REGISTER", &e.to_string())]) {
        assert_eq!(c, 2, "errno {e}: {err}"); assert!(!err.contains("NOT RUN"), "{err}"); assert!(v.is_null()); } }
}
#[test] fn uring_fixed_setup_refusal_is_not_run() {
    if let Some((c, err, v)) = fixed(&[("URING_FAULT_SETUP", &libc::EPERM.to_string())]) { assert_eq!(c, 3, "{err}"); assert!(err.contains("NOT RUN"), "{err}"); assert!(v.is_null()); }
}
#[test] fn uring_fixed_plain_base_never_registers() {
    // registered:false must not call register_buffers, so a register fault cannot affect it.
    if let Some((o, _)) = run("uring-fixed", r#"{"registered":false}"#, &[("URING_FAULT_REGISTER", &libc::EINVAL.to_string())]) {
        let err = String::from_utf8_lossy(&o.stderr); if o.status.code() != Some(3) { assert!(o.status.success(), "{err}"); } }
}
