//! ARL_SMOL_PIN_CORE pins the block_on thread only. A new thread inherits the mask of the
//! thread that starts it, so smol's own threads must all exist before the pin.
//! The only test of its file: it counts the threads of its process, and the test harness starts one for each test beside it.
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
