//! Hyperliquid PUBLIC websocket helpers (market data only: no keys, no orders) and
//! speed scaling for `replay` (1x, 10x, ...). Recording format is `replay`'s `{t_ns,msg}` JSONL.
use crate::replay::Event;

pub const WS_URL: &str = "wss://api.hyperliquid.xyz/ws";

/// Public subscription requests (trades + l2Book) for the given coins.
pub fn subscribe_msgs(coins: &[&str]) -> Vec<String> {
    coins.iter().flat_map(|c| ["trades", "l2Book"].map(|t|
        serde_json::json!({"method": "subscribe", "subscription": {"type": t, "coin": c}}).to_string())).collect()
}

/// Copy of `events` with offsets divided by `speed` (10.0 = ten times faster).
pub fn at_speed(events: &[Event], speed: f64) -> Result<Vec<Event>, String> {
    if !(speed.is_finite() && speed > 0.0) { return Err(format!("bad speed {speed}")); }
    Ok(events.iter().map(|e| Event { offset_ns: (e.offset_ns as f64 / speed).round() as u64, msg: e.msg.clone() }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::{parse, play_tokio};
    use std::time::{Duration, Instant};
    fn fx() -> Vec<Event> { parse(include_str!("../tests/fixtures/hl_sample.jsonl")).unwrap() }
    #[test] fn speed_1x_and_10x() {
        let e = fx(); let last = e.last().unwrap().offset_ns;
        assert_eq!(at_speed(&e, 1.0).unwrap().last().unwrap().offset_ns, last);
        assert_eq!(at_speed(&e, 10.0).unwrap().last().unwrap().offset_ns, last / 10);
        assert_eq!(at_speed(&e, 10.0).unwrap()[1].msg, e[1].msg);
        assert!(at_speed(&e, 0.0).is_err() && at_speed(&e, f64::NAN).is_err());
    }
    #[test] fn subscribe_is_public_only() {
        let m = subscribe_msgs(&["BTC"]);
        assert_eq!(m.len(), 2);
        for s in &m { let v: serde_json::Value = serde_json::from_str(s).unwrap(); assert_eq!(v["method"], "subscribe"); assert_eq!(v["subscription"]["coin"], "BTC"); }
    }
    #[tokio::test(flavor = "current_thread")]
    async fn replay_10x_is_paced_and_ordered() {
        let e = fx(); let fast = at_speed(&e, 10.0).unwrap(); let mut got = Vec::new();
        let t = Instant::now();
        let h = play_tokio(&fast, |ev| got.push(ev.msg.clone())).await;
        let el = t.elapsed();
        assert_eq!(got, e.iter().map(|x| x.msg.clone()).collect::<Vec<_>>());
        assert_eq!(h.len(), e.len() as u64);
        let want = Duration::from_nanos(e.last().unwrap().offset_ns / 10);
        assert!(el >= want && el < want * 5, "{el:?} vs {want:?}");
    }
}
