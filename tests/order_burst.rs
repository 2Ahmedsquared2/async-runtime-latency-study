//! The workload `order-burst` through its real binary. What must hold, written before the code:
//!
//! - every runtime, with and without its own tool, sends every order once and reads every feed byte;
//! - `plain`, which looks at the marked feed first, is not held up by the other feeds;
//! - `plain-held`, the same loop with the order kept until no feed has anything left, comes out slower, and only in a flood;
//! - in a flood, other feeds have unread messages when the marked message is taken, and the record says how many;
//! - the record says how many messages of other feeds the program handled between the release of the marked message and taking it;
//! - no trial of the next round holds messages that have arrived back until the next burst, and every buffered rival reads ahead;
//! - no thread of the program runs on a core of the exchange;
//! - the record names every thread at the end with the CPUs it may use, and the idle states of the three measured CPUs;
//! - a run that does not end is stopped after 30 s and named, and the other tests go on;
//! - a setting that a runtime does not have is refused, and so is a pinned runtime that the exchange could share a core with.
use std::io::Read;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// (workload, its feeds, its control, the feeds of that). In a control the marked feed gets the same bursts, and the other feeds are silent.
/// It has as many feeds as its flood. Only 32x10 has none of its own: it is not in the repeat, and is held against the one with 8 feeds.
const FLOODS: [(&str, u64, &str, u64); 4] = [
    ("order-burst-8x10", 8, "order-alone-10", 8),
    ("order-burst-32x10", 32, "order-alone-10", 8),
    ("order-burst-64x10", 64, "order-alone-64x10", 64),
    ("order-burst-32x200", 32, "order-alone-32x200", 32),
];

/// Trials that can read the other feeds to their end before they take the marked message. By name, so that no other trial gets the exception.
/// smol-biased asks the marked feed again only when the others have nothing left. In glommio-latency a feed makes way once 100 us are over
/// (`Latency::Matters`), and a small flood is read in less than that.
const READ_THE_OTHERS_FIRST: [&str; 2] = ["smol-biased", "glommio-latency"];

/// One run at a time: each has two threads that never sleep, and cargo starts the tests of a file side by side.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The longest run has 1.7 s of messages. The exchange gives a program 10 s to connect and 10 s after the last message, so a child that is
/// still there after 30 s does not end by itself.
const CHILD_LIMIT: Duration = Duration::from_secs(30);

/// `Command::output` with a limit. Past it the child is stopped, and the panic says which run it was and what it had written.
/// This thread sleeps until the child has closed its stderr, so that nothing here runs beside the measured threads.
fn output(command: &mut Command, limit: Duration) -> Output {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap();
    let mut pipe = child.stderr.take().unwrap();
    let (done, ended) = mpsc::channel();
    std::thread::spawn(move || {
        let mut said = Vec::new();
        let read = pipe.read_to_end(&mut said).map(|_| said);
        let _ = done.send(read);
    });
    let Ok(said) = ended.recv_timeout(limit) else {
        child.kill().unwrap();
        let said = ended.recv_timeout(Duration::from_secs(5)).expect("a stopped child closes its stderr").unwrap();
        child.wait().unwrap();
        let args: Vec<_> = command.get_args().take(4).map(|a| a.to_string_lossy()).collect();
        let envs: Vec<_> = command.get_envs().map(|(k, v)| format!("{}={}", k.to_string_lossy(), v.unwrap_or_default().to_string_lossy())).collect();
        panic!("{} with {} did not end within {limit:?} and was stopped. It said: {:?}", args.join(" "), envs.join(" "), String::from_utf8_lossy(&said));
    };
    Output { status: child.wait().unwrap(), stdout: Vec::new(), stderr: said.unwrap() }
}

fn run(rt: &str, wl: &str, measure_s: &str, knobs: &str) -> (Output, Option<serde_json::Value>) {
    run_within(CHILD_LIMIT, rt, wl, measure_s, knobs)
}

fn run_within(limit: Duration, rt: &str, wl: &str, measure_s: &str, knobs: &str) -> (Output, Option<serde_json::Value>) {
    let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
    let out = std::env::temp_dir().join(format!("order-{rt}-{wl}-{}-{:?}.json", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_file(&out);
    let mut child = Command::new(env!("CARGO_BIN_EXE_order_burst"));
    let o = output(child.args([rt, wl, "0.1", measure_s, out.to_str().unwrap()]).envs([("ARL_KNOBS", knobs)]), limit);
    let j = std::fs::read_to_string(&out).ok().map(|t| serde_json::from_str(&t).unwrap());
    let _ = std::fs::remove_file(&out);
    (o, j)
}

fn good(rt: &str, wl: &str, measure_s: &str, knobs: &str) -> Option<serde_json::Value> {
    let (o, j) = run(rt, wl, measure_s, knobs);
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    if o.status.code() == Some(3) {
        eprintln!("NOT RUN here: {rt}: {err}");
        return None;
    }
    assert!(o.status.success(), "{rt} {knobs} {wl}: {err}");
    j
}

/// Messages for 40 s, and a limit of 2 s. With no limit the child ends well after 40 s, and then this test fails.
#[test]
fn a_child_that_does_not_end_is_stopped_and_named_and_the_next_one_runs() {
    let knobs = r#"{"buffered":true}"#;
    let failed = std::panic::catch_unwind(|| run_within(Duration::from_secs(2), "tokio", "order-burst-8x10", "40", knobs));
    let failed = failed.expect_err("the child ran for its 40 s");
    let says = failed.downcast_ref::<String>().expect("a message");
    for part in ["tokio order-burst-8x10 0.1 40 with ", knobs, "did not end within 2s"] {
        assert!(says.contains(part), "no {part:?} in: {says}");
    }
    good("plain", "order-calm", "0.1", "{}").expect("the turn is free again");
}

/// (name, runtime, settings) of the trials file, without the CPU numbers of the measured host.
fn trials() -> Vec<(String, String, String)> {
    trials_of("configs/order-burst/trials")
}

/// The trials of docs/rt2-next-registration.md whose runtime and settings the first file does not have: one of each.
fn next_trials() -> Vec<(String, String, String)> {
    let mut seen: Vec<(String, String)> = trials().into_iter().map(|t| (t.1, t.2)).collect();
    let mut v = Vec::new();
    for t in trials_of("configs/rt2/next-order.trials") {
        if !seen.contains(&(t.1.clone(), t.2.clone())) {
            seen.push((t.1.clone(), t.2.clone()));
            v.push(t);
        }
    }
    v
}

fn trials_of(file: &str) -> Vec<(String, String, String)> {
    let text = std::fs::read_to_string(format!("{}/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut v = Vec::new();
    for l in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let f: Vec<&str> = l.split('|').collect();
        let knobs = f[3].split(';').find_map(|e| e.strip_prefix("ARL_KNOBS=")).unwrap_or("{}");
        let mut k: serde_json::Map<String, serde_json::Value> = serde_json::from_str(knobs).unwrap();
        k.remove("pin_core");
        if f[2] != "rt2" || cfg!(feature = "rt2") {
            v.push((f[0].into(), f[2].into(), serde_json::Value::Object(k).to_string()));
        }
    }
    v
}

/// From one burst to the next, in every flood and in every control (`BURST_PERIOD_NS` of the exchange).
const PERIOD_NS: u64 = 16_000_000;

/// Trials that ask their sockets after every message, 6,400 times in a burst of 32x200, so a shared machine may not read that burst before the
/// next one comes. In that one flood their feeds' delay says how fast the machine is: it is printed and not judged. What stays unchecked is a
/// reader that holds messages back in these two trials at 32x200 only. Every other workload is judged for them, and 32x200 is judged for the
/// other trials that read through the same reader.
const SLOW_AT_32X200: [&str; 2] = ["compio-buffered-first-ev1", "smol-buffered-first"];

/// And in the next round no trial holds a burst back until the next one is due. A reader that keeps messages which have arrived until more
/// come is late by whole periods in every run, and the table then has no figure for its trial. A busy machine is late now and then, so a late
/// run is made again, and one good run of five is enough.
#[test]
#[allow(clippy::explicit_write)] // eprintln! would be captured, and the log of a green run is to show the delays too
fn every_trial_sends_every_order_and_reads_every_feed() {
    use std::io::Write;
    let (all, next) = (trials(), next_trials());
    // Every row of the next round, by its runtime and settings: the first file has some of them under the same or another name.
    let round = trials_of("configs/rt2/next-order.trials");
    let slow = SLOW_AT_32X200.map(|s| round.iter().find(|t| t.0 == s).unwrap_or_else(|| panic!("{s} has an exception and is no trial")));
    let (mut judged, mut held) = (Vec::new(), Vec::new());
    assert!(all.len() >= 14, "{} trials", all.len());
    // Five buffered twins and their asked-first forms, but tokio's plain one is in the first file; tokio and compio with the driver asked each
    // turn; and with rt2 its asked-first form, no read ahead, and two sizes of the planted fault.
    assert!(next.len() >= if cfg!(feature = "rt2") { 15 } else { 11 }, "{} new trials", next.len());
    for (name, rt, knobs) in all.into_iter().chain(next) {
        for (wl, feeds, orders, messages) in [
            ("order-calm", 8, 100, 800),
            // One burst each 16 ms, in every flood and in every control.
            ("order-alone-10", 8, 25, 250),
            ("order-alone-200", 8, 25, 5_000),
            ("order-alone-64x10", 64, 25, 250),
            ("order-alone-32x200", 32, 25, 5_000),
            ("order-burst-8x10", 8, 25, 2_000),
            ("order-burst-32x10", 32, 25, 8_000),
            ("order-burst-64x10", 64, 25, 16_000),
            ("order-burst-32x200", 32, 25, 160_000),
        ] {
            let Some(j) = good(&rt, wl, "0.4", &knobs) else { continue };
            assert_eq!(j["count"], orders, "{name} {wl}");
            assert_eq!(j["order_feeds"], feeds, "{name} {wl}");
            assert_eq!(j["order_feed_messages"], messages, "{name} {wl}");
            assert!(j["order_feed_kept_up_pct"].as_f64().unwrap() > 0.0, "{name} {wl}");
            let (p99, max) = (j["order_feed_delay_p99_ns"].as_u64().unwrap(), j["order_feed_delay_max_ns"].as_u64().unwrap());
            assert!(p99 > 0 && max >= p99, "{name} {wl}: p99 {p99} ns, at most {max} ns");
            let from_sent = j["order_from_sent_p50_ns"].as_u64().unwrap();
            assert!(from_sent > 0 && j["p50"].as_u64().unwrap() >= from_sent, "{name} {wl}: a message is never sent before its time");
            let same = |t: &(String, String, String)| (&t.1, &t.2) == (&rt, &knobs);
            // These two workloads are not in the next round.
            if !round.iter().any(same) || ["order-alone-200", "order-burst-32x10"].contains(&wl) {
                continue;
            }
            if wl == "order-burst-32x200" && slow.iter().any(|t| same(t)) {
                writeln!(std::io::stderr(), "HELD {name} {wl}: a burst was read at most {max} ns after it was due, not judged").unwrap();
                continue;
            }
            let mut worst = vec![max];
            while worst.len() < 5 && worst.last() >= Some(&PERIOD_NS) {
                worst.push(good(&rt, wl, "0.4", &knobs).expect("it ran before")["order_feed_delay_max_ns"].as_u64().unwrap());
            }
            writeln!(std::io::stderr(), "HELD {name} {wl}: a burst was read at most {worst:?} ns after it was due").unwrap();
            if worst.last() >= Some(&PERIOD_NS) {
                held.push(format!("{name} {wl}: {worst:?} ns"));
            }
            judged.push((rt.clone(), knobs.clone()));
        }
    }
    assert!(held.is_empty(), "a burst was not read before the next one was due, in every run:\n{}", held.join("\n"));
    // A row that no run stood for would be left out without a word. Only a kernel without io_uring may leave some out.
    for (name, rt, knobs) in round.iter().filter(|t| ["tokio", "smol", "plain", "plain-held"].contains(&t.1.as_str())) {
        assert!(judged.contains(&(rt.clone(), knobs.clone())), "{name} was not judged");
    }
}

/// How many other feeds had unread messages when a marked message was taken. Without such a queue nothing can hold an order back, and a
/// flood in which no delay shows would say nothing. Every trial is looked at before the test fails, so that its message names all of them.
#[test]
#[allow(clippy::explicit_write)] // eprintln! would be captured, and the log of a green run is to show the queues too
fn in_a_flood_other_feeds_are_waiting_when_the_marked_message_is_taken() {
    use std::io::Write;
    let (mut one_thread, mut wrong) = (0, Vec::new());
    for (name, rt, knobs) in trials() {
        // (feeds that wait at half of the marks, p50 from the hand-over)
        let queue = |wl: &str, feeds: u64, measure_s: &str| {
            let j = good(&rt, wl, measure_s, &knobs)?;
            let orders: Vec<u64> = serde_json::from_value(j["order_waiting_feeds"].clone()).unwrap_or_else(|e| panic!("{name} {wl}: no record of the queue: {e}"));
            assert_eq!((orders.len() as u64, orders.iter().sum::<u64>()), (feeds, j["count"].as_u64().unwrap()), "{name} {wl}: one entry per order");
            let (half, delay) = (j["order_waiting_feeds_p50"].as_u64().unwrap(), j["order_from_sent_p50_ns"].as_u64().unwrap());
            writeln!(
                std::io::stderr(),
                "QUEUE {name} {wl}: half of the marks found {half} or more of {} other feeds waiting, {} found none, p50 {delay} ns",
                feeds - 1,
                orders[0]
            )
            .unwrap();
            assert!(!wl.starts_with("order-alone") || orders[0] == orders.iter().sum::<u64>(), "{name} {wl}: the other feeds are silent");
            Some((half, delay))
        };
        for (wl, feeds, control, control_feeds) in FLOODS {
            // 50 orders with one feed, 100 in the flood.
            let (Some((_, one_feed)), Some((half, delay))) = (queue(control, control_feeds, "0.8"), queue(wl, feeds, "1.6")) else { continue };
            // With several threads the other feeds can be read at the same time.
            if knobs.contains("multi_thread") {
                continue;
            }
            // The limit of the table: a quarter of the other feeds. The two of READ_THE_OTHERS_FIRST may miss it, because the queue was there and
            // is gone when the marked message is taken. What such a queue leaves behind is the wait of the order, which one feed alone does not have.
            let queued = half * 4 >= feeds - 1 || READ_THE_OTHERS_FIRST.contains(&name.as_str()) && delay > 2 * one_feed;
            if !queued {
                wrong.push(format!("NO QUEUE {name} {wl}: {half} of {} feeds, {delay} ns against {one_feed} ns with one feed", feeds - 1));
            }
            one_thread += 1;
        }
    }
    assert!(wrong.is_empty(), "{} of {one_thread} floods:\n{}", wrong.len(), wrong.join("\n"));
    assert!(one_thread >= FLOODS.len() * 5, "{one_thread} floods were looked at");
}

/// The other side of the queue test: a feed that has not been sent its message yet does not wait. With one message each 0.5 ms the program
/// has read the last one long before the next.
#[test]
fn without_a_flood_no_other_feed_is_waiting() {
    for rt in ["plain", "tokio"] {
        let j = good(rt, "order-calm", "1", "{}").unwrap();
        assert_eq!(j["order_waiting_feeds_p50"], 0, "{rt}: {}", j["order_waiting_feeds"]);
    }
}

/// rt2 takes all that waits on a socket with one call. `buffered` gives every rival the same. In a burst of 200 messages that is one call in
/// place of 200, so the program needs far less CPU time. If the setting did nothing, the two would need the same.
/// In each runtime one `if` decides for both forms, so the asked-first one is looked at for tokio only.
#[test]
#[allow(clippy::explicit_write)]
fn a_buffered_rival_needs_far_less_cpu_time_for_a_burst() {
    use std::io::Write;
    let mut wrong = Vec::new();
    for rt in ["tokio", "smol", "glommio", "monoio", "compio"] {
        let cpu_ms = |knobs: &str| {
            let mut v = (0..3).map(|_| good(rt, "order-burst-32x200", "1", knobs)?["cpu_ms"].as_u64()).collect::<Option<Vec<u64>>>()?;
            v.sort_unstable();
            Some(v[1])
        };
        let forms = [("{}", r#"{"buffered":true}"#), (r#"{"urgent":"biased"}"#, r#"{"buffered":true,"urgent":"biased"}"#)];
        for (without, with) in forms.into_iter().take(if rt == "tokio" { 2 } else { 1 }) {
            let (Some(one_each), Some(buffered)) = (cpu_ms(without), cpu_ms(with)) else { continue };
            writeln!(std::io::stderr(), "CPU {rt} {without}: {one_each} ms, {with}: {buffered} ms").unwrap();
            if buffered * 2 >= one_each {
                wrong.push(format!("{rt} {with}: {buffered} ms of CPU time, against {one_each} ms with a call for each message"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Both delays can be read again after the run at any percentile.
#[test]
fn the_record_keeps_both_histograms() {
    let j = good("plain", "order-alone-10", "0.4", "{}").unwrap();
    for k in ["hist_base64_v2", "order_from_sent_hist_base64_v2"] {
        assert!(j[k].as_str().is_some_and(|h| h.starts_with("HISTE")), "{k}: {}", j[k]);
    }
}

/// The CPUs on the core of `cpu`, as the kernel writes them.
fn core(cpu: usize) -> String {
    std::fs::read_to_string(format!("/sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list")).unwrap()
}

/// The CPUs next to the exchange's, on the same cores, are nobody's: a runtime with a thread per CPU would otherwise be the only one to run there.
#[test]
fn no_thread_of_the_program_shares_a_core_with_the_exchange() {
    let n = std::thread::available_parallelism().unwrap().get();
    // The first CPU of the first two cores. On a host with two cores that leaves nothing for the program, which is refused.
    let first: Vec<usize> = (0..n).filter(|&c| (0..c).all(|d| core(c) != core(d))).collect();
    if first.len() < 2 {
        return eprintln!("NOT RUN here: {} core", first.len());
    }
    let (cpus, err) = placed(r#"{"multi_thread":true}"#, &format!("{},{}", first[0], first[1]));
    if first.len() == 2 {
        assert!(cpus.is_none() && err.contains("ARL_ORDER_CPUS"), "{cpus:?} {err}");
        return;
    }
    let cpus = cpus.unwrap_or_else(|| panic!("{err}"));
    assert!(!cpus.is_empty() && cpus.iter().all(|&c| first[..2].iter().all(|&x| core(c) != core(x))), "exchange on {:?}, program on {cpus:?}", &first[..2]);
}

/// `pin_core` goes past the rule above, so it has a check of its own.
#[test]
fn a_pin_on_a_core_of_the_exchange_is_refused_and_one_beside_it_runs() {
    let mut cpus: Vec<usize> = (0..std::thread::available_parallelism().unwrap().get()).collect();
    // CPUs of one core side by side: with two on a core the exchange gets one whole core, and a host with two cores is enough.
    cpus.sort_by_key(|&c| (core(c), c));
    let [a, b, ..] = cpus[..] else { return eprintln!("NOT RUN here: one CPU") };
    let (taken, free): (Vec<usize>, Vec<usize>) = cpus.iter().partition(|&&c| [a, b].iter().any(|&x| core(x) == core(c)));
    let Some(&beside) = free.first() else { return eprintln!("NOT RUN here: no core beside the exchange") };
    let exchange = format!("{a},{b}");
    for c in taken {
        let (ran_on, err) = placed(&format!(r#"{{"pin_core":{c}}}"#), &exchange);
        assert!(ran_on.is_none() && err.contains(&format!("refused: pin_core {c} is on the core of")), "exchange on {exchange}, pin_core {c}: {ran_on:?} {err}");
    }
    let (ran_on, err) = placed(&format!(r#"{{"pin_core":{beside}}}"#), &exchange);
    assert_eq!(ran_on, Some(vec![beside]), "exchange on {exchange}: {err}");
}

/// The two CPUs of the exchange, every CPU on their cores, and one for the runtime with at least one more beside it.
fn layout() -> Option<([usize; 2], Vec<usize>, usize)> {
    let mut cpus: Vec<usize> = (0..std::thread::available_parallelism().unwrap().get()).collect();
    cpus.sort_by_key(|&c| (core(c), c));
    let [a, b, ..] = cpus[..] else { return None };
    let (taken, free): (Vec<usize>, Vec<usize>) = cpus.iter().partition(|&&c| [a, b].iter().any(|&x| core(x) == core(c)));
    let [pin, _, ..] = free[..] else { return None };
    Some(([a, b], taken, pin))
}

/// The record names the threads that were there after the last message, so a reader sees where smol's own could run. It has the idle states of
/// the three measured CPUs too; a machine that shows none has three empty lists.
#[test]
fn the_record_lists_the_threads_and_the_idle_states_of_the_measured_cpus() {
    let Some(([a, b], taken, pin)) = layout() else { return eprintln!("NOT RUN here: it needs two CPUs beside the exchange") };
    // rt2 needs its feature; every runtime is looked at, so that the log says which threads each one leaves
    let mut all = vec!["plain", "tokio", "smol", "glommio", "monoio", "compio"];
    if cfg!(feature = "rt2") {
        all.push("rt2");
    }
    for rt in all {
        let out = std::env::temp_dir().join(format!("order-threads-{rt}-{}.json", std::process::id()));
        let o = {
            let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
            let mut child = Command::new(env!("CARGO_BIN_EXE_order_burst"));
            child.args([rt, "order-calm", "0.1", "0.5", out.to_str().unwrap()]);
            output(child.envs([("ARL_ORDER_CPUS", format!("{a},{b}")), ("ARL_KNOBS", format!(r#"{{"pin_core":{pin}}}"#))]), CHILD_LIMIT)
        };
        if o.status.code() == Some(3) {
            eprintln!("NOT RUN here: {rt}");
            continue;
        }
        assert!(o.status.success(), "{rt}: {}", String::from_utf8_lossy(&o.stderr));
        let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let _ = std::fs::remove_file(&out);
        let (threads, idle) = (j["order_threads"].as_array().unwrap(), j["order_idle"].as_object().unwrap());
        eprintln!("RECORD {rt}, runtime on {pin}, exchange on {a},{b}: {threads:?} {idle:?}");
        let mut measured = [a, b, pin].map(|c| c.to_string());
        measured.sort_unstable();
        let mut of: Vec<_> = idle.keys().cloned().collect();
        of.sort_unstable();
        assert_eq!(of, measured, "{rt}: idle states");
        assert!(idle.values().all(serde_json::Value::is_array), "{rt}: {idle:?}");
        let main: Vec<_> = threads.iter().filter(|t| t["main"] == true).collect();
        assert_eq!(main.len(), 1, "{rt}: {threads:?}");
        assert!(threads.iter().all(|t| t["last_cpu"].is_u64() && t["run_ns"].is_u64() && t["wait_ns"].is_u64()), "{rt}: {threads:?}");
        assert!(main[0]["run_ns"].as_u64().unwrap() > 0, "{rt}: {threads:?}");
        // glommio runs on a thread of its own, and that one is gone when the program ends. All others run on the main thread.
        let runtime: Vec<_> = threads.iter().filter(|t| t["runtime"] == true).collect();
        assert_eq!(runtime.len(), 1, "{rt}: the threads marked as the runtime's: {threads:?}");
        assert_eq!(runtime[0]["main"] == true, rt != "glommio", "{rt}: {threads:?}");
        assert_eq!(runtime[0]["cpus"], pin.to_string(), "{rt}: {threads:?}");
        assert!(runtime[0]["run_ns"].as_u64().unwrap() > 0, "{rt}: {threads:?}");
        if rt == "smol" {
            for helper in ["smol-", "async-io"] {
                let on: Vec<_> =
                    threads.iter().filter(|t| t["name"].as_str().unwrap().starts_with(helper)).map(|t| kernel_list(t["cpus"].as_str().unwrap())).collect();
                assert!(!on.is_empty(), "no thread {helper}: {threads:?}");
                assert!(on.iter().flatten().all(|c| *c != pin && !taken.contains(c)), "{helper} may run on {on:?}: {threads:?}");
            }
        }
    }
}

/// The time of a helper thread on the runtime's CPU would count as delay of its orders, and on the exchange's as delay of the exchange.
/// Here smol's threads are seen from outside while messages run.
#[test]
fn the_helper_threads_of_smol_stay_off_the_cpus_of_the_runtime_and_the_exchange() {
    let Some(([a, b], taken, pin)) = layout() else { return eprintln!("NOT RUN here: it needs two CPUs beside the exchange") };
    let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
    for urgent in ["", r#","urgent":"priority""#, r#","urgent":"biased""#] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_order_burst"))
            .args(["smol", "order-calm", "0.1", "600", "/dev/null"])
            .envs([("ARL_ORDER_CPUS", format!("{a},{b}")), ("ARL_KNOBS", format!(r#"{{"pin_core":{pin}{urgent}}}"#))])
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let ended = child.try_wait().unwrap();
        let mut threads = Vec::new();
        for t in std::fs::read_dir(format!("/proc/{}/task", child.id())).into_iter().flatten().flatten() {
            let s = std::fs::read_to_string(t.path().join("status")).unwrap_or_default();
            let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or_default().trim().to_string();
            threads.push((get("Name:"), get("Cpus_allowed_list:")));
        }
        let _ = child.kill();
        child.wait().unwrap();
        eprintln!("THREADS runtime on {pin}, exchange on {a},{b}: {threads:?}");
        assert!(ended.is_none() && threads.iter().any(|t| t.1 == pin.to_string()), "{ended:?} {threads:?}");
        for helper in ["smol-", "async-io"] {
            let on: Vec<_> = threads.iter().filter(|t| t.0.starts_with(helper)).map(|t| kernel_list(&t.1)).collect();
            assert!(!on.is_empty(), "no thread {helper}: {threads:?}");
            assert!(on.iter().flatten().all(|c| *c != pin && !taken.contains(c)), "{helper} may run on {on:?}: {threads:?}");
        }
    }
}

/// `0-2,5` as the kernel writes it.
fn kernel_list(list: &str) -> Vec<usize> {
    let ends = list.split(',').map(|r| r.split_once('-').unwrap_or((r, r)));
    ends.flat_map(|(a, b)| a.parse::<usize>().unwrap()..=b.parse().unwrap()).collect()
}

/// The CPUs that the program may use, as the record has them.
fn placed(knobs: &str, exchange: &str) -> (Option<Vec<usize>>, String) {
    let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
    let out = std::env::temp_dir().join(format!("order-cpus-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let mut child = Command::new(env!("CARGO_BIN_EXE_order_burst"));
    child.args(["tokio", "order-calm", "0.1", "0.1", out.to_str().unwrap()]);
    let o = output(child.envs([("ARL_KNOBS", knobs), ("ARL_ORDER_CPUS", exchange)]), CHILD_LIMIT);
    let j = std::fs::read_to_string(&out).ok().map(|t| serde_json::from_str::<serde_json::Value>(&t).unwrap());
    let _ = std::fs::remove_file(&out);
    (j.map(|j| serde_json::from_value(j["order_program_cpus"].clone()).expect("the record names the CPUs")), String::from_utf8_lossy(&o.stderr).into_owned())
}

/// From the hand-over, as in the ratio of the table: on a busy host the exchange itself is late, for both programs alike.
fn median_p50(rt: &str, wl: &str) -> u64 {
    let mut v: Vec<u64> = (0..5).map(|_| good(rt, wl, "1", "{}").unwrap()["order_from_sent_p50_ns"].as_u64().unwrap()).collect();
    v.sort_unstable();
    v[2]
}

/// The planted case. Medians, and far apart, so that a busy host does not decide it.
/// plain-held keeps an order for one turn over its feeds that finds nothing. With 8 silent feeds that is short; with 64 it took over 100 us, so there
/// its flood must be far above its control, and the control is not set beside plain's.
#[test]
fn an_order_held_behind_the_feeds_is_slower_and_one_sent_at_once_is_not() {
    for control in ["order-alone-10", "order-alone-200"] {
        let (now, held) = (median_p50("plain", control), median_p50("plain-held", control));
        assert!(held < 3 * now, "{control}: no flood, so nothing holds the order: {held} against {now} ns");
    }
    for (wl, _, control, _) in FLOODS {
        let (now_alone, held_alone) = (median_p50("plain", control), median_p50("plain-held", control));
        let (now, held) = (median_p50("plain", wl), median_p50("plain-held", wl));
        eprintln!("{wl}: at once {now} ns, held {held} ns; {control}: {now_alone} and {held_alone} ns");
        assert!(held > 2 * now, "{wl}: held {held} ns, at once {now} ns");
        assert!(held > 2 * held_alone, "{wl}: held {held} ns, against {held_alone} ns in {control}: the flood holds the order, not the open feeds");
        assert!(now < 3 * now_alone, "{wl}: sent at once, {now} ns, against {now_alone} ns with one feed");
    }
}

/// `turn`: the other feeds hand the thread back after each message, so the marked feed is asked while most of them still wait. Without it a
/// buffered runtime with no share of calls reads every feed to its end in one poll, and the marked one is asked after them.
/// How many messages go before the marked one is still each runtime's own: it sees the marked feed only when it next looks at its sockets.
/// The most that its source allows, from the constant that decides it, doubled for a look that comes just before the release.
#[test]
#[allow(clippy::explicit_write)] // eprintln! would be captured, and the log of a green run is to show the counts too
fn with_a_turn_the_marked_feed_is_asked_while_the_others_still_wait() {
    use std::io::Write;
    let mut wrong = Vec::new();
    for (name, rt, knobs) in next_trials().into_iter().filter(|t| t.2.contains(r#""turn":true"#)) {
        let Some(j) = good(&rt, "order-burst-32x200", "0.4", &knobs) else { continue };
        let waiting = j["order_waiting_feeds_p50"].as_u64().unwrap();
        assert!(waiting >= 8, "{name}: at half of the orders {waiting} of 31 other feeds were waiting");
        let [p50, p99, max] = ["p50", "p99", "max"].map(|q| j[format!("order_foreign_messages_{q}")].as_u64().unwrap());
        assert!(p50 <= p99 && p99 <= max, "{name}: {p50}, {p99}, {max}");
        writeln!(std::io::stderr(), "{name}: {p50} messages of other feeds before half of the orders, {max} before the worst").unwrap();
        let most = match (rt.as_str(), knobs.contains("event_interval")) {
            ("smol", _) | (_, true) => 1,
            ("monoio", _) => 3,
            ("rt2", _) => 32,
            ("tokio" | "compio", _) => 61,
            // glommio looks again when no feed that it knows to be readable has anything left. Each has 200, and how many it knows is a
            // matter of timing (2 to 6 so far), so no constant bounds it: the check of the waiting feeds above is the one for it.
            _ => continue,
        };
        // Every order, not half of them: without its turn monoio had 0 before half of the orders and 2,601 before the worst.
        if max > 2 * most {
            wrong.push(format!("{name}: {max} messages before the worst order, at most {most} expected"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The count of other feeds' messages where the answer is known, and none where the program can have several threads.
#[test]
fn the_messages_of_other_feeds_before_an_order_are_in_the_record() {
    let count = |rt: &str, wl: &str, knobs: &str| good(rt, wl, "0.4", knobs).map(|j| j["order_foreign_messages_p50"].clone());
    // The other feeds are silent, or a message is alone in the program.
    for wl in ["order-alone-32x200", "order-calm"] {
        assert_eq!(count("plain", wl, "{}"), Some(0.into()), "{wl}");
    }
    // A task for each feed: some of the others come first, and never more than there are.
    let one = count("tokio", "order-burst-32x200", "{}").unwrap().as_u64().unwrap();
    assert!((1..=31 * 200).contains(&one), "{one}");
    assert_eq!(count("tokio", "order-burst-32x200", r#"{"multi_thread":true}"#), Some(serde_json::Value::Null));
}

/// The planted fault of the before-and-after scorer keeps every order back for at least its time.
#[test]
fn the_planted_wait_is_in_every_order() {
    if !cfg!(feature = "rt2") {
        return;
    }
    let Some(j) = good("rt2", "order-calm", "0.4", r#"{"plant_order_ns":300000}"#) else { return };
    let p50 = j["order_from_sent_p50_ns"].as_u64().unwrap();
    assert!(p50 >= 300_000, "an order left {p50} ns after its message, with 300,000 ns planted");
}

#[test]
fn what_a_runtime_does_not_have_is_refused() {
    for (rt, knobs, says) in [
        ("compio", r#"{"urgent":"latency"}"#, "compio has no"),
        ("glommio", r#"{"urgent":"priority"}"#, "glommio has no"),
        ("smol", r#"{"buffered":true,"turn":true}"#, "turn goes with biased only"),
        ("tokio", r#"{"plant_order_ns":1000}"#, "unsupported setting plant_order_ns"),
        ("tokio", r#"{"urgent":"latency"}"#, "tokio has no"),
        ("tokio", r#"{"urgnt":"biased"}"#, "unsupported setting urgnt"),
        ("tokio", r#"{"pin_core":0}"#, "ARL_ORDER_CPUS"),
        ("tokio", r#"{"buffered":1}"#, "unsupported value buffered"),
        ("tokio", r#"{"buffered":true,"multi_thread":true}"#, "goes with no other setting"),
        ("smol", r#"{"buffered":1}"#, "unsupported value buffered"),
        ("nothing", "{}", "no runtime nothing"),
    ] {
        let (o, j) = run(rt, "order-calm", "0.1", knobs);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "{rt} {knobs}: {err}");
        assert!(j.is_none() && err.contains(says), "{rt} {knobs}: {err}");
    }
    for wl in ["order-burst-9x10", "order-burst-32", "order-burst-8x200", "order-alone", "order-alone-32x10"] {
        assert_eq!(run("plain", wl, "0.1", "{}").0.status.code(), Some(2), "{wl}");
    }
}
