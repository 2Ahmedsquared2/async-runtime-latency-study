//! Library pieces for the async runtime latency harness: replay pacing, a local
//! fake exchange, and additional workloads.

pub mod x_wake;
pub mod adapters;
pub mod analysis;
pub mod awake;
pub mod fakex;
pub mod floor;
pub mod freeze;
pub mod hl;
pub mod loadgen;
pub mod mini;
#[cfg(feature = "mini-knob")]
pub mod mini_knob;
pub mod placement;
pub mod replay;
#[cfg(feature = "rt2")]
pub mod rt2;
pub mod t2o;
pub mod tpc;
pub mod tput;
pub mod tuned_config;
pub mod tuned_rt;
pub mod uring_fixed;
pub mod w2;
pub mod workloads;

/// Compiles the Rust blocks of the guide, and runs those that are not `no_run`:
/// `cargo test --doc --features rt2-full`.
#[cfg(all(doctest, feature = "rt2-full"))]
#[doc = include_str!("../docs/rt2-guide.md")]
mod rt2_guide {}

use hdrhistogram::Histogram;
use serde::Serialize;

#[derive(Serialize)]
pub struct Out { pub runtime: String, pub workload: String, pub unit: &'static str, pub count: u64,
    pub mean: f64, pub p50: u64, pub p90: u64, pub p99: u64, pub p999: u64, pub p9999: u64, pub max: u64,
    /// Samples at the top value: 60 s or longer, recorded as 60 s.
    pub capped_count: u64,
    pub hist_base64_v2: String }

pub fn summarize(runtime: &str, workload: &str, h: &Histogram<u64>) -> Out {
    use hdrhistogram::serialization::Serializer as _;
    let mut buf = Vec::new();
    hdrhistogram::serialization::V2Serializer::new().serialize(h, &mut buf).unwrap();
    Out { runtime: runtime.into(), workload: workload.into(), unit: "ns", count: h.len(), mean: h.mean(),
        p50: h.value_at_quantile(0.5), p90: h.value_at_quantile(0.9), p99: h.value_at_quantile(0.99),
        p999: h.value_at_quantile(0.999), p9999: h.value_at_quantile(0.9999), max: h.max(),
        capped_count: h.count_at(workloads::TOP_NS), hist_base64_v2: base64(&buf) }
}

pub fn base64(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in d.chunks(3) { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { if i <= c.len() { s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char) } else { s.push('=') } } }
    s
}

/// Summary for `uneven`: percentiles cover completed probes only; censored
/// (due but unsent at the deadline) probes are counted and bounded separately.
#[derive(Serialize)]
pub struct UnevenOut { #[serde(flatten)] pub measured: Out, pub censored_count: u64, pub censored_min_lower_bound_ns: u64,
    pub censored_max_lower_bound_ns: u64 }

pub fn summarize_uneven(runtime: &str, workload: &str, u: &workloads::Uneven) -> UnevenOut {
    let e = u.censored.is_empty();
    UnevenOut { measured: summarize(runtime, workload, &u.measured), censored_count: u.censored.len(),
        censored_min_lower_bound_ns: if e { 0 } else { u.censored.min() }, censored_max_lower_bound_ns: if e { 0 } else { u.censored.max() } }
}

/// Serialize `record` and append `fields` that are not already keys, in the given order.
/// Keys already in `record` stay where `serde_json` put them.
pub fn append_record_fields(record: &serde_json::Value, fields: &[(&str, serde_json::Value)]) -> String {
    let mut s = serde_json::to_string(record).unwrap();
    if !s.ends_with('}') { return s; }
    s.pop();
    let mut bare = s.ends_with('{');
    for (k, v) in fields {
        if record.get(*k).is_some() { continue; }
        if !bare { s.push(','); }
        bare = false;
        s.push_str(&serde_json::to_string(k).unwrap());
        s.push(':');
        s.push_str(&serde_json::to_string(v).unwrap());
    }
    s.push('}');
    s
}

/// `ARL_TIMERSLACK_NS` as nanoseconds, from 1 through `i32::MAX`.
///
/// Zero is refused: `PR_SET_TIMERSLACK` with 0 resets the thread to its default slack.
/// Values above `i32::MAX` are refused: glibc's `prctl` returns an `int`, so the
/// read-back could not report them.
pub fn parse_timerslack_ns(raw: &str) -> Result<u64, String> {
    let ns = raw.parse::<u64>().map_err(|_| format!("ARL_TIMERSLACK_NS: not an integer: {raw}"))?;
    if ns == 0 {
        return Err("ARL_TIMERSLACK_NS: 0 resets the thread to its default slack".into());
    }
    if ns > i32::MAX as u64 {
        return Err(format!("ARL_TIMERSLACK_NS: {ns} exceeds i32::MAX; glibc prctl returns an int"));
    }
    Ok(ns)
}

/// Apply timer slack before any runtime thread is created.
///
/// `None` means the variable is unset: Linux reports the current slack and does not
/// change it. A set value calls `prctl(PR_SET_TIMERSLACK)`; the returned value is what
/// `PR_GET_TIMERSLACK` reads back. Other systems leave the process alone, print a
/// warning, and return `None`.
pub fn apply_timerslack(raw: Option<&str>) -> Result<Option<u64>, String> {
    match raw {
        None => current_timerslack(),
        Some(raw) => set_timerslack(parse_timerslack_ns(raw)?),
    }
}

#[cfg(target_os = "linux")]
fn current_timerslack() -> Result<Option<u64>, String> { Ok(Some(read_timerslack()?)) }

#[cfg(not(target_os = "linux"))]
fn current_timerslack() -> Result<Option<u64>, String> { Ok(None) }

#[cfg(target_os = "linux")]
fn set_timerslack(ns: u64) -> Result<Option<u64>, String> {
    let slack = libc::c_ulong::try_from(ns).map_err(|_| format!("ARL_TIMERSLACK_NS: {ns} does not fit in an unsigned long"))?;
    // SAFETY: PR_SET_TIMERSLACK stores `slack` nanoseconds on the calling thread.
    // The remaining arguments are unused and are not pointers.
    let rc = unsafe { libc::prctl(libc::PR_SET_TIMERSLACK, slack, 0 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong) };
    if rc != 0 {
        return Err(format!("ARL_TIMERSLACK_NS: prctl(PR_SET_TIMERSLACK) failed: {}", std::io::Error::last_os_error()));
    }
    Ok(Some(read_timerslack()?))
}

#[cfg(not(target_os = "linux"))]
fn set_timerslack(_ns: u64) -> Result<Option<u64>, String> {
    eprintln!("warning: ARL_TIMERSLACK_NS is ignored on this system; timer slack is Linux-only");
    Ok(None)
}

#[cfg(target_os = "linux")]
fn read_timerslack() -> Result<u64, String> {
    // SAFETY: PR_GET_TIMERSLACK returns the calling thread's current slack as a
    // non-negative int. The remaining arguments are unused and are not pointers.
    let rc = unsafe { libc::prctl(libc::PR_GET_TIMERSLACK, 0 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong, 0 as libc::c_ulong) };
    if rc < 0 {
        Err(format!("ARL_TIMERSLACK_NS: prctl(PR_GET_TIMERSLACK) failed: {}", std::io::Error::last_os_error()))
    } else {
        Ok(u64::try_from(rc).unwrap_or(0))
    }
}

/// User plus system CPU time of this process, in microseconds.
pub fn proc_cpu_us() -> u64 {
    // SAFETY: rusage is a C struct that getrusage(RUSAGE_SELF) fills in for this process.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    if rc != 0 {
        eprintln!("getrusage(RUSAGE_SELF) failed: {}", std::io::Error::last_os_error());
        std::process::exit(2);
    }
    timeval_us(usage.ru_utime).saturating_add(timeval_us(usage.ru_stime))
}

fn timeval_us(t: libc::timeval) -> u64 {
    let sec = u64::try_from(t.tv_sec).unwrap_or(0);
    let usec = u64::try_from(t.tv_usec).unwrap_or(0);
    sec.saturating_mul(1_000_000).saturating_add(usec)
}

/// Milliseconds of user+sys CPU between two [`proc_cpu_us`] samples.
pub fn cpu_ms_between(before_us: u64, after_us: u64) -> u64 {
    after_us.saturating_sub(before_us) / 1_000
}

static MEASURED_CPU_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Store user+sys CPU since `before_us` as this trial's measured-section `cpu_ms`.
pub fn charge_measured_cpu(before_us: u64) {
    MEASURED_CPU_MS.store(cpu_ms_between(before_us, proc_cpu_us()), std::sync::atomic::Ordering::Relaxed);
}

/// For a workload that works out its CPU time itself.
pub fn store_measured_cpu_ms(ms: u64) {
    MEASURED_CPU_MS.store(ms, std::sync::atomic::Ordering::Relaxed);
}

pub fn measured_cpu_ms() -> u64 {
    MEASURED_CPU_MS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Voluntary context switches of the calling thread.
pub fn thread_vcsw() -> u64 {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: rusage is a C struct that getrusage(RUSAGE_THREAD) fills in for this thread.
        let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::getrusage(libc::RUSAGE_THREAD, &mut usage) };
        if rc != 0 {
            eprintln!("getrusage(RUSAGE_THREAD) failed: {}", std::io::Error::last_os_error());
            std::process::exit(2);
        }
        u64::try_from(usage.ru_nvcsw).unwrap_or(0)
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

static MEASURED_VCSW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Store voluntary context switches of this thread since `before` as `measured_thread_vcsw`.
pub fn charge_measured_vcsw(before: u64) {
    MEASURED_VCSW.store(thread_vcsw().saturating_sub(before), std::sync::atomic::Ordering::Relaxed);
}

pub fn measured_thread_vcsw() -> u64 {
    MEASURED_VCSW.load(std::sync::atomic::Ordering::Relaxed)
}
