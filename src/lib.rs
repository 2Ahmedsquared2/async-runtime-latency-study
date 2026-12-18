//! Library pieces for the async runtime latency harness: replay pacing, a local
//! fake exchange, and additional workloads.

pub mod adapters;
pub mod analysis;
pub mod fakex;
pub mod freeze;
pub mod hl;
pub mod mini;
pub mod mini_knobs;
pub mod placement;
pub mod replay;
pub mod slack;
pub mod tpc;
pub mod tuned_config;
pub mod tuned_rt;
pub mod uring_fixed;
pub mod workloads;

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
