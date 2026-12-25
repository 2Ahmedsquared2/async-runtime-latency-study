//! The program `many_timers` through its real binary. What must hold, written before the code:
//!
//! - on every runtime, in both orders, every timeout is live while messages run and fires once after them, never before its deadline;
//! - no message is lost, and no cancelled timeout wakes its task;
//! - a run that breaks one of these ends with exit code 1 and still writes its record, with the reason in `failed`;
//! - the record has the cost of a re-arm, the delays with and without a timeout, and what the clock costs;
//! - what a runtime does not have, or this program does not know, is refused.
use serde_json::Value;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::process::{Command, Output};

/// One run at a time: each has a thread that must send on time, and cargo starts the tests of a file side by side.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn run_with(rt: &str, wl: &str, measure_s: &str, env: &[(&str, &OsStr)]) -> (Output, Option<Value>) {
    let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
    let out = std::env::temp_dir().join(format!("timers-{rt}-{wl}-{}-{:?}.json", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(env!("CARGO_BIN_EXE_many_timers"))
        .args([rt, wl, "0.1", measure_s, out.to_str().unwrap()])
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let j = std::fs::read_to_string(&out).ok().map(|t| serde_json::from_str(&t).unwrap());
    let _ = std::fs::remove_file(&out);
    (o, j)
}

fn runtimes() -> Vec<&'static str> {
    let mut v = vec!["tokio", "smol", "glommio", "monoio", "compio"];
    if cfg!(feature = "rt2") {
        v.push("rt2");
    }
    v
}

/// The record of a run that must be good, or `None` when the kernel refused io_uring.
fn record(rt: &str, wl: &str, measure_s: &str, knobs: &str) -> Option<Value> {
    let (o, j) = run_with(rt, wl, measure_s, &[("ARL_KNOBS", knobs.as_ref())]);
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    if o.status.code() == Some(3) {
        assert!(["glommio", "monoio", "compio"].contains(&rt), "{rt} needs no io_uring: {err}");
        eprintln!("NOT RUN here: {rt}: {err}");
        return None;
    }
    let j = j.unwrap_or_else(|| panic!("{rt} {wl}: no record, exit {:?}: {err}", o.status.code()));
    eprintln!("RUN {rt} {wl} {knobs}: exit {:?}, failed {}, checks {}", o.status.code(), j["failed"], j["checks"]);
    let keys = ["rearm_ns", "flood_timed_ns", "flood_control_ns", "flood_messages", "p50", "p99", "delay_control_p50_ns", "delay_control_p99_ns", "inside_timed_p50_ns", "inside_control_p50_ns", "send_late_p99_ns", "clock_read_ns"];
    eprintln!("COST {rt} {wl} {knobs}: {}", keys.map(|k| format!("{k} {}", j[k])).join(", "));
    if rt == "compio" {
        // Its cancelled timers fire later ones: the run fails, for this reason alone, and the record is there.
        assert_eq!(o.status.code(), Some(1), "{wl}: {err}");
        assert!(j["checks"]["early"].as_u64().unwrap() > 0, "{wl}: {}", j["checks"]);
        let why = j["failed"].as_str().unwrap();
        assert!(why.contains("early") && !why.contains(';'), "{wl}: {why}");
    } else {
        assert!(o.status.success(), "{rt} {knobs} {wl}: {err}");
        assert!(j["failed"].is_null(), "{rt} {wl}: {}", j["failed"]);
        assert_eq!(j["checks"]["early"], 0, "{rt} {wl}");
    }
    Some(j)
}

fn check(rt: &str, wl: &str, timers: u64, j: &Value) {
    let c = &j["checks"];
    for (k, want) in [("timers", timers), ("live_start", timers), ("live_end", timers), ("fired", timers), ("while_running", 0), ("empty_polls", 0), ("wrong", 0)] {
        assert_eq!(c[k], want, "{rt} {wl}: {k} in {c}");
    }
    assert!(c["sent"].as_u64().unwrap() > 0 && c["sent"] == c["handled"], "{rt} {wl}: {c}");
    let n = |k: &str| j[k].as_f64().unwrap_or_else(|| panic!("{rt} {wl}: no {k}"));
    // Two blocks at least, as many with a timeout as without.
    assert!(n("flood_messages") >= 4096.0 && n("flood_messages") % 4096.0 == 0.0, "{rt} {wl}");
    assert!((n("rearm_ns") - (n("flood_timed_ns") - n("flood_control_ns"))).abs() < 0.01, "{rt} {wl}");
    assert!(n("flood_timed_ns") > 0.0 && n("flood_control_ns") > 0.0, "{rt} {wl}");
    // 32 messages every ms for half of the time, every other burst with a timeout.
    assert_eq!((j["count"].as_u64(), j["delay_control_count"].as_u64()), (Some(3200), Some(3200)), "{rt} {wl}");
    for k in ["p50", "p99", "delay_control_p50_ns", "delay_control_p99_ns", "inside_timed_p50_ns", "inside_timed_p99_ns", "inside_control_p50_ns", "inside_control_p99_ns", "send_late_p99_ns", "clock_read_ns"] {
        assert!(n(k) > 0.0, "{rt} {wl}: {k}");
    }
    for kind in ["timed", "control"] {
        assert!(n(&format!("inside_{kind}_max_ns")) >= n(&format!("inside_{kind}_p99_ns")), "{rt} {wl}: {kind}");
    }
    assert!(n("p50") > n("inside_timed_p50_ns"), "{rt} {wl}: the delay holds the time inside the poll");
    for k in ["hist_base64_v2", "delay_control_hist_base64_v2", "inside_timed_hist_base64_v2", "inside_control_hist_base64_v2"] {
        assert!(j[k].as_str().is_some_and(|h| h.starts_with("HISTE")), "{rt} {wl}: {k}");
    }
}

#[test]
fn every_timeout_of_every_runtime_is_live_and_then_fires_on_time() {
    for rt in runtimes() {
        for (wl, timers) in [("timers-100-usual", 100), ("timers-100-mixed", 100), ("timers-1000-usual", 1000), ("timers-1000-mixed", 1000)] {
            if let Some(j) = record(rt, wl, "0.4", "{}") {
                check(rt, wl, timers, &j);
            }
        }
    }
}

#[test]
fn ten_thousand_timeouts() {
    for rt in runtimes() {
        for wl in ["timers-10000-usual", "timers-10000-mixed"] {
            if let Some(j) = record(rt, wl, "0.4", "{}") {
                check(rt, wl, 10_000, &j);
            }
        }
    }
}

/// A line of a `status` file under /proc.
fn status(path: &std::path::Path, key: &str) -> Option<String> {
    let s = std::fs::read_to_string(path.join("status")).ok()?;
    s.lines().find_map(|l| l.strip_prefix(key)).map(|v| v.trim().to_string())
}

/// `0-2,5` as the kernel writes it.
fn cpus(list: &str) -> Vec<usize> {
    let ends = list.split(',').map(|r| r.split_once('-').unwrap_or((r, r)));
    ends.flat_map(|(a, b)| a.parse::<usize>().unwrap()..=b.parse().unwrap()).collect()
}

/// The time of a helper thread on the runtime's CPU would count as cost of its timeouts. Here the threads are seen from outside while messages run.
#[test]
fn helper_threads_may_not_use_the_cpus_of_the_runtime_and_the_sender() {
    let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
    let [_, sender, cpu, ..] = cpus(&status("/proc/self".as_ref(), "Cpus_allowed_list:").unwrap())[..] else {
        eprintln!("NOT RUN here: it needs three CPUs");
        return;
    };
    for rt in runtimes() {
        let mut child = Command::new(env!("CARGO_BIN_EXE_many_timers"))
            .args([rt, "timers-100-usual", "0.1", "600", "/dev/null"])
            .envs([("ARL_TIMERS_CPU", sender.to_string()), ("ARL_KNOBS", format!(r#"{{"pin_core":{cpu}}}"#))])
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let ended = child.try_wait().unwrap();
        let mut threads = Vec::new();
        for t in std::fs::read_dir(format!("/proc/{}/task", child.id())).into_iter().flatten().flatten() {
            if let (Some(name), Some(on)) = (status(&t.path(), "Name:"), status(&t.path(), "Cpus_allowed_list:")) {
                threads.push((t.file_name().to_string_lossy() == child.id().to_string(), name, cpus(&on)));
            }
        }
        let _ = child.kill();
        child.wait().unwrap();
        if ended.and_then(|e| e.code()) == Some(3) {
            eprintln!("NOT RUN here: {rt}");
            continue;
        }
        eprintln!("THREADS {rt}, runtime on {cpu}, sender on {sender}: {threads:?}");
        assert!(ended.is_none() && threads.iter().any(|t| t.2 == [cpu]), "{rt}: {ended:?} {threads:?}");
        assert!(rt != "smol" || ["smol-", "async-io"].iter().all(|n| threads.iter().any(|t| t.1.starts_with(n))), "{threads:?}");
        // glommio runs on a thread of its own and starts another from it, which gets its CPU. The first thread of the process only waits for it.
        for (_, name, on) in threads.iter().filter(|t| !t.0 && (rt != "glommio" || t.2 != [cpu])) {
            assert!(!on.contains(&cpu) && !on.contains(&sender), "{rt}: {name} may run on {on:?}: {threads:?}");
        }
    }
}

#[cfg(feature = "rt2")]
#[test]
fn rt2_that_parks_does_the_same() {
    let j = record("rt2", "timers-1000-usual", "0.4", r#"{"idle":"park"}"#).unwrap();
    check("rt2", "timers-1000-usual", 1000, &j);
    assert_eq!(j["knobs"]["idle"], "park");
}

#[test]
fn what_is_not_known_is_refused() {
    let one = |k: &'static str, v: &'static str| vec![(k, OsStr::new(v))];
    let knobs = |v| one("ARL_KNOBS", v);
    let no_utf8 = OsStr::from_bytes(b"{}\xff");
    for (rt, wl, env, says) in [
        ("tokio", "timers-100-usual", knobs(r#"{"idle":"park"}"#), "unsupported setting idle"),
        ("tokio", "timers-100-usual", knobs(r#"{"pin_core":"0"}"#), "pin_core"),
        ("tokio", "timers-100-usual", knobs("{"), "ARL_KNOBS"),
        ("tokio", "timers-100-usual", one("ARL_TIMER", "1"), "unsupported environment variable ARL_TIMER"),
        ("tokio", "timers-100-usual", one("ARL_TIMERS_CPU", "x"), "ARL_TIMERS_CPU"),
        ("tokio", "timers-100-usual", [one("ARL_TIMERS_CPU", "0"), knobs(r#"{"pin_core":0}"#)].concat(), "ARL_TIMERS_CPU"),
        ("tokio", "timers-100-usual", vec![("ARL_KNOBS", no_utf8)], "ARL_KNOBS"),
        ("tokio", "timers-100-usual", vec![("ARL_TIMERS_CPU", no_utf8)], "ARL_TIMERS_CPU"),
        ("tokio", "timers-100-usual", knobs(r#"{"pin_core":1023}"#), "pin_core: CPU 1023"),
        ("tokio", "timers-100-usual", knobs(r#"{"pin_core":1024}"#), "pin_core: CPU 1024"),
        ("nothing", "timers-100-usual", vec![], "no runtime nothing"),
        ("tokio", "timers-200-usual", vec![], "no workload timers-200-usual"),
        ("tokio", "timers-100-other", vec![], "no workload timers-100-other"),
    ] {
        let (o, j) = run_with(rt, wl, "0.1", &env);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "{rt} {wl} {env:?}: {err}");
        assert!(j.is_none() && err.contains(says), "{rt} {wl} {env:?}: {err}");
    }
}

/// The file that a run writes its record to, with the record of an earlier run in it.
fn old_record(name: &str) -> std::path::PathBuf {
    let out = std::env::temp_dir().join(format!("timers-old-{name}-{}.json", std::process::id()));
    std::fs::write(&out, r#"{"runtime":"tokio","failed":null}"#).unwrap();
    out
}

/// A run that hangs, or is killed as here, writes no record. An old one in its place would count as its record.
#[test]
fn a_run_that_does_not_end_leaves_no_old_record() {
    let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
    let out = old_record("killed");
    let mut child = Command::new(env!("CARGO_BIN_EXE_many_timers")).args(["tokio", "timers-100-usual", "0.1", "600", out.to_str().unwrap()]).spawn().unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while out.exists() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let running = child.try_wait().unwrap().is_none();
    child.kill().unwrap();
    child.wait().unwrap();
    let left = out.exists();
    let _ = std::fs::remove_file(&out);
    assert!(running && !left, "running: {running}, the old record is there: {left}");
}

/// Nor does one that is refused. A link is refused itself: to delete it would leave the record that it leads to.
#[test]
fn a_refused_run_leaves_no_old_record() {
    let (out, link) = (old_record("refused"), std::env::temp_dir().join(format!("timers-link-{}.json", std::process::id())));
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&out, &link).unwrap();
    let refused = |wl: &str, to: &std::path::Path, says: &str| {
        let o = Command::new(env!("CARGO_BIN_EXE_many_timers")).args(["tokio", wl, "0.1", "0.1", to.to_str().unwrap()]).output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(o.status.code() == Some(2) && err.contains(says), "{:?}: {err}", o.status);
    };
    refused("timers-100-usual", &link, "is a link to a file");
    assert!(out.exists() && link.exists());
    refused("timers-7-usual", &out, "no workload timers-7-usual");
    assert!(!out.exists());
    std::fs::remove_file(&link).unwrap();
}

/// The largest first: without a limit it ends in a panic, and 601 would run for ten minutes.
#[test]
fn a_time_that_makes_no_sense_is_refused() {
    for s in ["1e19", "601", "-1", "nan", "inf", "x", ""] {
        let (o, j) = run_with("tokio", "timers-100-usual", s, &[]);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "{s:?}: {err}");
        assert!(j.is_none() && err.contains("not a time"), "{s:?}: {err}");
    }
}

#[cfg(not(feature = "rt2"))]
#[test]
fn rt2_is_refused_where_it_is_not_built_in() {
    let (o, j) = run_with("rt2", "timers-100-usual", "0.1", &[]);
    assert!(o.status.code() == Some(2) && j.is_none(), "{}", String::from_utf8_lossy(&o.stderr));
}
