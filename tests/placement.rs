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
