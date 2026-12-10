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

#[test]
fn base64_padding_matches_rfc4648() {
    assert_eq!(base64(b"Man"), "TWFu");
    assert_eq!(base64(b"Ma"), "TWE=");
    assert_eq!(base64(b"M"), "TQ==");
    assert_eq!(base64(b""), "");
}
