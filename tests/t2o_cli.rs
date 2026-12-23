//! Tick to order through the real binary: every runtime trades against the mock exchange, which checks each order itself.
use std::process::{Command, Output};

fn run(rt: &str, wl: &str, env: &[(&str, &str)]) -> (Output, Option<serde_json::Value>) {
    let out = std::env::temp_dir().join(format!("t2o-{rt}-{wl}-{}-{:?}.json", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, wl, "0.05", "0.3", out.to_str().unwrap()])
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let j = std::fs::read_to_string(&out).ok().map(|t| serde_json::from_str(&t).unwrap());
    (o, j)
}

const TOKIO: &str = r#"{"flavor":"multi_thread"}"#;
const TOKIO_AWAKE: &str = r#"{"flavor":"multi_thread","worker_threads":1,"driven":true,"spinner_us":"forever"}"#;

fn trials() -> Vec<(&'static str, &'static str)> {
    let mut v = vec![
        ("tokio-knob", TOKIO),
        ("tokio-knob", TOKIO_AWAKE),
        ("smol", "{}"),
        ("smol", r#"{"spinner_us":"forever"}"#),
        ("glommio-knob", "{}"),
        ("monoio-knob", "{}"),
        ("compio-knob", "{}"),
        ("busypoll", "{}"),
    ];
    if cfg!(feature = "rt2") {
        v.push(("rt2", "{}"));
        v.push(("rt2", r#"{"idle":"park"}"#));
    }
    v
}

// One test, so that the runs do not take each other's cores.
#[test]
fn every_runtime_sends_the_same_orders_in_both_workloads() {
    for (wl, ticks) in [("t2o-steady", 3000), ("t2o-burst", 2976)] {
        let mut orders = None;
        for (rt, knobs) in trials() {
            let (o, j) = run(rt, wl, &[("ARL_KNOBS", knobs)]);
            let err = String::from_utf8_lossy(&o.stderr).into_owned();
            if o.status.code() == Some(3) {
                eprintln!("NOT RUN here: {rt}: {err}");
                continue;
            }
            assert!(o.status.success(), "{rt} {knobs} {wl}: {err}");
            let j = j.unwrap();
            assert_eq!(j["t2o_ticks"], ticks, "{rt} {wl}");
            let n = j["count"].as_u64().unwrap();
            assert!(n > 300, "{rt} {wl}: {n} orders");
            assert_eq!(*orders.get_or_insert(n), n, "{rt} {wl}: the ticks are the same, so the orders are too");
        }
    }
}

#[test]
fn a_trial_with_other_socket_options_is_refused() {
    for (rt, env) in [("monoio-knob", ("ARL_KNOBS", r#"{"nodelay":false}"#)), ("smol", ("ARL_SMOL_NODELAY", "0"))] {
        let (o, j) = run(rt, "t2o-steady", &[env]);
        assert_eq!(o.status.code(), Some(2), "{rt}");
        assert!(j.is_none() && String::from_utf8_lossy(&o.stderr).contains("TCP_NODELAY is on for every runtime"), "{rt}");
    }
}

/// The allowed CPUs of every thread of a run that is under way.
fn masks(rt: &str, knobs: &str) -> Vec<String> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, "t2o-steady", "0.05", "1.5", "/dev/null"])
        .envs([("ARL_KNOBS", knobs), ("ARL_T2O_CPU", "1")])
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(700));
    let v = std::fs::read_dir(format!("/proc/{}/task", c.id()))
        .unwrap()
        .filter_map(|t| std::fs::read_to_string(t.unwrap().path().join("status")).ok())
        .filter_map(|s| s.lines().find_map(|l| l.strip_prefix("Cpus_allowed_list:").map(|x| x.trim().to_string())))
        .collect();
    assert!(c.wait().unwrap().success(), "{rt}");
    v
}

#[test]
fn the_exchange_has_its_cpu_for_itself() {
    for (rt, knobs) in [("tokio-knob", TOKIO), ("smol", "{}"), ("busypoll", "{}")] {
        let m = masks(rt, knobs);
        assert_eq!(m.iter().filter(|x| *x == "1").count(), 1, "{rt}: one exchange thread, alone on CPU 1: {m:?}");
        let on_it = |l: &str| l.split(',').any(|r| match r.split_once('-') {
            Some((a, b)) => (a.parse::<usize>().unwrap()..=b.parse().unwrap()).contains(&1),
            None => r == "1",
        });
        assert_eq!(m.iter().filter(|x| on_it(x)).count(), 1, "{rt}: no other thread may use CPU 1: {m:?}");
    }
}

#[test]
fn a_cpu_that_is_not_there_is_refused() {
    let (o, j) = run("busypoll", "t2o-steady", &[("ARL_T2O_CPU", "900")]);
    assert_eq!(o.status.code(), Some(2));
    assert!(j.is_none() && String::from_utf8_lossy(&o.stderr).contains("not one that this process may use"));
}
