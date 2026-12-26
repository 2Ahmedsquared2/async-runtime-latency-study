//! Where smol's own threads run beside a pinned loop, and which thread waits for its events, seen from outside in /proc.
#![cfg(target_os = "linux")]
use std::time::Duration;

/// `0-2,5` as the kernel writes it.
fn cpus(list: &str) -> Vec<usize> {
    let ends = list.split(',').map(|r| r.split_once('-').unwrap_or((r, r)));
    ends.flat_map(|(a, b)| a.parse::<usize>().unwrap()..=b.parse().unwrap()).collect()
}

/// The runs below pin their loop to core 1, so they take turns. A loop that awaits its core for 10 ms has not looked at events for that
/// long, and the "async-io" thread then waits for them itself. In `spawn` and `wake` none comes, so it stays there to the end of the run.
static CORE_1: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn core_1() -> std::sync::MutexGuard<'static, ()> { CORE_1.lock().unwrap_or_else(|e| e.into_inner()) } // a failed test poisons it

/// The real binary, seen from outside: the main thread on core 1, smol's threads on the others.
#[test]
fn smol_pin_core_leaves_the_pool_unpinned() {
    let _turn = core_1();
    let f = std::env::temp_dir().join(format!("smolpin-{}.json", std::process::id()));
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["smol", "spawn", "0", "1.5", f.to_str().unwrap()]).env("ARL_SMOL_PIN_CORE", "1").spawn().unwrap();
    std::thread::sleep(Duration::from_millis(700));
    let mut masks = Vec::new();
    for e in std::fs::read_dir(format!("/proc/{}/task", c.id())).unwrap().flatten() {
        let s = std::fs::read_to_string(e.path().join("status")).unwrap();
        let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap().trim().to_string();
        masks.push((e.file_name().to_string_lossy() == c.id().to_string(), get("Name:"), get("Cpus_allowed_list:")));
    }
    assert!(c.wait().unwrap().success());
    assert!(masks.iter().any(|(_, n, _)| n.starts_with("smol-")), "{masks:?}");
    for (main, name, on) in &masks {
        if *main { assert_eq!(on, "1", "{masks:?}") } else { assert!(!cpus(on).contains(&1), "{name} may run on {on}: {masks:?}") }
    }
}

/// Of each thread of process `pid`: its name, the CPUs it may use, and how often it has gone to sleep.
fn threads_of(pid: u32) -> Vec<(String, Vec<usize>, u64)> {
    std::fs::read_dir(format!("/proc/{pid}/task")).unwrap().flatten().map(|e| {
        let s = std::fs::read_to_string(e.path().join("status")).unwrap();
        let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap().trim().to_string();
        (get("Name:"), cpus(&get("Cpus_allowed_list:")), get("voluntary_ctxt_switches:").parse().unwrap())
    }).collect()
}
/// How often the "async-io" thread of process `pid` has gone to sleep.
fn helper_sleeps(pid: u32) -> u64 {
    threads_of(pid).into_iter().find(|t| t.0 == "async-io").expect("no async-io thread").2
}

/// An awake loop looks at events itself. The "async-io" thread then only checks now and then, at least every 10 ms, that somebody
/// does. If it waits for events itself, it sleeps for the whole run and the loop's own looks are skipped.
#[test]
fn an_awake_loop_has_the_reactor_to_itself() {
    let _turn = core_1();
    for workload in ["spawn", "wake"] {
        let f = std::env::temp_dir().join(format!("smolreactor-{workload}-{}.json", std::process::id()));
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
            .args(["smol", workload, "0", "2", f.to_str().unwrap()]).env("ARL_SMOL_PIN_CORE", "1")
            .env("ARL_KNOBS", r#"{"local_executor":true,"awake":"turn"}"#).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(700));
        let before = helper_sleeps(c.id());
        std::thread::sleep(Duration::from_millis(500));
        let checks = helper_sleeps(c.id()) - before;
        assert!(c.wait().unwrap().success());
        println!("{workload}: the async-io thread checked {checks} times in 500 ms");
        assert!(checks >= 10, "{workload}: {checks} checks in 500 ms, the async-io thread holds the reactor");
    }
}

/// With `awake: "helper"` it is the other way round: the "async-io" thread waits for events through the whole run. `spawn` and `wake`
/// have none, so it sleeps once and stays there; a thread that only checks sleeps 50 times or more in 500 ms. smol's pool is not
/// started: its idle thread takes part in the wait for events.
#[test]
fn the_helper_thread_holds_the_reactor_for_the_whole_run() {
    let _turn = core_1();
    let mut bad = Vec::new();
    for run in 0..25 {
        let workload = ["spawn", "wake"][run % 2];
        let f = std::env::temp_dir().join(format!("smolhelper-{run}-{}.json", std::process::id()));
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
            .args(["smol", workload, "0.1", "0.9", f.to_str().unwrap()]).env("ARL_SMOL_PIN_CORE", "1")
            .env("ARL_KNOBS", r#"{"local_executor":true,"awake":"helper"}"#).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let before = threads_of(c.id());
        std::thread::sleep(Duration::from_millis(500));
        let after = threads_of(c.id());
        assert!(c.wait().unwrap().success());
        let _ = std::fs::remove_file(f);
        let helper = |t: &[(String, Vec<usize>, u64)]| t.iter().find(|t| t.0 == "async-io").map(|t| t.2);
        let slept = helper(&after).zip(helper(&before)).map(|(a, b)| a - b);
        let placed = after.iter().all(|t| t.0 != "async-io" || !t.1.contains(&1)) && after.iter().any(|t| t.1 == [1]);
        if slept != Some(0) || !placed || after.iter().any(|t| t.0.starts_with("smol-")) { bad.push(format!("{workload}: slept {slept:?}: {after:?}")); }
    }
    println!("the async-io thread held the reactor in {} of 25 runs", 25 - bad.len());
    assert!(bad.is_empty(), "{bad:#?}");
}
