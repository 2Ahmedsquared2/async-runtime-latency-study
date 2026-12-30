//! Where the `wake` notifier thread runs. One rule for every runtime: the cores the process
//! could use at start, minus the runtime's own core. A new thread inherits the mask of the
//! thread that starts it, so a notifier started from a pinned runtime thread would share its core.
use std::sync::{Mutex, OnceLock};

static START: OnceLock<Vec<usize>> = OnceLock::new();

/// Cores for the notifier: `start` without `runtime`. When nothing is left (an unpinned
/// runtime, or a process given one core by taskset) it stays on the start cores.
pub fn notifier_cpus(start: &[usize], runtime: &[usize]) -> Vec<usize> {
    let rest: Vec<usize> = start.iter().copied().filter(|c| !runtime.contains(c)).collect();
    if rest.is_empty() { start.to_vec() } else { rest }
}

/// Keep the process's cores. Call first in `main`, before any pin and any other thread.
pub fn remember_start_cpus() { START.get_or_init(current_cpus); }

/// Take `cpu` from the calling thread, and so from every thread that it starts later. Call before any other thread exists.
pub fn leave_cpu(cpu: usize) -> Result<(), String> {
    let now = current_cpus();
    if !now.contains(&cpu) { return Err(format!("CPU {cpu} is not one that this process may use")); }
    let rest: Vec<usize> = now.into_iter().filter(|&c| c != cpu).collect();
    if rest.is_empty() { return Err(format!("CPU {cpu} is the only one that this process may use")); }
    set_cpus(&rest);
    Ok(())
}

/// Start the notifier from the runtime's thread and place it with [`notifier_cpus`] before `body` runs.
pub fn spawn_notifier<T: Send + 'static, F: FnOnce() -> T + Send + 'static>(body: F) -> std::thread::JoinHandle<T> {
    let start = START.get().expect("remember_start_cpus() runs first in main");
    let cpus = notifier_cpus(start, &current_cpus());
    std::thread::spawn(move || {
        set_cpus(&cpus);
        if std::env::var_os("ARL_REPORT_THREADS").is_some() {
            eprintln!("notifier_affinity={}", current_cpus().iter().map(|c| c.to_string()).collect::<Vec<_>>().join(","));
        }
        body()
    })
}

/// The wakes that the notifier of `wake` sent from each CPU. It is free to move, and where it runs decides much of a wake's time.
/// The counts are on the notifier's own stack, so no other thread touches their cache lines and counting allocates nothing.
pub struct WakeCpus([u64; libc::CPU_SETSIZE as usize]);

static WAKE_CPUS: Mutex<Option<Vec<(usize, u64)>>> = Mutex::new(None);

impl WakeCpus {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self { WakeCpus([0; libc::CPU_SETSIZE as usize]) }

    /// Count one wake for the CPU that the caller is on. Call after the stamp and the notify, so it is outside the timed span.
    #[inline]
    pub fn count(&mut self) {
        // SAFETY: takes nothing and returns a number, -1 when it fails.
        let cpu = unsafe { libc::sched_getcpu() };
        match self.0.get_mut(cpu as usize) { Some(n) => *n += 1, None => refuse_cpu(cpu) }
    }

    /// Keep the counts for the record, when the last wake was sent.
    pub fn keep(self) {
        *WAKE_CPUS.lock().unwrap() = Some(self.0.into_iter().enumerate().filter(|&(_, n)| n > 0).collect());
    }
}

/// `(cpu, wakes)` in the order of the CPUs, warm-up included. Nothing when no notifier of `wake` ran to its end.
pub fn wakes_per_cpu() -> Option<Vec<(usize, u64)>> { WAKE_CPUS.lock().unwrap().clone() }

/// Run `start` on a thread that may use the CPUs of the caller except `cpu`, and wait for it. The threads that it starts get the same CPUs.
/// For the helper threads of a runtime that will be pinned to `cpu`: call it before that pin. When `cpu` is the only one, it stays.
pub fn start_off_cpu(cpu: usize, start: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let cpus = notifier_cpus(&current_cpus(), &[cpu]);
    std::thread::spawn(move || { set_cpus(&cpus); start() }).join().map_err(|_| "the helper threads did not start".to_string())
}

/// A wrong placement would be measured as if it were the right one, so a failed call ends the run.
fn refuse(call: &str) -> ! {
    eprintln!("notifier placement: {call}: {}", std::io::Error::last_os_error());
    std::process::exit(2)
}

/// -1 is a failed call. Any other number is a CPU without a place in the counts, and then no call failed that could say why.
#[cold]
fn refuse_cpu(cpu: libc::c_int) -> ! {
    if cpu < 0 { refuse("sched_getcpu"); }
    eprintln!("notifier placement: a wake was sent from CPU {cpu}, and only CPUs below {} can be counted", libc::CPU_SETSIZE);
    std::process::exit(2)
}

fn current_cpus() -> Vec<usize> {
    // SAFETY: zeroed cpu_set_t filled by sched_getaffinity for the calling thread.
    let mut s: libc::cpu_set_t = unsafe { std::mem::zeroed() };
    if unsafe { libc::sched_getaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &mut s) } != 0 { refuse("sched_getaffinity"); }
    (0..libc::CPU_SETSIZE as usize).filter(|&i| unsafe { libc::CPU_ISSET(i, &s) }).collect()
}

fn set_cpus(cs: &[usize]) {
    // SAFETY: zeroed cpu_set_t with indices read from a cpu_set_t, applied to the calling thread.
    let r = unsafe {
        let mut s: libc::cpu_set_t = std::mem::zeroed();
        for &c in cs { libc::CPU_SET(c, &mut s); }
        libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &s)
    };
    if r != 0 { refuse("sched_setaffinity"); }
}
