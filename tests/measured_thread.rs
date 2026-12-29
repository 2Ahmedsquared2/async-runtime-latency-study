//! Where the measured code of tokio and smol runs with `pin_core`, `current_thread` and `local_executor`, seen from outside in /proc.
//! Expected: exactly one thread on the core of `pin_core`, and it is the measured one; no other busy thread may use that core;
//! a kept-awake current_thread runtime does not sleep; with `local_executor` smol's own pool has nothing to do.
#![cfg(target_os = "linux")]
use serde_json::Value;
use std::process::{Command, Output, Stdio};
use std::sync::{atomic::{AtomicU64, Ordering::Relaxed}, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const DRIVEN: &str = r#""flavor":"multi_thread","worker_threads":1,"driven":true"#;
const CURRENT: &str = r#""flavor":"current_thread""#;

#[derive(Debug)]
struct Thread { main: bool, name: String, cpus: Vec<usize>, sleeps: u64 }

/// `0-2,5` as the kernel writes it.
fn cpus(list: &str) -> Vec<usize> {
    let ends = list.split(',').map(|r| r.split_once('-').unwrap_or((r, r)));
    ends.flat_map(|(a, b)| a.parse::<usize>().unwrap()..=b.parse().unwrap()).collect()
}
fn field(status: &str, key: &str) -> String { status.lines().find_map(|l| l.strip_prefix(key)).unwrap().trim().to_string() }

/// The last CPU of this process: `pinned` would take the first one, so the two cannot be mixed up.
fn core() -> usize {
    let all = cpus(&field(&std::fs::read_to_string("/proc/self/status").unwrap(), "Cpus_allowed_list:"));
    assert!(all.len() > 1, "needs two CPUs, has {all:?}");
    all[all.len() - 1]
}

fn threads(pid: u32) -> Vec<Thread> {
    let tasks = std::fs::read_dir(format!("/proc/{pid}/task")).unwrap().flatten();
    tasks.map(|e| {
        let s = std::fs::read_to_string(e.path().join("status")).unwrap();
        Thread { main: e.file_name().to_string_lossy() == pid.to_string(), name: field(&s, "Name:"),
            cpus: cpus(&field(&s, "Cpus_allowed_list:")), sleeps: field(&s, "voluntary_ctxt_switches:").parse().unwrap() }
    }).collect()
}

/// The program, its record, and the turn to run it: hold that until the run has ended. Every test here takes the same last CPU and cargo runs
/// them in parallel. A runtime that never sleeps loses half of that CPU to another one there, and then its samples hold the other's time slices.
fn command(rt: &str, wl: &str, secs: &str, env: &[(&str, &str)]) -> (Command, std::path::PathBuf, MutexGuard<'static, ()>) {
    static N: AtomicU64 = AtomicU64::new(0);
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let f = std::env::temp_dir().join(format!("measured-thread-{}-{}.json", std::process::id(), N.fetch_add(1, Relaxed)));
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    c.args([rt, wl, "0.1", secs, f.to_str().unwrap()]).env_remove("ARL_KNOBS").envs(env.iter().copied());
    (c, f, turn)
}
fn take(o: Output, f: &std::path::Path, what: &str) -> Value {
    assert!(o.status.success(), "{what}: {}", String::from_utf8_lossy(&o.stderr));
    let v = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    let _ = std::fs::remove_file(f);
    v
}
fn record(rt: &str, wl: &str, knobs: &str) -> Value {
    let (mut c, f, _turn) = command(rt, wl, "0.5", &[("ARL_KNOBS", knobs)]);
    take(c.output().unwrap(), &f, &format!("{rt}/{wl} {knobs}"))
}
/// The threads of a run in its middle, and its record.
fn watch(rt: &str, wl: &str, env: &[(&str, &str)]) -> (Vec<Thread>, Value) {
    let (mut c, f, _turn) = command(rt, wl, "1.5", env);
    let c = c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(900));
    let t = threads(c.id());
    (t, take(c.wait_with_output().unwrap(), &f, &format!("{rt}/{wl} {env:?}")))
}

#[test]
fn pin_core_holds_the_worker_that_runs_the_driven_body() {
    let core = core();
    for more in ["", r#","spinner_us":"forever""#] {
        for wl in ["spawn", "wake", "timer1ms", "echo64"] {
            let k = format!(r#"{{{DRIVEN},"pin_core":{core}{more}}}"#);
            let (t, v) = watch("tokio-knob", wl, &[("ARL_KNOBS", &k)]);
            let on: Vec<_> = t.iter().filter(|t| t.cpus == [core]).collect();
            assert!(on.len() == 1 && !on[0].main && on[0].name.starts_with("tokio-r"), "{wl} {k}: {t:?}");
            // The main thread only waits for the worker. The notifier of `wake` must stay off the core.
            assert!(t.iter().all(|t| t.main || t.cpus == [core] || !t.cpus.contains(&core)), "{wl} {k}: {t:?}");
            assert_eq!((&v["position"], &v["knobs"]["pin_core"]), (&"worker".into(), &core.into()), "{v}");
        }
    }
}

#[test]
fn pin_core_holds_the_thread_of_current_thread() {
    let core = core();
    for more in ["", r#","spinner_us":"forever""#] {
        for wl in ["spawn", "wake", "timer1ms", "echo64"] {
            let k = format!(r#"{{{CURRENT},"pin_core":{core}{more}}}"#);
            let (t, v) = watch("tokio-knob", wl, &[("ARL_KNOBS", &k)]);
            assert!(t.iter().all(|t| if t.main { t.cpus == [core] } else { !t.cpus.contains(&core) }), "{wl} {k}: {t:?}");
            // `wake` has its notifier, the others have the measured thread alone.
            assert_eq!(t.len(), if wl == "wake" { 2 } else { 1 }, "{wl} {k}: {t:?}");
            assert_eq!((&v["position"], &v["knobs"]["pin_core"]), (&"block_on".into(), &core.into()), "{v}");
        }
    }
}

/// Voluntary switches only: a busy machine adds involuntary ones, so the bound holds there too.
#[test]
fn current_thread_kept_awake_does_not_sleep() {
    let sleeps = |v: &Value| (v["measured_thread_vcsw"].as_u64().unwrap(), v["count"].as_u64().unwrap());
    let (s, n) = sleeps(&record("tokio-knob", "timer1ms", &format!("{{{CURRENT}}}")));
    assert!(s >= n / 2, "without the spinner it sleeps for each timer: {s} of {n}");
    // In `wake` the notifier can hold a lock that this thread wants. In 48 runs on GitHub's machines an awake thread slept in 0 to 13%
    // of the samples, and in 24 runs one without the spinner in 99.8% or more.
    for (wl, timer, one_in) in [("timer1ms", "", 10), ("timer1ms", r#","timer":"timerfd""#, 10), ("wake", "", 2), ("echo64", "", 10)] {
        let v = record("tokio-knob", wl, &format!(r#"{{{CURRENT},"spinner_us":"forever"{timer}}}"#));
        let (s, n) = sleeps(&v);
        assert!(n > 100 && s < n / one_in, "{wl}{timer}: slept {s} times in {n} samples");
        if !timer.is_empty() { assert_eq!(v["timerfd_reads"], v["count"], "{v}"); }
    }
}

#[test]
fn local_executor_keeps_the_spawned_tasks_on_the_measured_thread() {
    let core = core();
    let pool = |wl: &str, knobs: &str| {
        let (t, v) = watch("smol", wl, &[("ARL_SMOL_PIN_CORE", &core.to_string()), ("ARL_KNOBS", knobs)]);
        assert!(t.iter().all(|t| if t.main { t.cpus == [core] } else { !t.cpus.contains(&core) }), "{wl} {knobs}: {t:?}");
        let pool: Vec<_> = t.iter().filter(|t| t.name.starts_with("smol-")).collect();
        assert!(!pool.is_empty(), "{t:?}");
        (pool.iter().map(|t| t.sleeps).sum::<u64>(), v)
    };
    for wl in ["spawn", "echo64"] {
        let ((theirs, _), (ours, v)) = (pool(wl, "{}"), pool(wl, r#"{"local_executor":true}"#));
        assert!(theirs > 200, "{wl}: the pool should run each task, it slept {theirs} times");
        assert!(ours < 20, "{wl}: the pool slept {ours} times with local_executor");
        assert!(v["count"].as_u64().unwrap() > 100 && v["knobs"]["local_executor"] == true, "{v}");
    }
    for wl in ["wake", "timer1ms", "timer100us", "echo4k"] {
        assert!(record("smol", wl, r#"{"local_executor":true}"#)["count"].as_u64().unwrap() > 100, "{wl}");
    }
}

/// Refused with exit 2 and no record, and the message has each of the words.
fn refused(rt: &str, wl: &str, knobs: &str, words: &[&str]) {
    let (mut c, f, _turn) = command(rt, wl, "0.1", &[("ARL_KNOBS", knobs)]);
    let o = c.output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "{rt}/{wl} {knobs}: {err}");
    assert!(!f.exists(), "{rt}/{wl} {knobs}: a refused run wrote a record");
    for w in words { assert!(err.contains(w), "{rt}/{wl} {knobs}: no '{w}' in {err}"); }
}

#[test]
fn pin_core_is_refused_where_the_measured_thread_would_not_be_pinned() {
    for (knobs, words) in [
        (format!(r#"{{{DRIVEN},"pin_core":0,"pinned":true}}"#), ["pin_core", "beside pinned"]),
        (format!(r#"{{{DRIVEN},"pin_core":0,"pinned_cores":1}}"#), ["pin_core", "beside pinned_cores"]),
        (format!(r#"{{{CURRENT},"pin_core":0,"pinned_cores":1}}"#), ["pin_core", "beside pinned_cores"]),
        (r#"{"flavor":"multi_thread","worker_threads":1,"pin_core":0}"#.into(), ["pin_core", "needs driven=true"]),
        (r#"{"flavor":"multi_thread","driven":true,"pin_core":0}"#.into(), ["pin_core", "needs worker_threads=1"]),
        (r#"{"flavor":"multi_thread","driven":true,"worker_threads":2,"pin_core":0}"#.into(), ["pin_core", "needs worker_threads=1"]),
        (format!(r#"{{{CURRENT},"pin_core":"0"}}"#), ["pin_core", "unsupported"]),
        // no such CPU: 1023 the kernel refuses, 4096 does not fit its mask
        (format!(r#"{{{CURRENT},"pin_core":1023}}"#), ["could not pin", "1023"]),
        (format!(r#"{{{CURRENT},"pin_core":4096}}"#), ["could not pin", "4096"]),
        (format!(r#"{{{DRIVEN},"pin_core":1023}}"#), ["could not pin", "1023"]),
        (format!(r#"{{{DRIVEN},"pin_core":4096}}"#), ["could not pin", "4096"]),
    ] {
        refused("tokio-knob", "spawn", &knobs, &words);
    }
}

/// smol, compio and monoio with `awake`: the measured thread does not sleep, and it is the pinned one.
#[test]
fn awake_on_every_turn_does_not_sleep() {
    let core = core();
    let sleeps = |v: &Value| (v["measured_thread_vcsw"].as_u64().unwrap(), v["count"].as_u64().unwrap());
    for (rt, way, asleep, awake) in [
        ("smol", "turn", r#"{"local_executor":true}"#.to_string(), r#"{"local_executor":true,"awake":"turn"}"#.to_string()),
        ("smol", "helper", r#"{"local_executor":true}"#.to_string(), r#"{"local_executor":true,"awake":"helper"}"#.to_string()),
        ("compio-knob", "turn", r#"{"event_interval":256}"#.to_string(), format!(r#"{{"event_interval":256,"pin_core":{core},"awake":"turn"}}"#)),
        ("compio-knob", "op", r#"{"event_interval":256}"#.to_string(), format!(r#"{{"event_interval":256,"pin_core":{core},"awake":"op"}}"#)),
        ("monoio-knob", "op", r#"{"timer":"timerfd","coop_taskrun":true}"#.to_string(), format!(r#"{{"timer":"timerfd","coop_taskrun":true,"pin_core":{core},"awake":"op"}}"#)),
        ("monoio-knob", "op-null", r#"{"timer":"timerfd","coop_taskrun":true}"#.to_string(), format!(r#"{{"timer":"timerfd","coop_taskrun":true,"pin_core":{core},"awake":"op-null"}}"#)),
        // Without `timer` this is monoio's own timer.
        ("monoio-knob", "op", "{}".to_string(), format!(r#"{{"pin_core":{core},"awake":"op"}}"#)),
        ("monoio-knob", "op-null", "{}".to_string(), format!(r#"{{"pin_core":{core},"awake":"op-null"}}"#)),
    ] {
        let (s, n) = sleeps(&record(rt, "timer1ms", &asleep));
        assert!(s >= n / 2, "{rt}: without the setting it sleeps for each timer: {s} of {n}");
        // `wake`: the notifier can hold the event's lock when this thread wants it, as in `current_thread_kept_awake_does_not_sleep`.
        // monoio takes wakes in its park and rarely meets that lock: in 240 runs of 2 s each on GitHub's machines at most
        // 73 sleeps in 100,000 samples with `op` and 128 with `op-null`. One in a hundred is almost 8 times the larger.
        let wake = if rt == "monoio-knob" { 100 } else { 2 };
        for (wl, one_in) in [("spawn", 10), ("wake", wake), ("timer1ms", 10), ("timer100us", 10), ("echo64", 10), ("echo4k", 10)] {
            let (t, v) = watch(rt, wl, &[("ARL_SMOL_PIN_CORE", &core.to_string()), ("ARL_KNOBS", &awake)]);
            assert!(t.iter().all(|t| !t.main || t.cpus == [core]), "{rt}/{wl}: {t:?}");
            assert_eq!(v["knobs"]["awake"], way, "{v}");
            let (s, n) = sleeps(&v);
            println!("{rt}/{wl} {way}: slept {s} times in {n} samples, p50 {} ns, p99 {} ns", v["p50"], v["p99"]);
            // Asked after each workload: a loop that sleeps can miss the wake of a spawned task, and then echo64 never ends.
            assert!(n > 100 && s < n / one_in, "{rt}/{wl} {way}: slept {s} times in {n} samples");
        }
    }
}

/// Both values behave alike, so only the open files say which one ran: `op-null` holds `/dev/null` open, `op` does not.
#[test]
fn awake_op_and_op_null_poll_different_files_on_monoio() {
    for (way, expected) in [("op", 0), ("op-null", 1)] {
        let (mut c, f, _turn) = command("monoio-knob", "timer1ms", "1.5", &[("ARL_KNOBS", &format!(r#"{{"awake":"{way}"}}"#))]);
        let c = c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(900));
        // The first three are this process's choice.
        let open = std::fs::read_dir(format!("/proc/{}/fd", c.id())).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().parse::<u32>().unwrap() > 2)
            .filter(|e| std::fs::read_link(e.path()).is_ok_and(|to| to.as_os_str() == "/dev/null")).count();
        take(c.wait_with_output().unwrap(), &f, way);
        assert_eq!(open, expected, "{way}: /dev/null is open {open} times");
    }
}

#[test]
fn awake_is_refused_where_it_does_not_work() {
    for v in [r#""forever""#, "true", "1"] {
        refused("smol", "wake", &format!(r#"{{"local_executor":true,"awake":{v}}}"#), &["unsupported value awake"]);
        refused("compio-knob", "wake", &format!(r#"{{"awake":{v}}}"#), &["unsupported value awake"]);
    }
    refused("smol", "wake", r#"{"awake":"turn"}"#, &["awake", "needs local_executor"]);
    refused("smol", "wake", r#"{"awake":"turn","local_executor":false}"#, &["awake", "needs local_executor"]);
    refused("smol", "wake", r#"{"awake":"turn","spinner_us":"forever"}"#, &["awake beside spinner_us"]);
    refused("smol", "wake", r#"{"local_executor":true,"awake":"op"}"#, &["awake=op", "compio-knob"]);
    refused("smol", "wake", r#"{"local_executor":true,"awake":"op-null"}"#, &["awake=op-null", "a setting of monoio-knob"]);
    refused("compio-knob", "wake", r#"{"awake":"op-null"}"#, &["awake=op-null", "a setting of monoio-knob"]);
    refused("smol", "wake", r#"{"awake":"helper"}"#, &["awake", "needs local_executor"]);
    refused("smol", "wake", r#"{"awake":"helper","spinner_us":"forever"}"#, &["awake beside spinner_us"]);
    refused("smol", "fanout64", r#"{"local_executor":true,"awake":"helper"}"#, &["fanout64"]);
    refused("compio-knob", "wake", r#"{"awake":"helper"}"#, &["awake=helper", "smol"]);
    for way in ["turn", "op"] {
        refused("compio-knob", "wake", &format!(r#"{{"awake":"{way}","spinner_us":"forever"}}"#), &["awake beside spinner_us"]);
        refused("compio-knob", "wake", &format!(r#"{{"awake":"{way}","sqpoll_idle_ms":1}}"#), &["awake beside sqpoll_idle_ms"]);
        refused("compio-knob", "t2o-steady", &format!(r#"{{"awake":"{way}"}}"#), &["awake", "t2o-steady"]);
    }
    for v in [r#""forever""#, r#""null""#, r#""op-nul""#, "true"] { refused("monoio-knob", "wake", &format!(r#"{{"awake":{v}}}"#), &["unsupported value awake"]); }
    for way in ["turn", "helper"] { refused("monoio-knob", "wake", &format!(r#"{{"awake":"{way}"}}"#), &["monoio-knob takes awake=op and awake=op-null only"]); }
    for way in ["op", "op-null"] {
        refused("monoio-knob", "wake", &format!(r#"{{"awake":"{way}","driver":"legacy"}}"#), &[&format!("awake={way} needs driver=uring")]);
        refused("monoio-knob", "timer1ms", &format!(r#"{{"awake":"{way}","timer":"timerfd","spinner_us":1000}}"#), &["awake beside spinner_us"]);
        refused("monoio-knob", "wake", &format!(r#"{{"awake":"{way}","sqpoll_idle_ms":1}}"#), &["awake beside sqpoll_idle_ms"]);
        refused("monoio-knob", "t2o-steady", &format!(r#"{{"awake":"{way}"}}"#), &["awake", "t2o-steady"]);
    }
    for way in ["turn", "helper", "op-null"] {
        let k = format!(r#"{{"awake":"{way}"}}"#);
        refused("glommio-knob", "wake", &k, &["unsupported setting awake"]);
        refused("tokio-knob", "wake", &format!(r#"{{{CURRENT},"awake":"{way}"}}"#), &["unsupported", "awake"]);
        for rt in ["tokio-mt", "busypoll"] { refused(rt, "wake", &k, &["awake", rt]); }
    }
}

#[test]
fn local_executor_is_refused_where_it_is_not_wired() {
    refused("smol", "spawn", r#"{"local_executor":"yes"}"#, &["unsupported value local_executor"]);
    refused("smol", "spawn", r#"{"local_executor":true,"spinner_us":"forever"}"#, &["local_executor", "spinner_us"]);
    refused("smol", "timer1ms", r#"{"local_executor":true,"timer":"timerfd"}"#, &["local_executor", "timer"]);
    for wl in ["fanout64", "uneven", "t2o-steady"] { refused("smol", wl, r#"{"local_executor":true}"#, &["local_executor", wl]); }
}

/// Every way to run `wake` and `timer1ms`, on the CPU of `core()` where the runtime takes a pin.
fn everyone(core: usize) -> Vec<(&'static str, Vec<(&'static str, String)>)> {
    let knobs = |k: String| vec![("ARL_KNOBS", k)];
    let mut all = vec![
        ("tokio-mt", vec![]),
        ("tokio-ct", vec![]),
        ("tokio-knob", knobs(format!(r#"{{{DRIVEN},"pin_core":{core}}}"#))),
        ("tokio-knob", knobs(format!(r#"{{{CURRENT},"pin_core":{core},"spinner_us":"forever"}}"#))),
        ("smol", vec![("ARL_SMOL_PIN_CORE", core.to_string())]),
        ("smol", vec![("ARL_SMOL_PIN_CORE", core.to_string()), ("ARL_KNOBS", r#"{"local_executor":true,"awake":"turn"}"#.into())]),
        ("glommio-knob", knobs(format!(r#"{{"pin_core":{core}}}"#))),
        ("monoio-knob", knobs(format!(r#"{{"pin_core":{core}}}"#))),
        ("compio-knob", knobs(format!(r#"{{"pin_core":{core}}}"#))),
        ("busypoll", knobs(format!(r#"{{"pin_core":{core}}}"#))),
        ("floor", vec![("FLOOR_CORE", core.to_string())]),
        ("ours", vec![("OURS_CORE", core.to_string())]),
        ("mini", vec![("MINI_STEP", "2".into()), ("MINI_CORE", core.to_string())]),
    ];
    if cfg!(feature = "rt2") {
        all.push(("rt2", knobs(format!(r#"{{"pin_core":{core}}}"#))));
        all.push(("rt2", knobs(format!(r#"{{"pin_core":{core},"idle":"park"}}"#))));
    }
    all
}

/// Golden: each sample holds the planted 5 ms, so the p50 is at least that; without it the p50 is far below, and the record does not name it.
#[test]
fn a_planted_wait_is_in_the_p50_of_every_runtime_and_in_the_record() {
    const PLANT: u64 = 5_000_000;
    let core = core();
    let timerfd = |k: &str| vec![("ARL_KNOBS", k.to_string())];
    let mut runs: Vec<_> = everyone(core).into_iter().flat_map(|(rt, env)| [(rt, "wake", env.clone()), (rt, "timer1ms", env)]).collect();
    runs.push(("tokio-knob", "timer1ms", timerfd(&format!(r#"{{{CURRENT},"timer":"timerfd"}}"#))));
    runs.push(("smol", "timer1ms", timerfd(r#"{"timer":"timerfd"}"#)));
    runs.push(("monoio-knob", "timer1ms", timerfd(r#"{"timer":"timerfd"}"#)));
    for (rt, wl, env) in runs {
        let run = |plant: Option<&str>| {
            let (mut c, f, _turn) = command(rt, wl, "0.3", &[]);
            c.envs(env.iter().map(|(k, v)| (*k, v))).envs(plant.map(|p| ("ARL_PLANT_NS", p)));
            take(c.output().unwrap(), &f, &format!("{rt}/{wl} {env:?} {plant:?}"))
        };
        let (sound, planted) = (run(None), run(Some(&PLANT.to_string())));
        let p50 = |v: &Value| v["p50"].as_u64().unwrap();
        println!("{rt}/{wl} {env:?}: p50 {} ns, planted {} ns", p50(&sound), p50(&planted));
        assert!(p50(&planted) >= PLANT, "{rt}/{wl} {env:?}: the wait is not in the timed span: {planted}");
        assert!(p50(&planted) < 2 * PLANT, "{rt}/{wl} {env:?}: far more than was planted: {planted}");
        assert!(p50(&sound) < PLANT / 2, "{rt}/{wl} {env:?}: {sound}");
        assert_eq!(planted["planted_ns"], PLANT, "{planted}");
        assert!(sound.get("planted_ns").is_none(), "a sound run names a planted wait: {sound}");
    }
}

#[test]
fn a_planted_wait_is_refused_where_it_would_not_be_measured_or_is_no_number() {
    let refused = |rt: &str, wl: &str, plant: &str, words: &[&str]| {
        let (mut c, f, _turn) = command(rt, wl, "0.1", &[("ARL_PLANT_NS", plant)]);
        let o = c.output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{rt}/{wl} {plant:?}: {err}");
        assert!(!f.exists(), "{rt}/{wl} {plant:?}: a refused run wrote a record");
        for w in ["ARL_PLANT_NS"].iter().chain(words) { assert!(err.contains(w), "{rt}/{wl} {plant:?}: no '{w}' in {err}"); }
    };
    for v in ["", "0", "00", "-1", "+5", " 5", "1.5", "2e3", "200ns", "18446744073709551616"] {
        for wl in ["wake", "timer1ms"] { refused("tokio-ct", wl, v, &["positive whole number"]); }
    }
    // Above 1 s, a value in the wrong unit: a run would measure next to nothing in its time.
    for v in ["1000000001", "18446744073709551615"] {
        for wl in ["wake", "timer1ms"] { refused("tokio-ct", wl, v, &["at most 1000000000"]); }
    }
    let (mut c, f, turn) = command("tokio-ct", "timer1ms", "0.1", &[("ARL_PLANT_NS", "1000000000")]);
    let v = take(c.output().unwrap(), &f, "1 s is taken");
    drop(turn);   // the next command() waits for it
    assert_eq!(v["planted_ns"], 1_000_000_000, "{v}");
    for wl in ["spawn", "timer100us", "echo64", "echo4k", "fanout64", "uneven", "t2o-steady", "t2o-burst"] {
        refused("tokio-ct", wl, "200", &["wake", "timer1ms", wl]);
    }
    refused("floor", "spawn", "200", &["wake", "timer1ms"]);
    // The throughput harness takes two arguments and prints its record.
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency")).args(["tokio", "echo64r"]).env("ARL_PLANT_NS", "200").output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.code() == Some(2) && o.stdout.is_empty() && err.contains("ARL_PLANT_NS") && err.contains("echo64r"), "{err}");
}

/// Golden: without a warm-up each sample is one wake, so the counts add up to `count`. The process gets two CPUs and the runtime is pinned
/// to one of them, so every wake has to come from the other; which one it is, is tried both ways round.
#[test]
fn the_record_of_wake_says_on_which_cpu_the_notifier_ran() {
    let last = core();
    for (core, other) in [(last, last - 1), (last - 1, last)] {
        for (rt, env) in everyone(core) {
            if core == 0 && matches!(rt, "floor" | "ours") { continue; } // both refuse CPU 0
            let run = |wl: &str| {
                let (c, f, _turn) = command(rt, wl, "0.2", &[]);
                let mut args: Vec<_> = c.get_args().map(|a| a.to_owned()).collect();
                args[2] = "0".into(); // the warm-up
                let mut on = Command::new("taskset");
                on.args(["-c", &format!("{},{}", last - 1, last)]).arg(c.get_program()).args(args).env_remove("ARL_KNOBS").envs(env.iter().map(|(k, v)| (*k, v)));
                take(on.output().unwrap(), &f, &format!("{rt}/{wl} {env:?}"))
            };
            let v = run("wake");
            let cpus = v["notifier_wakes_per_cpu"].as_object().unwrap_or_else(|| panic!("{rt} {env:?}: no counts in {v}"));
            let wakes: u64 = cpus.values().map(|n| n.as_u64().unwrap()).sum();
            assert!(wakes > 10 && Some(wakes) == v["count"].as_u64(), "{rt} {env:?}: {wakes} wakes counted: {v}");
            assert!(cpus.values().all(|n| *n != 0), "{rt} {env:?}: a CPU without a wake is named: {cpus:?}");
            // These two do not pin the measured thread, so the notifier may use both.
            if !matches!(rt, "tokio-mt" | "tokio-ct") {
                assert_eq!(cpus.keys().collect::<Vec<_>>(), [&other.to_string()], "{rt} {env:?} on {core}");
            }
            if rt == "tokio-ct" { assert!(run("timer1ms").get("notifier_wakes_per_cpu").is_none(), "timer1ms has no notifier"); }
        }
    }
}

/// The warm-up is in the counts too: they are all the wakes that were sent.
#[test]
fn the_wakes_of_the_warm_up_are_counted() {
    let v = record("tokio-ct", "wake", "{}");
    let wakes: u64 = v["notifier_wakes_per_cpu"].as_object().unwrap().values().map(|n| n.as_u64().unwrap()).sum();
    assert!(wakes > v["count"].as_u64().unwrap(), "{v}");
}
