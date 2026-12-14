//! Coordinated omission: probes run on a fixed 100 µs schedule and latency is
//! measured from each probe's due time, so a stalled runtime cannot hide delay.
use async_runtime_latency::workloads;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// `smol::spawn` runs on one process-wide executor with a single thread, and
/// cargo runs the tests of this file in parallel in one process. Without a turn
/// each, uneven_smol's 1 µs .. 5 ms CPU bursts sit on the thread that echo_smol's
/// server needs, and the echo does one round trip per pair of bursts (~60 in
/// 300 ms). The benchmark runs one workload per process, so it never shares.
fn smol_global_executor() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    // A failed test must not fail the other one too.
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

#[test]
fn uneven_tokio_records_every_scheduled_probe_on_a_stalled_runtime() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let dur = Duration::from_millis(300);
    let h = rt.block_on(workloads::uneven_tokio(dur));
    let expected = dur.as_micros() as u64 / 100; // 3000 due probes
    assert!((h.measured.len() + h.censored.len()) >= expected * 9 / 10, "only {} of {expected} probes recorded", (h.measured.len() + h.censored.len()));
    // Background bursts up to 5 ms block the only thread; that delay must show up.
    assert!(h.measured.max().max(h.censored.max()) >= 1_000_000, "max {} ns hides the stalls", h.measured.max().max(h.censored.max()));
}

#[test]
fn uneven_smol_records_every_scheduled_probe_on_a_stalled_runtime() {
    let _turn = smol_global_executor();
    let dur = Duration::from_millis(300);
    let h = smol::block_on(smol::LocalExecutor::new().run(async { workloads::uneven_smol(dur).await }));
    let expected = dur.as_micros() as u64 / 100;
    assert!((h.measured.len() + h.censored.len()) >= expected * 9 / 10, "only {} of {expected} probes recorded", (h.measured.len() + h.censored.len()));
    assert!(h.measured.max().max(h.censored.max()) >= 1_000_000, "max {} ns hides the stalls", h.measured.max().max(h.censored.max()));
}

// A3: echo is a closed loop on every runtime (write, read back, record), so it
// finishes far more round trips than the old 100 µs schedule's ~3000.
#[test]
fn echo_tokio_is_closed_loop() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let h = rt.block_on(workloads::echo_tokio(64, Duration::ZERO, Duration::from_millis(300)));
    assert!(h.len() > 4000, "{} samples: still paced?", h.len());
}

#[test]
fn echo_smol_is_closed_loop() {
    let _turn = smol_global_executor();
    let ex = std::sync::Arc::new(smol::Executor::new());
    let h = smol::block_on(ex.run(workloads::echo_smol(64, Duration::ZERO, Duration::from_millis(300))));
    assert!(h.len() > 4000, "{} samples: still paced?", h.len());
}
