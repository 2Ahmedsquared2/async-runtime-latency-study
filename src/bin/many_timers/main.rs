//! Many timers: what it costs to cancel and set one timeout while thousands are live.
//!
//! Usage: many_timers <runtime> <workload> <warmup_s> <measure_s> <out.json>
//! runtimes: tokio, smol, glommio, monoio, compio, rt2 (build with --features rt2)
//! workloads: timers-<n>-<order>. n is 100, 1000 or 10000: the connections that wait for their next message with a timeout, beside as many
//! that wait without one. order is `usual` (each new deadline is later than all others) or `mixed`.
//! ARL_KNOBS: `pin_core` for all, and `idle` for rt2.
//! ARL_TIMERS_CPU=<cpu>: the CPU of the thread that sends the paced messages. Every other thread of the process stays off it.
//!
//! Three parts, one after the other. Flood: 64 messages at a time, blocks with and without a timeout in turn; the difference is the cost of
//! a timeout that is cancelled and set again. Paced: 32 messages every millisecond over TCP, for the delay. Silence: every timeout must
//! fire, on time. A run that breaks a check ends with exit code 1, and its record says why in `failed`. One that hangs and cannot be
//! stopped ends with exit code 4 and leaves no record. A record that <out.json> already holds is deleted before anything else.
//!
//! A binary of its own, so that the study's program does not change by it.
mod program;
mod serve;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use async_runtime_latency::{placement, summarize};
use hdrhistogram::Histogram;
use program::{shape, Plan, Program, BLOCK, PATIENCE};
use serde_json::{json, Map, Value};

fn refuse(e: &str) -> ! {
    eprintln!("refused: {e}");
    std::process::exit(if e.starts_with("NOT RUN") { 3 } else { 2 })
}

/// Delete the record of an earlier run. A run that is refused, hangs or is killed writes none, and the old one would count as its record.
/// Only a plain file is deleted: /dev/null and a pipe hold nothing. A link stays, and one to a file is refused, because that file would stay too.
fn clear(out: &str) -> Result<(), String> {
    match std::fs::symlink_metadata(out) {
        Ok(m) if m.is_file() => std::fs::remove_file(out).map_err(|e| format!("{out}: {e}")),
        Ok(m) if m.is_symlink() && std::fs::metadata(out).is_ok_and(|to| to.is_file()) => Err(format!("{out} is a link to a file")),
        _ => Ok(()),
    }
}

/// Neither the warm-up nor the measured part may be longer than this, in seconds.
const LONGEST: f64 = 600.0;

/// A variable that may be absent. One that is no UTF-8 is refused: taken as absent, the run would have other settings than it was given.
fn var(name: &str) -> Result<Option<String>, String> {
    match std::env::var(name) {
        Ok(v) => Ok(Some(v)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(e) => Err(format!("{name}: {e}")),
    }
}

/// A time on the command line.
fn seconds(s: &str) -> Duration {
    let x = s.parse::<f64>().ok().filter(|x| (0.0..=LONGEST).contains(x)).unwrap_or_else(|| refuse(&format!("not a time from 0 to {LONGEST} seconds: {s}")));
    Duration::from_secs_f64(x)
}

/// The CPU of the sending thread. Every thread that starts later stays off it.
fn sender_cpu(pin: Option<usize>) -> Result<Option<usize>, String> {
    let Some(v) = var("ARL_TIMERS_CPU")? else { return Ok(None) };
    let cpu = v.parse().map_err(|_| format!("ARL_TIMERS_CPU: not a CPU: {v}"))?;
    if pin == Some(cpu) {
        return Err(format!("ARL_TIMERS_CPU: the runtime is pinned to CPU {cpu}"));
    }
    placement::leave_cpu(cpu).map_err(|e| format!("ARL_TIMERS_CPU: {e}"))?;
    Ok(Some(cpu))
}

/// What one read of the clock costs here, in ns: the mean of many.
fn clock_read_ns() -> f64 {
    const READS: u32 = 100_000;
    let start = Instant::now();
    for _ in 0..READS {
        std::hint::black_box(Instant::now());
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(READS)
}

/// The record, and why the run failed.
fn run(rt: &str, wl: &str, warm: Duration, measure: Duration) -> Result<(Value, Option<String>), String> {
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy();
        if k.starts_with("ARL_") && !["ARL_KNOBS", "ARL_TIMERS_CPU"].contains(&k.as_ref()) {
            return Err(format!("unsupported environment variable {k}"));
        }
    }
    let shape = shape(wl).ok_or_else(|| format!("no workload {wl}"))?;
    let knobs: Map<String, Value> =
        serde_json::from_str(var("ARL_KNOBS")?.as_deref().unwrap_or("{}")).map_err(|e| format!("ARL_KNOBS: {e}"))?;
    let setup = serve::Setup::new(rt, &knobs)?;
    let cpu = sender_cpu(setup.pin)?;
    placement::remember_start_cpus();
    let clock = clock_read_ns();
    let p = Program::new(Plan { shape, warm, measure, sender_cpu: cpu, patience: PATIENCE });
    let all = p.all.clone();
    setup.serve(p)?;
    let o = all.outcome();

    let why = o.failures();
    let failed = if why.is_empty() { None } else { Some(why.join("; ")) };
    let per_message = |d: Duration| if o.flood_messages == 0 { Value::Null } else { json!(d.as_secs_f64() * 1e9 / o.flood_messages as f64) };
    let (with, without) = (per_message(o.flood_time[1]), per_message(o.flood_time[0]));
    let rearm = with.as_f64().zip(without.as_f64()).map(|(a, b)| a - b);
    let mut r = serde_json::to_value(summarize(rt, wl, &o.delay[1])).map_err(|e| e.to_string())?;
    let q = |h: &Histogram<u64>, q: f64| Value::from(h.value_at_quantile(q));
    let whole = |h: &Histogram<u64>| Value::from(summarize(rt, wl, h).hist_base64_v2);
    for (k, v) in [
        ("failed", json!(failed)),
        ("checks", json!(o.counts)),
        ("timers", json!(shape.timers)),
        ("order", json!(if shape.mixed { "mixed" } else { "usual" })),
        ("warmup_s", json!(warm.as_secs_f64())),
        ("measure_s", json!(measure.as_secs_f64())),
        ("knobs", Value::Object(knobs)),
        ("sender_cpu", json!(cpu)),
        ("rearm_ns", json!(rearm)),
        ("flood_timed_ns", with),
        ("flood_control_ns", without),
        ("flood_messages", json!(o.flood_messages)),
        ("flood_block_messages", json!(BLOCK)),
        ("delay_control_count", json!(o.delay[0].len())),
        ("delay_control_p50_ns", q(&o.delay[0], 0.5)),
        ("delay_control_p99_ns", q(&o.delay[0], 0.99)),
        ("delay_control_hist_base64_v2", whole(&o.delay[0])),
        ("inside_timed_p50_ns", q(&o.inside[1], 0.5)),
        ("inside_timed_p99_ns", q(&o.inside[1], 0.99)),
        ("inside_timed_max_ns", json!(o.inside[1].max())),
        ("inside_timed_hist_base64_v2", whole(&o.inside[1])),
        ("inside_control_p50_ns", q(&o.inside[0], 0.5)),
        ("inside_control_p99_ns", q(&o.inside[0], 0.99)),
        ("inside_control_max_ns", json!(o.inside[0].max())),
        ("inside_control_hist_base64_v2", whole(&o.inside[0])),
        ("send_late_p99_ns", q(&o.late, 0.99)),
        ("clock_read_ns", json!(clock)),
    ] {
        r[k] = v;
    }
    Ok((r, failed))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [rt, wl, warm, measure, out] = &a[..] else { refuse("usage: many_timers <runtime> <workload> <warmup_s> <measure_s> <out.json>") };
    clear(out).unwrap_or_else(|e| refuse(&e));
    let (record, failed) = run(rt, wl, seconds(warm), seconds(measure)).unwrap_or_else(|e| refuse(&e));
    if let Err(e) = std::fs::write(out, record.to_string()) {
        refuse(&format!("{out}: {e}"));
    }
    if let Some(e) = failed {
        eprintln!("many-timers: {rt} {wl}: {e}");
        std::process::exit(1);
    }
}
