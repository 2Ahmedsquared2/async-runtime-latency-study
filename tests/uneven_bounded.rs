// Review finding: under overload `uneven` must stop at the deadline, not drain a backlog.
use async_runtime_latency::workloads as wl;
use std::time::{Duration, Instant};
#[test]
fn uneven_smol_stops_near_deadline() {
    let t = Instant::now();
    let h = smol::block_on(wl::uneven_smol(Duration::from_millis(300)));
    assert!(t.elapsed() < Duration::from_secs(3), "ran {:?}", t.elapsed());
    assert!((h.measured.len() + h.censored.len()) >= 2_700, "unsent probes must be recorded as censored, got {}", (h.measured.len() + h.censored.len()));
}
#[test]
fn uneven_tokio_stops_near_deadline() {
    let t = Instant::now();
    let h = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
        .block_on(wl::uneven_tokio(Duration::from_millis(300)));
    assert!(t.elapsed() < Duration::from_secs(3), "ran {:?}", t.elapsed());
    assert!((h.measured.len() + h.censored.len()) >= 2_700, "got {}", (h.measured.len() + h.censored.len()));
}
