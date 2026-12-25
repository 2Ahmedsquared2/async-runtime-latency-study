//! Remote wake: what it costs when a task on one core wakes a task on another, with one runtime on each core.
//!
//! Usage: remote_wake <runtime> <layout>-<load> <warmup_s> <measure_s> <out.json>
//! runtimes: tokio, smol, glommio, monoio, compio, rt2 (build with --features rt2), and floor: the same task with no runtime, on threads
//! that never sleep.
//! layouts: ring4 (0 to 1 to 2 to 3 to 0), pairs2 (0 and 1, 2 and 3), pair1 (0 and 1), pair1-busy (0 and 1, while 2 and 3 run and have
//! nothing to do), fanin (1, 2 and 3 wake 0).
//! loads: idle (one message goes round), expected (one every 100 us), burst (32 every 3.2 ms), peak (32 go round). In pairs2 each pair has
//! that load, and in fanin each of the three senders, except that in idle one message visits them in turn.
//! ARL_KNOBS: `idle` for rt2.
//! ARL_WAKE_CPUS=<cpu>,...: the CPU of each runtime, then the one of the thread that sends the first messages. All other threads of the
//! process stay off them. pair1 takes three, or five and uses the first two and the last.
//!
//! A hop is timed from just before a message is put in its link to the start of the poll that takes it, and a wake around the wake call,
//! with the three plain stores that hand over the message. Every message is numbered. A run in which one is lost, doubled, out of order or
//! over a second on its way ends with exit code 1, and its record says why in `failed`. So does one in which a runtime does not start or
//! panics.
//!
//! A binary of its own, so that the study's program does not change by it.
mod program;
mod serve;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_runtime_latency::workloads::hist;
use async_runtime_latency::{placement, summarize};
use hdrhistogram::Histogram;
use program::{shape, All, Counts, Node};
use serde_json::{json, Map, Value};

/// For the warm-up and for the measured time. A longer one is a slip.
const LONGEST_S: f64 = 3600.0;

fn refuse(e: &str) -> ! {
    eprintln!("refused: {e}");
    std::process::exit(if e.starts_with("NOT RUN") { 3 } else { 2 })
}

/// The CPUs of the runtimes, then the one of the sending thread, from ARL_WAKE_CPUS. Two runtimes also take the five of the other layouts, so
/// that one list serves a whole sweep: they run on the first two and the sender on the last.
fn cpus_from(v: &str, nodes: usize) -> Result<Vec<usize>, String> {
    let list: Vec<usize> = v.split(',').map(str::parse).collect::<Result<_, _>>().map_err(|_| format!("ARL_WAKE_CPUS: not a list of CPUs: {v}"))?;
    if let Some((_, c)) = list.iter().enumerate().find(|&(i, c)| list[..i].contains(c)) {
        return Err(format!("ARL_WAKE_CPUS: CPU {c} is there twice"));
    }
    match (nodes, &list[..]) {
        (2, &[a, b, _, _, sender]) => Ok(vec![a, b, sender]),
        _ if list.len() == nodes + 1 => Ok(list),
        _ => Err(format!("ARL_WAKE_CPUS: {} CPUs are needed here, not {}", if nodes == 2 { "3 or 5" } else { "5" }, list.len())),
    }
}

/// True when two of the CPUs are the two halves of one core. `None` when the kernel does not say.
fn shared_core(cpus: &[usize]) -> Option<bool> {
    let core = |c: &usize| std::fs::read_to_string(format!("/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list")).ok();
    let mut cores = cpus.iter().map(core).collect::<Option<Vec<_>>>()?;
    cores.sort();
    cores.dedup();
    Some(cores.len() < cpus.len())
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
        if k.starts_with("ARL_") && !["ARL_KNOBS", "ARL_WAKE_CPUS"].contains(&k.as_ref()) {
            return Err(format!("unsupported environment variable {k}"));
        }
    }
    let shape = shape(wl).ok_or_else(|| format!("no workload {wl}"))?;
    let (layout, load) = wl.rsplit_once('-').expect("a shape has both");
    let knobs: Map<String, Value> =
        serde_json::from_str(&std::env::var("ARL_KNOBS").unwrap_or_else(|_| "{}".into())).map_err(|e| format!("ARL_KNOBS: {e}"))?;
    let cpus = std::env::var("ARL_WAKE_CPUS").ok().map(|v| cpus_from(&v, shape.nodes())).transpose()?;
    let setup = serve::Setup::new(rt, &knobs, cpus.clone())?;
    // Threads that start from here on stay off the CPUs of the run, unless they are given one.
    for &c in cpus.iter().flatten() {
        placement::leave_cpu(c).map_err(|e| format!("ARL_WAKE_CPUS: {e}"))?;
    }
    if setup.rt == "smol" {
        async_runtime_latency::workloads::start_smol_threads();
    }
    if let Some(&c) = cpus.iter().flatten().last() {
        serve::pin(c)?;
    }
    let clock = clock_read_ns();
    let all = Arc::new(All::new(shape));
    let about = [
        ("layout", json!(layout)),
        ("load", json!(load)),
        ("warmup_s", json!(warm.as_secs_f64())),
        ("measure_s", json!(measure.as_secs_f64())),
        ("knobs", Value::Object(knobs)),
        ("cpus", json!(cpus)),
        ("shared_core", json!(cpus.as_deref().and_then(shared_core))),
        ("clock_read_ns", json!(clock)),
    ];
    let (sent, tallies) = match setup.run(&all, Node::all(&all), warm, measure) {
        Ok(ran) => ran,
        Err(e) if e.starts_with("NOT RUN") => return Err(e),
        // The command was good and the run broke, so it leaves a record like any other that failed, without figures.
        Err(e) => {
            let mut r = json!({"runtime": rt, "workload": wl, "failed": e, "nodes": []});
            for (k, v) in about {
                r[k] = v;
            }
            return Ok((r, Some(e)));
        }
    };

    let counts = Counts::of(&sent, &tallies);
    let mut why = counts.failures();
    if tallies.len() != shape.nodes() {
        why.push(format!("{} of {} runtimes ended", tallies.len(), shape.nodes()));
    }
    let failed = if why.is_empty() { None } else { Some(why.join("; ")) };
    let (mut hops, mut wakes, mut entry) = (hist(), hist(), hist());
    let add = |to: &mut Histogram<u64>, h: &Histogram<u64>| to.add(h).map_err(|e| e.to_string());
    for t in &tallies {
        add(&mut entry, &t.entry)?;
        // In `fanin` 0 takes the hops that count and the others send them. Elsewhere every runtime does both.
        if shape.counts(t.id ^ 1, t.id) {
            add(&mut hops, &t.hops)?;
        }
        if shape.counts(t.id, if t.id == 0 { 1 } else { 0 }) {
            add(&mut wakes, &t.wakes)?;
        }
    }
    let q = |h: &Histogram<u64>, q: f64| Value::from(h.value_at_quantile(q));
    let nodes: Vec<Value> = tallies
        .iter()
        .map(|t| {
            json!({"node": t.id, "cpu": t.cpu, "hops": t.hops.len(), "hop_p50_ns": q(&t.hops, 0.5), "hop_p99_ns": q(&t.hops, 0.99),
                "wakes": t.wakes.len(), "wake_mean_ns": t.wakes.mean(), "polls": t.polls, "empty_polls": t.empty_polls})
        })
        .collect();
    let mut r = serde_json::to_value(summarize(rt, wl, &hops)).map_err(|e| e.to_string())?;
    for (k, v) in about.into_iter().chain([
        ("failed", json!(failed)),
        ("checks", json!(counts)),
        ("hops_per_s", json!(hops.len() as f64 / measure.as_secs_f64())),
        ("wake_count", json!(wakes.len())),
        ("wake_mean_ns", json!(wakes.mean())),
        ("wake_p50_ns", q(&wakes, 0.5)),
        ("wake_p99_ns", q(&wakes, 0.99)),
        ("wake_hist_base64_v2", json!(summarize(rt, wl, &wakes).hist_base64_v2)),
        ("entry_count", json!(entry.len())),
        ("entry_p50_ns", q(&entry, 0.5)),
        ("entry_p99_ns", q(&entry, 0.99)),
        ("nodes", json!(nodes)),
        ("send_late_p99_ns", if sent.late.is_empty() { Value::Null } else { q(&sent.late, 0.99) }),
    ]) {
        r[k] = v;
    }
    Ok((r, failed))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [rt, wl, warm, measure, out] = &a[..] else { refuse("usage: remote_wake <runtime> <layout>-<load> <warmup_s> <measure_s> <out.json>") };
    let secs = |s: &str| match s.parse::<f64>() {
        Ok(x) if (0.0..=LONGEST_S).contains(&x) => Duration::from_secs_f64(x),
        _ => refuse(&format!("not a time from 0 to {LONGEST_S} seconds: {s}")),
    };
    let (record, failed) = run(rt, wl, secs(warm), secs(measure)).unwrap_or_else(|e| refuse(&e));
    if let Err(e) = std::fs::write(out, record.to_string()) {
        refuse(&format!("{out}: {e}"));
    }
    if let Some(e) = failed {
        eprintln!("remote-wake: {rt} {wl}: {e}");
        std::process::exit(1);
    }
}
