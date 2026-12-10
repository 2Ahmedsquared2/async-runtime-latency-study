//! Coordinated omission: probes run on a fixed 100 µs schedule and latency is
//! measured from each probe's due time, so a stalled runtime cannot hide delay.
use async_runtime_latency::workloads;
use std::time::Duration;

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
    let dur = Duration::from_millis(300);
    let h = smol::block_on(smol::LocalExecutor::new().run(async { workloads::uneven_smol(dur).await }));
    let expected = dur.as_micros() as u64 / 100;
    assert!((h.measured.len() + h.censored.len()) >= expected * 9 / 10, "only {} of {expected} probes recorded", (h.measured.len() + h.censored.len()));
    assert!(h.measured.max().max(h.censored.max()) >= 1_000_000, "max {} ns hides the stalls", h.measured.max().max(h.censored.max()));
}

#[test]
fn echo_tokio_runs_on_a_fixed_schedule() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let dur = Duration::from_millis(300);
    let h = rt.block_on(workloads::echo_tokio(64, dur));
    let expected = dur.as_micros() as u64 / 100;
    // One sample per due slot: a closed loop records as many as it can finish instead.
    assert!(h.len() >= expected * 9 / 10 && h.len() <= expected * 11 / 10, "{} samples, expected ~{expected}", h.len());
}

#[test]
fn echo_smol_runs_on_a_fixed_schedule() {
    let dur = Duration::from_millis(300);
    let ex = std::sync::Arc::new(smol::Executor::new());
    let h = smol::block_on(ex.run(workloads::echo_smol(64, dur)));
    let expected = dur.as_micros() as u64 / 100;
    assert!(h.len() >= expected * 9 / 10 && h.len() <= expected * 11 / 10, "{} samples, expected ~{expected}", h.len());
}
