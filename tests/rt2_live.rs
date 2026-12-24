//! The examples against the real public feeds (`--features rt2-hyper`). They need the network, so they are ignored:
//! `cargo test --release --features rt2-hyper --test rt2_live -- --ignored --nocapture`.
#![cfg(feature = "rt2-hyper")]

#[allow(dead_code)]
#[path = "../examples/rt2_http_price.rs"]
mod http_price;
#[allow(dead_code)]
#[path = "../examples/rt2_soak.rs"]
mod soak;
#[allow(dead_code)]
#[path = "../examples/rt2_ws_prices.rs"]
mod ws_prices;

use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

fn is_a_price(bid: f64, ask: f64) -> bool {
    bid > 0.0 && ask >= bid && ask < bid * 1.1
}

#[test]
#[ignore = "network"]
fn both_websocket_streams_give_prices() {
    let mut seen = BTreeMap::<&str, u32>::new();
    ws_prices::run(Duration::from_secs(20), |q| {
        let n = seen.entry(q.venue).or_default();
        if *n < 3 {
            println!("{q:?}");
        }
        *n += 1;
        assert!(is_a_price(q.bid, q.ask), "{q:?}");
    })
    .unwrap();
    println!("prices in 20 s: {seen:?}");
    assert_eq!(seen.keys().copied().collect::<Vec<_>>(), ["coinbase", "kraken"]);
}

#[test]
#[ignore = "network"]
fn the_http_price_parses() {
    let price = http_price::run(Duration::from_secs(20)).unwrap();
    println!("{price:?}");
    assert!(is_a_price(price.bid, price.ask), "{price:?}");
}

#[test]
#[ignore = "network"]
fn the_soak_reports_messages_and_prices_from_both_streams() {
    let mut out = Vec::new();
    soak::run(soak::Setup::public(), Duration::from_secs(30), Duration::from_secs(90), &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    println!("{out}");
    let lines: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert!(lines[0]["commit"].is_string());
    assert_eq!(lines[0]["idle"], "park");
    assert_eq!(lines[0]["streams"].as_array().unwrap().len(), 2);
    assert_eq!(lines.len(), 4, "the first line and three reports");
    for report in &lines[1..] {
        for feed in ["coinbase", "kraken"] {
            assert!(report[feed]["messages"].as_u64().unwrap() > 0, "{report}");
            assert!(report[feed]["bytes"].as_u64().unwrap() > 0, "{report}");
            assert!(report[feed]["prices"].as_u64().unwrap() > 0, "{report}");
        }
        assert!(report["resident_kb"].as_u64().unwrap() > 0);
        assert!(report["cpu_ms"].is_u64() && report["errors"].is_object());
    }
    // One request a minute: at the start and at 60 s.
    assert_eq!(lines[1..].iter().filter(|r| r["http"]["ok"] == true).count(), 2, "{out}");
}

#[test]
fn the_soak_gives_up_on_a_body_without_end() {
    use async_runtime_latency::rt2::Runtime;
    use http_body_util::Full;
    use hyper::body::Bytes;
    let read = |len| Runtime::new().block_on(soak::read_body(Full::new(Bytes::from(vec![b'x'; len]))));
    assert_eq!(read(1 << 20).unwrap().len(), 1 << 20);
    assert_eq!(read((1 << 20) + 1).unwrap_err(), "http, body over 1 MB");
}

#[test]
fn the_soak_writes_utc_dates() {
    for (secs, text) in [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_399, "2000-02-28T23:59:59Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (951_868_800, "2000-03-01T00:00:00Z"),
        (1_798_761_599, "2026-12-31T23:59:59Z"),
        (1_798_761_600, "2027-01-01T00:00:00Z"),
    ] {
        assert_eq!(soak::rfc3339(secs), text);
    }
}
