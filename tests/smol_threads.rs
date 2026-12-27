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

/// The CPUs that a process started from here may use.
fn own_cpus() -> Vec<usize> {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    cpus(s.lines().find_map(|l| l.strip_prefix("Cpus_allowed_list:")).unwrap().trim())
}

/// The real binary with exactly these ARL_* settings.
fn binary(args: &[&str], out: &std::path::Path, env: &[(&str, &str)]) -> std::process::Command {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    for (k, _) in std::env::vars_os() { if k.to_string_lossy().starts_with("ARL_") { c.env_remove(k); } }
    c.args(args).envs(env.iter().copied());
    if args[1] != "echo64r" { c.args(["0", "1.2"]).arg(out); } // the throughput harness takes no times
    c
}

/// The CPUs of the main thread, and of each of smol's own threads by name, 700 ms into a run that must succeed.
fn places(runtime: &str, workload: &str, env: &[(&str, &str)]) -> (Vec<usize>, Vec<(String, Vec<usize>)>) {
    let f = std::env::temp_dir().join(format!("smolplaces-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&f);
    let mut c = binary(&[runtime, workload], &f, env).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(700));
    let status = std::fs::read_to_string(format!("/proc/{0}/task/{0}/status", c.id())).unwrap();
    let main = cpus(status.lines().find_map(|l| l.strip_prefix("Cpus_allowed_list:")).unwrap().trim());
    let mut own: Vec<_> = threads_of(c.id()).into_iter().filter(|t| t.0.starts_with("smol-") || t.0 == "async-io").map(|t| (t.0, t.1)).collect();
    own.sort();
    assert!(c.wait().unwrap().success(), "{workload} {env:?}");
    assert!(std::fs::remove_file(&f).is_ok(), "{workload} {env:?}: no result file");
    // With a pin both are started before the run. Without one smol starts them when it needs them, and `wake` spawns nothing, so it has no pool.
    let pool = own.iter().any(|t| t.0.starts_with("smol-")) || !env.iter().any(|e| e.0 == "ARL_SMOL_PIN_CORE");
    assert!(pool && own.iter().any(|t| t.0 == "async-io"), "{workload} {env:?}: {own:?}");
    (main, own)
}

/// ARL_SMOL_HELPERS: `same` starts smol's threads on the main thread before its pin, so they may use every CPU, the pinned one too.
/// `away` keeps them off that core, and so does a run without the variable. With ARL_KNOBS the start is in another place, so both are run.
#[test]
fn smol_helpers_says_whether_the_pool_may_use_the_pinned_core() {
    let _turn = core_1();
    let all = own_cpus();
    let others: Vec<usize> = all.iter().copied().filter(|&c| c != 1).collect();
    assert!(all.contains(&1) && !others.is_empty(), "needs core 1 and another: {all:?}");
    for (runtime, knobs) in [("smol", None), ("smol", Some("{}")), ("smol-knob", None)] {
        for (set, want) in [(Some("same"), &all), (Some("away"), &others), (None, &others)] {
            let mut env = vec![("ARL_SMOL_PIN_CORE", "1")];
            env.extend(set.map(|v| ("ARL_SMOL_HELPERS", v)));
            env.extend(knobs.map(|v| ("ARL_KNOBS", v)));
            let (main, own) = places(runtime, "spawn", &env);
            assert_eq!(main, [1], "{runtime} {env:?}");
            for (name, on) in &own { assert_eq!(on, want, "{runtime} {env:?}: {name}"); }
        }
    }
}

/// A setting that would not be used, or not as it reads, ends the run before it measures.
#[test]
fn smol_helpers_is_refused_where_it_means_nothing() {
    const PIN: (&str, &str) = ("ARL_SMOL_PIN_CORE", "1");
    let helpers = |v| ("ARL_SMOL_HELPERS", v);
    let mut bad = Vec::new();
    for (what, args, env) in [
        ("another word", ["smol", "spawn"], vec![PIN, helpers("off")]),
        ("an empty word", ["smol", "spawn"], vec![PIN, helpers("")]),
        ("a capital", ["smol", "spawn"], vec![PIN, helpers("Same")]),
        ("another word, with ARL_KNOBS", ["smol", "spawn"], vec![PIN, helpers("off"), ("ARL_KNOBS", "{}")]),
        ("same without a pin", ["smol", "spawn"], vec![helpers("same")]),
        ("away without a pin", ["smol", "spawn"], vec![helpers("away")]),
        ("same without a pin, with ARL_KNOBS", ["smol", "spawn"], vec![helpers("same"), ("ARL_KNOBS", "{}")]),
        ("tokio", ["tokio-ct", "spawn"], vec![PIN, helpers("same")]),
        ("mini", ["mini", "spawn"], vec![PIN, helpers("away")]),
        ("the throughput harness", ["smol", "echo64r"], vec![PIN, helpers("same")]),
    ] {
        let f = std::env::temp_dir().join(format!("smolrefused-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&f);
        let o = binary(&args, &f, &env).output().unwrap();
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        // "unsupported environment variable" is what a binary without the switch says
        if o.status.code() != Some(2) || !said.contains("ARL_SMOL_HELPERS") || said.contains("unsupported") || f.exists() {
            bad.push(format!("{what}: {:?}, result file {}: {said}", o.status.code(), f.exists()));
        }
        let _ = std::fs::remove_file(&f);
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Every line of the stage helpers, as the sweep runs it, in the three tests of the stage.
#[test]
fn every_trial_of_the_stage_helpers_runs_with_its_threads_where_it_says() {
    let _turn = core_1();
    let all = own_cpus();
    let others: Vec<usize> = all.iter().copied().filter(|&c| c != 3).collect();
    assert!(all.contains(&3), "needs core 3: {all:?}");
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/configs/rt2/helpers.trials")).unwrap();
    let lines: Vec<Vec<&str>> = file.lines().filter(|l| !l.starts_with('#')).map(|l| l.split('|').collect()).collect();
    assert_eq!(lines.len(), 5);
    for l in &lines {
        let env: Vec<(&str, &str)> = l[3].split(';').filter(|s| !s.is_empty()).map(|s| s.split_once('=').unwrap()).collect();
        let (want_main, want_own) = match l[0] {
            "smol-base" => (&all[..], &all),
            "smol-old" | "smol-old-aa" => (&[3][..], &all),
            "smol-new" | "smol-new-aa" => (&[3][..], &others),
            t => panic!("a trial that is not of the stage: {t}"),
        };
        for workload in ["spawn", "wake", "echo64"] {
            let (main, own) = places(l[2], workload, &env);
            assert_eq!(main, want_main, "{} {workload}", l[0]);
            for (name, on) in &own { assert_eq!(on, want_own, "{} {workload}: {name}", l[0]); }
        }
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
