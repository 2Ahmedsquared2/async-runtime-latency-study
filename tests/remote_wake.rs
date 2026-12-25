//! The program `remote_wake` through its real binary. What must hold, written before the code:
//!
//! - on every runtime and without one, in every layout and load, each message is taken once, in order, and within a second;
//! - a paced load sends as many messages as its rate says, and each of them goes its whole way;
//! - the record has the time of a hop, the time of the wake call, the hops per second, and what the clock costs;
//! - with CPUs given, each runtime has one of its own;
//! - what a runtime does not have, or this program does not know, is refused.
use serde_json::Value;
use std::process::{Command, Output};

/// One run at a time: each has up to five threads that do not sleep, and cargo starts the tests of a file side by side.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

const LAYOUTS: [&str; 5] = ["ring4", "pairs2", "pair1", "pair1-busy", "fanin"];

fn run_with(rt: &str, wl: &str, env: &[(&str, &str)]) -> (Output, Option<Value>) {
    let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
    let out = std::env::temp_dir().join(format!("remote-wake-{rt}-{wl}-{}-{:?}.json", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(env!("CARGO_BIN_EXE_remote_wake"))
        .args([rt, wl, "0.064", "0.192", out.to_str().unwrap()])
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let j = std::fs::read_to_string(&out).ok().map(|t| serde_json::from_str(&t).unwrap());
    let _ = std::fs::remove_file(&out);
    (o, j)
}

/// Each runtime with its settings, and the control without a runtime.
fn trials() -> Vec<(&'static str, &'static str)> {
    let mut v = vec![("floor", "{}"), ("tokio", "{}"), ("smol", "{}"), ("glommio", "{}"), ("monoio", "{}"), ("compio", "{}")];
    if cfg!(feature = "rt2") {
        v.extend([("rt2", "{}"), ("rt2", r#"{"idle":"park"}"#)]);
    }
    v
}

/// The record of a run that must be good, or `None` when the kernel refused io_uring.
fn record(rt: &str, knobs: &str, wl: &str, cpus: Option<&str>) -> Option<Value> {
    let mut env = vec![("ARL_KNOBS", knobs)];
    env.extend(cpus.map(|c| ("ARL_WAKE_CPUS", c)));
    let (o, j) = run_with(rt, wl, &env);
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    if o.status.code() == Some(3) {
        // Built in several units, monoio has several copies of the table behind a waker, and then a waker and its clone do not compare as
        // the same. The release profile of this repository builds one unit, and there monoio must run.
        let units = std::env::var("CARGO_PROFILE_RELEASE_CODEGEN_UNITS").unwrap_or_else(|_| "1".into());
        if rt == "monoio" && units != "1" && err.contains("the waker of a task changed") {
            eprintln!("NOT RUN with {units} units: {err}");
            return None;
        }
        assert!(["glommio", "monoio", "compio"].contains(&rt) && err.contains("io_uring"), "{rt} {wl}: {err}");
        eprintln!("NOT RUN here: {rt}: {err}");
        return None;
    }
    let j = j.unwrap_or_else(|| panic!("{rt} {knobs} {wl}: no record, exit {:?}: {err}", o.status.code()));
    eprintln!("RUN {rt} {knobs} {wl}: exit {:?}, failed {}, checks {}", o.status.code(), j["failed"], j["checks"]);
    let keys = ["count", "p50", "p99", "wake_mean_ns", "wake_p50_ns", "wake_p99_ns", "hops_per_s", "entry_p50_ns", "send_late_p99_ns", "clock_read_ns"];
    eprintln!("COST {rt} {knobs} {wl}: {}", keys.map(|k| format!("{k} {}", j[k])).join(", "));
    assert!(o.status.success(), "{rt} {knobs} {wl}: {err}");
    assert!(j["failed"].is_null(), "{rt} {knobs} {wl}: {}", j["failed"]);
    Some(j)
}

fn check(rt: &str, layout: &str, load: &str, j: &Value) {
    let at = format!("{rt} {layout}-{load}");
    let c = &j["checks"];
    let count = |k: &str| c[k].as_u64().unwrap_or_else(|| panic!("{at}: no {k} in {c}"));
    assert_eq!((count("wrong"), count("over_1s"), c["finished"].as_bool()), (0, 0, Some(true)), "{at}: {c}");
    assert!(count("sent") > 0 && count("sent") == count("taken"), "{at}: {c}");
    assert_eq!(count("issued"), count("ended"), "{at}: {c}");
    // Where messages enter, and how many runtimes each one reaches after that when it is not sent round and round.
    let (entries, hops) = match layout {
        "ring4" => (1, 4),
        "pairs2" => (2, 2),
        "pair1" | "pair1-busy" => (1, 2),
        _ => (3, 1),
    };
    match load {
        // One message every 100 us, or 32 every 3.2 ms: 2560 in 256 ms.
        "expected" | "burst" => {
            assert_eq!(count("issued"), 2560 * entries, "{at}: {c}");
            assert_eq!(count("sent"), count("issued") * (1 + hops), "{at}: {c}");
            assert!(j["send_late_p99_ns"].as_u64().unwrap() > 0, "{at}");
        }
        _ => {
            let each = if load == "idle" { 1 } else { 32 };
            let loops = if layout == "fanin" && load == "idle" { 1 } else { entries };
            assert_eq!(count("issued"), each * loops, "{at}: {c}");
            assert!(j["send_late_p99_ns"].is_null(), "{at}");
        }
    }
    let n = |k: &str| j[k].as_f64().unwrap_or_else(|| panic!("{at}: no {k}"));
    for k in ["count", "mean", "p50", "p99", "wake_mean_ns", "wake_p50_ns", "wake_p99_ns", "hops_per_s", "clock_read_ns"] {
        assert!(n(k) > 0.0, "{at}: {k}");
    }
    assert_eq!(j["count"], j["wake_count"], "{at}: a wake for each hop");
    assert!((n("hops_per_s") - n("count") / 0.192).abs() < 1.0, "{at}");
    for k in ["hist_base64_v2", "wake_hist_base64_v2"] {
        assert!(j[k].as_str().is_some_and(|h| h.starts_with("HISTE")), "{at}: {k}");
    }
    assert_eq!((&j["layout"], &j["load"]), (&Value::from(layout), &Value::from(load)), "{at}");
    let nodes = j["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), if layout == "pair1" { 2 } else { 4 }, "{at}");
    let hops: Vec<u64> = nodes.iter().map(|n| n["hops"].as_u64().unwrap()).collect();
    let quiet = |i: usize| hops[i] == 0 && nodes[i]["polls"].as_u64().unwrap() > 0;
    match layout {
        // Runtimes that run and have nothing to do.
        "pair1-busy" => assert!(quiet(2) && quiet(3) && hops[0] > 0 && hops[1] > 0, "{at}: {hops:?}"),
        // Only what reaches the first runtime counts. The way back exists where messages go round.
        "fanin" => assert!(hops[0] == j["count"].as_u64().unwrap() && ["idle", "peak"].contains(&load) == (hops[1] > 0), "{at}: {hops:?}"),
        _ => assert!(hops.iter().all(|&h| h > 0) && hops.iter().sum::<u64>() == j["count"].as_u64().unwrap(), "{at}: {hops:?}"),
    }
}

fn every_trial(load: &str) {
    for (rt, knobs) in trials() {
        for layout in LAYOUTS {
            if let Some(j) = record(rt, knobs, &format!("{layout}-{load}"), None) {
                check(rt, layout, load, &j);
                assert!(j["cpus"].is_null() && j["shared_core"].is_null(), "{rt} {layout}");
                assert_eq!(j["knobs"].to_string(), knobs, "{rt} {layout}");
            }
        }
    }
}

#[test]
fn one_message_goes_round() {
    every_trial("idle");
}

#[test]
fn a_message_every_100_us() {
    every_trial("expected");
}

#[test]
fn bursts_of_32_messages() {
    every_trial("burst");
}

#[test]
fn as_many_hops_as_it_can() {
    every_trial("peak");
}

/// Two runtimes and the sending thread, each on its own CPU. Needs four: one is left for everything else.
#[test]
fn each_runtime_on_its_own_cpu() {
    if std::thread::available_parallelism().unwrap().get() < 4 {
        eprintln!("NOT RUN here: fewer than four CPUs");
        return;
    }
    for (rt, knobs) in trials() {
        if let Some(j) = record(rt, knobs, "pair1-expected", Some("2,1,3")) {
            check(rt, "pair1", "expected", &j);
            assert_eq!(j["cpus"], serde_json::json!([2, 1, 3]), "{rt}");
            assert!(j["shared_core"].is_boolean(), "{rt}");
            let on: Vec<_> = j["nodes"].as_array().unwrap().iter().map(|n| n["cpu"].as_u64()).collect();
            assert_eq!(on, [Some(2), Some(1)], "{rt}: where the last poll ran");
        }
    }
}

#[test]
fn what_is_not_known_is_refused() {
    let knobs = |k| vec![("ARL_KNOBS", k)];
    let cpus = |c| vec![("ARL_WAKE_CPUS", c)];
    for (rt, wl, env, says) in [
        ("tokio", "pair1-idle", knobs(r#"{"idle":"park"}"#), "unsupported setting idle"),
        ("floor", "pair1-idle", knobs(r#"{"idle":"park"}"#), "unsupported setting idle"),
        ("tokio", "pair1-idle", knobs(r#"{"pin_core":1}"#), "unsupported setting pin_core"),
        ("tokio", "pair1-idle", knobs("{"), "ARL_KNOBS"),
        ("tokio", "pair1-idle", vec![("ARL_WAKE_CPU", "1")], "unsupported environment variable ARL_WAKE_CPU"),
        ("tokio", "pair1-idle", cpus("0,1"), "ARL_WAKE_CPUS: 3 CPUs"),
        ("tokio", "ring4-idle", cpus("0,1,2"), "ARL_WAKE_CPUS: 5 CPUs"),
        ("tokio", "pair1-idle", cpus("0,1,1"), "ARL_WAKE_CPUS: CPU 1 is there twice"),
        ("tokio", "pair1-idle", cpus("0,1,x"), "ARL_WAKE_CPUS"),
        ("tokio", "pair1-idle", cpus("0,1,1000"), "ARL_WAKE_CPUS"),
        ("nothing", "pair1-idle", vec![], "no runtime nothing"),
        ("tokio", "pair2-idle", vec![], "no workload pair2-idle"),
        ("tokio", "ring4-busy", vec![], "no workload ring4-busy"),
        ("tokio", "ring4", vec![], "no workload ring4"),
    ] {
        let (o, j) = run_with(rt, wl, &env);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "{rt} {wl} {env:?}: {err}");
        assert!(j.is_none() && err.contains(says), "{rt} {wl} {env:?}: {err}");
    }
}

#[cfg(not(feature = "rt2"))]
#[test]
fn rt2_is_refused_where_it_is_not_built_in() {
    let (o, j) = run_with("rt2", "pair1-idle", &[]);
    assert!(o.status.code() == Some(2) && j.is_none(), "{}", String::from_utf8_lossy(&o.stderr));
}
