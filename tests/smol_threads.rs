//! ARL_SMOL_PIN_CORE pins the block_on thread only. A new thread inherits the mask of the
//! thread that starts it, so smol's own threads must all exist before the pin.
use async_runtime_latency::workloads;
use std::time::Duration;

#[cfg(target_os = "linux")]
fn threads() -> usize { std::fs::read_dir("/proc/self/task").unwrap().count() }
/// The crate is Linux only, but this file also runs on a Mac against workloads.rs alone.
#[cfg(target_os = "macos")]
fn threads() -> usize {
    // SAFETY: zeroed proc_taskinfo filled by proc_pidinfo for this process.
    unsafe {
        let mut i: libc::proc_taskinfo = std::mem::zeroed();
        let n = std::mem::size_of_val(&i) as libc::c_int;
        assert_eq!(libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDTASKINFO, 0, &mut i as *mut _ as *mut libc::c_void, n), n);
        i.pti_threadnum as usize
    }
}

#[test]
fn no_smol_thread_starts_after_the_pin() {
    workloads::start_smol_threads();
    let at_pin = threads();
    smol::block_on(async {
        smol::spawn(async {}).await;
        smol::Timer::after(Duration::from_millis(1)).await;
        workloads::echo_smol(64, Duration::ZERO, Duration::from_millis(20)).await;
    });
    assert_eq!(threads(), at_pin, "smol started threads after the pin");
}

/// `0-2,5` as the kernel writes it.
#[cfg(target_os = "linux")]
fn cpus(list: &str) -> Vec<usize> {
    let ends = list.split(',').map(|r| r.split_once('-').unwrap_or((r, r)));
    ends.flat_map(|(a, b)| a.parse::<usize>().unwrap()..=b.parse().unwrap()).collect()
}

/// The runs below pin their loop to core 1, so they take turns. A loop that awaits its core for 10 ms has not looked at events for that
/// long, and the "async-io" thread then waits for them itself. In `spawn` and `wake` none comes, so it stays there to the end of the run.
#[cfg(target_os = "linux")]
static CORE_1: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[cfg(target_os = "linux")]
fn core_1() -> std::sync::MutexGuard<'static, ()> { CORE_1.lock().unwrap_or_else(|e| e.into_inner()) } // a failed test poisons it

/// The real binary, seen from outside: the main thread on core 1, smol's threads on the others.
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
fn threads_of(pid: u32) -> Vec<(String, Vec<usize>, u64)> {
    std::fs::read_dir(format!("/proc/{pid}/task")).unwrap().flatten().map(|e| {
        let s = std::fs::read_to_string(e.path().join("status")).unwrap();
        let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap().trim().to_string();
        (get("Name:"), cpus(&get("Cpus_allowed_list:")), get("voluntary_ctxt_switches:").parse().unwrap())
    }).collect()
}
/// How often the "async-io" thread of process `pid` has gone to sleep.
#[cfg(target_os = "linux")]
fn helper_sleeps(pid: u32) -> u64 {
    threads_of(pid).into_iter().find(|t| t.0 == "async-io").expect("no async-io thread").2
}

/// An awake loop looks at events itself. The "async-io" thread then only checks now and then, at least every 10 ms, that somebody
/// does. If it waits for events itself, it sleeps for the whole run and the loop's own looks are skipped.
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
