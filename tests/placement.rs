//! Where the wake notifier runs: the cores the process could use at start, minus the
//! runtime's own core. The same rule for every runtime.
use async_runtime_latency::placement::notifier_cpus;

#[test]
fn pinned_runtime_leaves_every_other_start_core_to_the_notifier() {
    assert_eq!(notifier_cpus(&[0, 1, 2, 3], &[1]), [0, 2, 3]);
    assert_eq!(notifier_cpus(&[0, 1, 2, 3], &[3]), [0, 1, 2]);
    assert_eq!(notifier_cpus(&[0, 1, 2, 3], &[0]), [1, 2, 3]);
}

#[test]
fn notifier_never_leaves_the_cores_given_at_start() {
    assert_eq!(notifier_cpus(&[2, 3, 4, 5], &[3]), [2, 4, 5]);
    // One core given (taskset -c 1): nothing else is allowed, so both threads share it.
    assert_eq!(notifier_cpus(&[1], &[1]), [1]);
}

#[test]
fn unpinned_runtime_keeps_the_start_cores() {
    assert_eq!(notifier_cpus(&[0, 1, 2, 3], &[0, 1, 2, 3]), [0, 1, 2, 3]);
}

#[cfg(target_os = "linux")]
mod count {
    use async_runtime_latency::placement::{wakes_per_cpu, WakeCpus};
    use std::sync::atomic::{AtomicI32, Ordering::SeqCst};

    static CPU: AtomicI32 = AtomicI32::new(0);

    /// Stands in front of libc's function in this test program: the CPU is the one that the test wants, and -1 fails with ENOSYS.
    #[no_mangle]
    extern "C" fn sched_getcpu() -> libc::c_int {
        let cpu = CPU.load(SeqCst);
        // SAFETY: the errno of this thread.
        unsafe { *libc::__errno_location() = if cpu < 0 { libc::ENOSYS } else { 0 } };
        cpu
    }

    /// The mask has room for the CPUs 0 to 1023. A wake from another one ends the run, and the message names that CPU:
    /// no call failed, so there is no system error to report. When the call does fail, its error is the reason.
    #[test]
    fn a_cpu_that_cannot_be_counted_is_named() {
        const ASK: &str = "PLACEMENT_TEST_CPU";
        if let Ok(cpu) = std::env::var(ASK) {
            CPU.store(cpu.parse().unwrap(), SeqCst);
            let mut wakes = WakeCpus::new();
            wakes.count();
            wakes.keep();
            assert_eq!(wakes_per_cpu(), Some(vec![(cpu.parse().unwrap(), 1)]));
            return;
        }
        // The run ends in `count`, so each number gets a process of its own.
        let run = |cpu: &str| {
            let o = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "count::a_cpu_that_cannot_be_counted_is_named", "--nocapture"])
                .env(ASK, cpu).output().unwrap();
            (o.status.code(), String::from_utf8_lossy(&o.stderr).into_owned())
        };
        for cpu in ["0", "1023"] {
            let (code, err) = run(cpu);
            assert_eq!(code, Some(0), "{cpu}: {err}");
        }
        for cpu in ["1024", "4096"] {
            let (code, err) = run(cpu);
            assert_eq!(code, Some(2), "{cpu}: {err}");
            assert!(err.contains(&format!("CPU {cpu}")) && err.contains("below 1024"), "{cpu}: {err}");
            assert!(!err.contains("os error"), "{cpu}: {err}");
        }
        let (code, err) = run("-1");
        assert_eq!(code, Some(2), "{err}");
        assert!(err.contains("sched_getcpu") && err.contains(&format!("os error {}", libc::ENOSYS)), "{err}");
    }
}
