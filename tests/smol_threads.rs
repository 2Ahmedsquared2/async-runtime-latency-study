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

/// The real binary, seen from outside: the main thread on core 1, smol's threads on the others.
#[cfg(target_os = "linux")]
#[test]
fn smol_pin_core_leaves_the_pool_unpinned() {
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
