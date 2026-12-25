//! Order burst: how long an urgent order takes to leave while market data floods in (docs/order-burst.md).
//!
//! Usage: order_burst <runtime> <workload> <warmup_s> <measure_s> <out.json>
//! runtimes: tokio, smol, glommio, monoio, compio, rt2 (build with --features rt2), plain and plain-held (no runtime; plain-held is the planted slow one)
//! workloads: order-calm, order-alone-10, order-alone-200, order-burst-8x10, order-burst-32x10, order-burst-64x10, order-burst-32x200
//! (order-burst-<feeds>x<messages that each feed gets at one time>; order-alone-<messages> is the same with one feed that is not silent)
//! ARL_KNOBS: the settings of the runtime, and `urgent`: the tool it ships for work that must not wait.
//! ARL_ORDER_CPUS=<a>,<b>: the CPUs of the exchange's two threads. Every other thread of the process stays off them and off the CPUs that
//! share a core with them; a `pin_core` on one of those is refused.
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

/// The CPUs of a list as the kernel writes it: `2,10` or `2-3`.
fn cpu_list(s: &str) -> Option<Vec<usize>> {
    let mut v = Vec::new();
    for part in s.trim().split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        v.extend(a.parse::<usize>().ok()?..=b.parse().ok()?);
    }
    Some(v)
}

/// The CPUs that run on the same core as `cpu`, itself included.
fn core_of(cpu: usize) -> Result<Vec<usize>, String> {
    let f = format!("/sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list");
    std::fs::read_to_string(&f).ok().and_then(|s| cpu_list(&s)).ok_or_else(|| format!("cannot read {f}"))
}

fn may_use() -> Vec<usize> {
    core_affinity::get_core_ids().unwrap_or_default().into_iter().map(|c| c.id).collect()
}

/// The two CPUs of the exchange. Every thread that starts later stays off their cores: a runtime that is not pinned would otherwise be the
/// only one to share a core with the exchange.
fn exchange_cpus() -> Result<Option<(usize, usize)>, String> {
    let Ok(v) = std::env::var("ARL_ORDER_CPUS") else { return Ok(None) };
    let bad = || format!("ARL_ORDER_CPUS: not two different CPUs: {v}");
    let (a, b) = v.split_once(',').ok_or_else(bad)?;
    let (a, b): (usize, usize) = (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
    if a == b {
        return Err(bad());
    }
    let mut leave = vec![a, b];
    for c in [a, b] {
        // A sibling that this process may not use anyway needs no leaving.
        leave.extend(core_of(c)?.into_iter().filter(|s| may_use().contains(s)));
    }
    leave.sort_unstable();
    leave.dedup();
    for c in leave {
        async_runtime_latency::placement::leave_cpu(c).map_err(|e| format!("ARL_ORDER_CPUS: {e}"))?;
    }
    Ok(Some((a, b)))
}

/// A pinned thread goes where `pin_core` says, also to a CPU that [`exchange_cpus`] has left.
fn pin_is_free(pin: usize, exchange: [usize; 2], core_of: impl Fn(usize) -> Result<Vec<usize>, String>) -> Result<(), String> {
    for x in exchange {
        if core_of(x)?.contains(&pin) {
            return Err(format!("pin_core {pin} is on the core of CPU {x}, which ARL_ORDER_CPUS gives to the exchange"));
        }
    }
    Ok(())
}

/// Of values 0, 1, 2 .. that were seen `n[0]`, `n[1]`, `n[2]` .. times.
fn lower_median(n: &[u64]) -> usize {
    let (all, mut upto) = (n.iter().sum::<u64>(), 0);
    n.iter().position(|n| { upto += n; upto * 2 >= all }).unwrap_or(0)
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
    let program_cpus = setup.pin.map_or_else(may_use, |c| vec![c]);
    if let Some(pin) = setup.pin {
        let (a, b) = cpus.ok_or("pin_core needs ARL_ORDER_CPUS: the exchange never sleeps and could get the same CPU")?;
        pin_is_free(pin, [a, b], core_of)?;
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
    let from_sent = async_runtime_latency::summarize(rt, wl, &r.from_sent).hist_base64_v2;
    for (k, v) in [
        ("order_program_cpus", program_cpus.into()),
        ("order_from_sent_hist_base64_v2", from_sent.into()),
        ("order_waiting_feeds_p50", lower_median(&r.waiting).into()),
        ("order_waiting_feeds", r.waiting.into()),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Eight cores with two CPUs each, n and n+8. The exchange has 2 and 4.
    #[test]
    fn a_pinned_program_gets_no_cpu_on_a_core_of_the_exchange() {
        let pairs = |c: usize| Ok(vec![c % 8, c % 8 + 8]);
        let refused: Vec<usize> = (0..16).filter(|&pin| pin_is_free(pin, [2, 4], pairs).is_err()).collect();
        assert_eq!(refused, [2, 4, 10, 12]);
        assert!(pin_is_free(12, [2, 4], pairs).unwrap_err().contains("pin_core 12"));
        // the same CPU numbers on a machine that pairs neighbours: 3 is next to 2
        assert!(pin_is_free(3, [2, 4], |c| Ok(vec![c & !1, c | 1])).is_err());
        // a list that cannot be read does not count as free
        assert_eq!(pin_is_free(3, [2, 4], |_| Err("cannot read".into())), Err("cannot read".into()));
    }

    #[test]
    fn a_kernel_list_of_cpus_and_the_lower_median() {
        assert_eq!(cpu_list("2,10\n"), Some(vec![2, 10]));
        assert_eq!(cpu_list("2-3\n"), Some(vec![2, 3]));
        assert_eq!(cpu_list("5"), Some(vec![5]));
        assert_eq!(cpu_list(""), None);
        // 0, 0, 2, 3 and 0, 2, 3: at least half of the values are as large as the median or larger
        assert_eq!((lower_median(&[2, 0, 1, 1]), lower_median(&[1, 0, 1, 1]), lower_median(&[0, 0, 0, 5])), (0, 2, 3));
    }
}
