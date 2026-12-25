//! Order burst: how long an urgent order takes to leave while market data floods in (docs/order-burst.md).
//!
//! Usage: order_burst <runtime> <workload> <warmup_s> <measure_s> <out.json>
//! runtimes: tokio, smol, glommio, monoio, compio, rt2 (build with --features rt2), plain and plain-held (no runtime; plain-held is the planted slow one)
//! workloads: order-calm, order-alone, order-burst-8, order-burst-32, order-burst-64
//! ARL_KNOBS: the settings of the runtime, and `urgent`: the tool it ships for work that must not wait.
//! ARL_ORDER_CPUS=<a>,<b>: the CPUs of the exchange's two threads. Every other thread of the process stays off them.
//!
//! A binary of its own, so that the study's program does not change by it.
mod exchange;
mod serve;

use exchange::{shape, Exchange, Plan};
use serde_json::Value;
use std::time::Duration;

fn refuse(e: &str) -> ! {
    eprintln!("refused: {e}");
    std::process::exit(if e.starts_with("NOT RUN") { 3 } else { 2 })
}

/// The two CPUs of the exchange, taken from every thread that starts later.
fn exchange_cpus() -> Result<Option<(usize, usize)>, String> {
    let Ok(v) = std::env::var("ARL_ORDER_CPUS") else { return Ok(None) };
    let bad = || format!("ARL_ORDER_CPUS: not two different CPUs: {v}");
    let (a, b) = v.split_once(',').ok_or_else(bad)?;
    let (a, b): (usize, usize) = (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
    if a == b {
        return Err(bad());
    }
    for c in [a, b] {
        async_runtime_latency::placement::leave_cpu(c).map_err(|e| format!("ARL_ORDER_CPUS: {e}"))?;
    }
    Ok(Some((a, b)))
}

fn run(rt: &str, wl: &str, warm: Duration, measure: Duration) -> Result<Value, String> {
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy();
        if k.starts_with("ARL_") && !["ARL_KNOBS", "ARL_ORDER_CPUS"].contains(&k.as_ref()) {
            return Err(format!("unsupported environment variable {k}"));
        }
    }
    let shape = shape(wl).ok_or_else(|| format!("no workload {wl}"))?;
    let knobs = serde_json::from_str(&std::env::var("ARL_KNOBS").unwrap_or_else(|_| "{}".into())).map_err(|e| format!("ARL_KNOBS: {e}"))?;
    let setup = serve::Setup::new(rt, &knobs)?;
    async_runtime_latency::placement::remember_start_cpus();
    let cpus = exchange_cpus()?;
    if setup.pin.is_some() && cpus.is_none() {
        return Err("pin_core needs ARL_ORDER_CPUS: the exchange never sleeps and could get the same CPU".into());
    }
    let plan = Plan::new(shape, warm, measure);
    let marked = plan.marked();
    let (x, feeds) = Exchange::start(plan, cpus).map_err(|e| e.to_string())?;
    setup.serve(serve::Program { feeds, marked, feeds_at: x.feeds, orders_at: x.orders })?;
    let r = x.finish().unwrap_or_else(|e| {
        eprintln!("order-burst: {rt} {wl}: {e}");
        std::process::exit(1)
    });
    let mut o = serde_json::to_value(async_runtime_latency::summarize(rt, wl, &r.delay)).map_err(|e| e.to_string())?;
    let q = |h: &hdrhistogram::Histogram<u64>, q: f64| Value::from(h.value_at_quantile(q));
    for (k, v) in [
        ("knobs", Value::Object(knobs)),
        ("cpu_ms", r.cpu_ms.into()),
        ("order_feeds", shape.feeds.into()),
        ("order_from_sent_p50_ns", q(&r.from_sent, 0.5)),
        ("order_from_sent_p99_ns", q(&r.from_sent, 0.99)),
        ("order_send_lag_p99_ns", q(&r.late, 0.99)),
        ("order_feed_messages", r.messages.into()),
        ("order_feed_read_per_s", r.messages_per_s.round().into()),
        ("order_feed_kept_up_pct", ((r.kept_up_pct * 100.0).round() / 100.0).into()),
        ("order_feed_delay_p50_ns", q(&r.feed_delay, 0.5)),
        ("order_feed_delay_p99_ns", q(&r.feed_delay, 0.99)),
    ] {
        o[k] = v;
    }
    Ok(o)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [rt, wl, warm, measure, out] = &a[..] else { refuse("usage: order_burst <runtime> <workload> <warmup_s> <measure_s> <out.json>") };
    let secs = |s: &str| s.parse().ok().and_then(|x| Duration::try_from_secs_f64(x).ok()).unwrap_or_else(|| refuse(&format!("not a time in seconds: {s}")));
    let record = run(rt, wl, secs(warm), secs(measure)).unwrap_or_else(|e| refuse(&e));
    if let Err(e) = std::fs::write(out, record.to_string()) {
        refuse(&format!("{out}: {e}"));
    }
}
