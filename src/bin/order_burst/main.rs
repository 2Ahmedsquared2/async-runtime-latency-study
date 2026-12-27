//! Order burst: how long an urgent order takes to leave while market data floods in (docs/order-burst.md).
//!
//! Usage: order_burst <runtime> <workload> <warmup_s> <measure_s> <out.json>
//! runtimes: tokio, smol, glommio, monoio, compio, rt2 (build with --features rt2), plain and plain-held (no runtime; plain-held is the planted slow one)
//! workloads: order-calm, order-alone-10, order-alone-200, order-alone-64x10, order-alone-32x200, order-burst-8x10, order-burst-32x10,
//! order-burst-64x10, order-burst-32x200
//! (order-burst-<feeds>x<messages that each feed gets at one time>; order-alone-<feeds>x<messages> is the same with one feed that is not silent,
//! and without a number of feeds it has 8)
//! ARL_KNOBS: the settings of the runtime, and `urgent`: the tool it ships for work that must not wait.
//! ARL_ORDER_CPUS=<a>,<b>: the CPUs of the exchange's two threads. Every other thread of the process stays off them and off the CPUs that
//! share a core with them; a `pin_core` on one of those is refused.
//!
//! A binary of its own, so that the study's program does not change by it.
mod exchange;
mod serve;

use exchange::{shape, Exchange, Plan};
use serde_json::{json, Value};
use std::path::Path;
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

/// One idle state of a CPU at one moment. What cannot be read is None, and null in the record: it is not a zero.
struct Idle {
    name: Option<String>,
    off: Option<bool>,
    entered: Option<u64>,
    us: Option<u64>,
}

/// The idle states of a CPU, state0 (polling) first. `cpus` is /sys/devices/system/cpu. No folder: no states.
fn idle_states(cpus: &Path, cpu: usize) -> Vec<Idle> {
    let dir = cpus.join(format!("cpu{cpu}/cpuidle"));
    let mut states: Vec<(usize, _)> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter_map(|e| Some((e.file_name().to_str()?.strip_prefix("state")?.parse().ok()?, e.path())))
        .collect();
    states.sort_unstable();
    let read = |f: std::path::PathBuf| Some(std::fs::read_to_string(f).ok()?.trim().to_string());
    states.into_iter()
        .map(|(_, s)| Idle {
            name: read(s.join("name")),
            off: read(s.join("disable")).and_then(|v| match v.as_str() { "0" => Some(false), "1" => Some(true), _ => None }),
            entered: read(s.join("usage")).and_then(|v| v.parse().ok()),
            us: read(s.join("time")).and_then(|v| v.parse().ok()),
        })
        .collect()
}

/// What the states of one CPU did between two readings. The place in the list is the number of the state.
fn idle_between(start: &[Idle], end: &[Idle]) -> Value {
    let grown = |a: Option<u64>, b: Option<u64>| b?.checked_sub(a?);
    let of = |(a, b): (&Idle, &Idle)| json!({"name": a.name, "off_start": a.off, "off_end": b.off, "entered": grown(a.entered, b.entered), "us": grown(a.us, b.us)});
    start.iter().zip(end).map(of).collect()
}

/// Every thread of a process, by its number. `tasks` is /proc/self/task, `main` the number of the process, `runtime` the thread that ran the
/// runtime. A thread that ends while this reads is left out.
fn threads(tasks: &Path, main: u32, runtime: u32) -> Vec<Value> {
    let mut tids: Vec<u32> = std::fs::read_dir(tasks).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect();
    tids.sort_unstable();
    let one = |tid: u32| {
        let read = |f: &str| std::fs::read_to_string(tasks.join(tid.to_string()).join(f)).ok();
        let status = read("status")?;
        let line = |k: &str| status.lines().find_map(|l| l.strip_prefix(k)).map(str::trim);
        // proc_pid_stat(5): field 39 is the CPU it ran on last. Field 2 is the name in brackets and can hold spaces, so field 3 is the first to count from.
        let last_cpu = read("stat").and_then(|s| s.rsplit_once(')')?.1.split_whitespace().nth(39 - 3)?.parse::<usize>().ok());
        // Nanoseconds on a CPU, and nanoseconds ready without one.
        let sched: Vec<u64> = read("schedstat").unwrap_or_default().split_whitespace().map_while(|v| v.parse().ok()).collect();
        Some(json!({"name": line("Name:"), "cpus": line("Cpus_allowed_list:"), "last_cpu": last_cpu, "run_ns": sched.first(), "wait_ns": sched.get(1),
            "main": tid == main, "runtime": tid == runtime}))
    };
    tids.into_iter().filter_map(one).collect()
}

/// The threads of this process, read on the thread that ran the runtime.
fn threads_here() -> Vec<Value> {
    // SAFETY: gettid takes nothing and cannot fail.
    let here = unsafe { libc::gettid() };
    threads(Path::new("/proc/self/task"), std::process::id(), here.cast_unsigned())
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
    // The CPUs that are measured, where they are fixed. Read before the first message and after the last one.
    let measured: Vec<usize> = cpus.into_iter().flat_map(|(a, b)| [a, b]).chain(setup.pin).collect();
    let idle = || -> Vec<Vec<Idle>> { measured.iter().map(|&c| idle_states(Path::new("/sys/devices/system/cpu"), c)).collect() };
    let idle_start = idle();
    let plan = Plan::new(shape, warm, measure);
    let marked = plan.marked();
    let (x, feeds) = Exchange::start(plan, cpus).map_err(|e| e.to_string())?;
    let seen = setup.serve(serve::Program { feeds, marked, feeds_at: x.feeds, orders_at: x.orders })?;
    let r = x.finish().unwrap_or_else(|e| {
        eprintln!("order-burst: {rt} {wl}: {e}");
        std::process::exit(1)
    });
    let threads = seen.unwrap_or_else(threads_here);
    let order_idle: serde_json::Map<String, Value> =
        measured.iter().zip(idle_start.iter().zip(&idle())).map(|(c, (a, b))| (c.to_string(), idle_between(a, b))).collect();
    let mut o = serde_json::to_value(async_runtime_latency::summarize(rt, wl, &r.delay)).map_err(|e| e.to_string())?;
    let q = |h: &hdrhistogram::Histogram<u64>, q: f64| Value::from(h.value_at_quantile(q));
    // Without a locked instruction the count holds for one thread only.
    let foreign = |q: f64| if setup.one_thread() { Value::from(r.foreign.value_at_quantile(q)) } else { Value::Null };
    let from_sent = async_runtime_latency::summarize(rt, wl, &r.from_sent).hist_base64_v2;
    for (k, v) in [
        ("order_program_cpus", program_cpus.into()),
        ("order_from_sent_hist_base64_v2", from_sent.into()),
        ("order_waiting_feeds_p50", lower_median(&r.waiting).into()),
        ("order_waiting_feeds", r.waiting.into()),
        ("order_foreign_messages_p50", foreign(0.5)),
        ("order_foreign_messages_p99", foreign(0.99)),
        ("order_foreign_messages_max", foreign(1.0)),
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
        ("order_feed_delay_max_ns", r.feed_delay.max().into()),
        ("order_idle", Value::Object(order_idle)),
        ("order_threads", threads.into()),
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

    /// A made-up folder with these files, by name and content. It goes when the test ends.
    struct Tree(std::path::PathBuf);

    impl Tree {
        fn new(name: &str) -> Self {
            let t = Tree(std::env::temp_dir().join(format!("order-{name}-{}", std::process::id())));
            let _ = std::fs::remove_dir_all(&t.0);
            t
        }

        fn put(&self, file: &str, text: &str) {
            let f = self.0.join(file);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, text).unwrap();
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_idle_states_of_a_cpu_are_compared_between_two_readings() {
        let t = Tree::new("idle");
        let state = |k: usize, name: &str, off: u8, usage: u64, us: u64| {
            for (f, v) in [("name", name.to_string()), ("disable", off.to_string()), ("usage", usage.to_string()), ("time", us.to_string())] {
                t.put(&format!("cpu3/cpuidle/state{k}/{f}"), &format!("{v}\n"));
            }
        };
        state(0, "POLL", 0, 5, 70);
        state(1, "C1", 1, 1_000, 9_000);
        state(2, "C6", 1, 40, 800);
        // as a number, state10 comes after state2
        state(10, "deep", 1, 0, 0);
        t.put("cpu3/cpuidle/driver", "not a state\n");
        let start = idle_states(&t.0, 3);
        state(0, "POLL", 0, 25, 100);
        // turned on again while messages ran, and entered
        state(2, "C6", 0, 43, 950);
        assert_eq!(idle_between(&start, &idle_states(&t.0, 3)), json!([
            {"name": "POLL", "off_start": false, "off_end": false, "entered": 20, "us": 30},
            {"name": "C1", "off_start": true, "off_end": true, "entered": 0, "us": 0},
            {"name": "C6", "off_start": true, "off_end": false, "entered": 3, "us": 150},
            {"name": "deep", "off_start": true, "off_end": true, "entered": 0, "us": 0},
        ]));
        // a file that is gone is not a zero, and does not count as off
        for f in ["disable", "usage"] {
            std::fs::remove_file(t.0.join("cpu3/cpuidle/state1").join(f)).unwrap();
        }
        assert_eq!(idle_between(&start, &idle_states(&t.0, 3))[1], json!({"name": "C1", "off_start": true, "off_end": null, "entered": null, "us": 0}));
        // a CPU that shows no states
        assert_eq!(idle_between(&idle_states(&t.0, 4), &idle_states(&t.0, 4)), json!([]));
    }

    #[test]
    fn every_thread_is_listed_with_its_cpus_and_its_times() {
        let t = Tree::new("threads");
        // Fields 1 to 41 of `stat`; each holds its own number, but for the state and the CPU.
        let stat = |tid: u32, name: &str, cpu: usize| {
            let rest: Vec<String> = (4..=41).map(|n| if n == 39 { cpu.to_string() } else { n.to_string() }).collect();
            format!("{tid} ({name}) S {}\n", rest.join(" "))
        };
        let thread = |tid: u32, name: &str, cpus: &str, cpu: usize| {
            t.put(&format!("{tid}/status"), &format!("Name:\t{name}\nState:\tS (sleeping)\nCpus_allowed:\tff\nCpus_allowed_list:\t{cpus}\n"));
            t.put(&format!("{tid}/stat"), &stat(tid, name, cpu));
        };
        thread(100, "order_burst", "3", 3);
        t.put("100/schedstat", "7000 80 9\n");
        // a name with a space and a bracket, and no schedstat: its times are not known, which is not 0
        thread(99, "a) helper", "0-1,5", 11);
        let list = |runtime: u32| {
            json!([
                {"name": "a) helper", "cpus": "0-1,5", "last_cpu": 11, "run_ns": null, "wait_ns": null, "main": false, "runtime": runtime == 99},
                {"name": "order_burst", "cpus": "3", "last_cpu": 3, "run_ns": 7000, "wait_ns": 80, "main": true, "runtime": runtime == 100},
            ])
        };
        // the runtime on the main thread, on another one, and on one that is gone
        for runtime in [100, 99, 98] {
            assert_eq!(Value::from(threads(&t.0, 100, runtime)), list(runtime));
        }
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
