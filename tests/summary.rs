use async_runtime_latency::{base64, summarize};
use hdrhistogram::Histogram;

#[test]
fn percentiles_of_uniform_1_to_1000() {
    let mut h = Histogram::<u64>::new_with_bounds(1, 60_000_000_000, 3).unwrap();
    for v in 1..=1000 { h.record(v).unwrap(); }
    let s = summarize("smol", "spawn", &h);
    assert_eq!(s.count, 1000);
    assert_eq!(s.p50, 500);
    assert_eq!(s.p90, 900);
    assert_eq!(s.p99, 990);
    assert_eq!(s.p999, 999);
    assert_eq!(s.max, 1000);
    assert!((s.mean - 500.5).abs() < 0.5);
}

// One very long stall must not lose the cell: it counts as the 60 s top value, and the output says so.
#[test]
fn a_sample_above_60_s_is_kept_as_the_top_value() {
    use async_runtime_latency::workloads::{hist, record_ns};
    let mut h = hist();
    for s in [61, 70, 3600] { record_ns(&mut h, s * 1_000_000_000); }
    record_ns(&mut h, 0); // still recorded as 1 ns
    record_ns(&mut h, 500);
    let o = summarize("smol", "spawn", &h);
    assert_eq!((o.count, o.capped_count), (5, 3));
    assert!(h.equivalent(h.max(), 60_000_000_000), "max {}", h.max());
    assert_eq!(h.min(), 1);
}

#[test]
fn normal_samples_are_not_counted_as_capped() {
    use async_runtime_latency::workloads::{hist, record_ns};
    let mut h = hist();
    for ns in [1, 1000, 5_000_000_000, 59_000_000_000] { record_ns(&mut h, ns); }
    assert_eq!(summarize("smol", "spawn", &h).capped_count, 0);
    assert_eq!(summarize("smol", "spawn", &hist()).capped_count, 0);
}

#[test]
fn base64_padding_matches_rfc4648() {
    assert_eq!(base64(b"Man"), "TWFu");
    assert_eq!(base64(b"Ma"), "TWE=");
    assert_eq!(base64(b"M"), "TQ==");
    assert_eq!(base64(b""), "");
}
