//! Scratch: what the `wake` measurement needs to say who slept, where the notifier ran and what it used.
//! Nothing here runs between the stamp and the end of a wake.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static CPUS: [AtomicU64; 64] = [const { AtomicU64::new(0) }; 64];
pub static WARM_WAKES: AtomicU64 = AtomicU64::new(0);
pub static PARKS: AtomicU64 = AtomicU64::new(0);

/// A stamp with cache lines of its own (`X_STAMP=own`), in place of the one inside the `Arc`.
#[repr(align(256))]
pub struct Padded(pub AtomicU64);
pub static OWN_STAMP: Padded = Padded(AtomicU64::new(0));

pub fn is(var: &str, value: &str) -> bool {
    std::env::var(var).is_ok_and(|v| v == value)
}

/// After a notification: which CPU this thread is on. Read from memory the kernel shares, no kernel call.
pub fn note_cpu() {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: no arguments; returns the CPU or -1.
        let c = unsafe { libc::sched_getcpu() };
        if let Some(n) = usize::try_from(c).ok().and_then(|c| CPUS.get(c)) {
            n.fetch_add(1, Relaxed);
        }
    }
}

/// `X_NOTIFIER_CPU=n`: put the calling thread on that CPU.
pub fn place_notifier() {
    if let Ok(v) = std::env::var("X_NOTIFIER_CPU") {
        let id = v.parse().expect("X_NOTIFIER_CPU: a CPU number");
        assert!(core_affinity::set_for_current(core_affinity::CoreId { id }), "X_NOTIFIER_CPU: cannot use CPU {id}");
    }
}

#[cfg(target_os = "linux")]
fn tid() -> i64 {
    // SAFETY: no arguments, cannot fail.
    unsafe { libc::syscall(libc::SYS_gettid) }
}
#[cfg(not(target_os = "linux"))]
fn tid() -> i64 {
    0
}

/// At the end of the notifier thread.
pub fn notifier_done() {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: writes one timespec.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    let cpus: Vec<String> = CPUS.iter().enumerate().filter(|(_, n)| n.load(Relaxed) > 0).map(|(c, n)| format!("{c}:{}", n.load(Relaxed))).collect();
    eprintln!("x-notifier tid={} vcsw={} cpu_us={} cpus={}", tid(), crate::thread_vcsw(), t.tv_sec * 1_000_000 + t.tv_nsec / 1000, cpus.join(","));
}

/// At the end of the owner thread. All counts are over the whole run, the warm-up too.
pub fn owner_done(measured: u64) {
    eprintln!("x-owner tid={} vcsw={} wakes={} parks={}", tid(), crate::thread_vcsw(), measured + WARM_WAKES.load(Relaxed), PARKS.load(Relaxed));
}
