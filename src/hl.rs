//! Hyperliquid public-websocket recording format and replay (public market data only).
//! Recording: JSON lines `{"t_ns": <ns since first message>, "msg": "<raw ws text>"}`.
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const WS_URL: &str = "wss://api.hyperliquid.xyz/ws";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record { pub t_ns: u64, pub msg: String }

/// Public subscription requests (trades + l2Book) for the given coins. No keys, no orders.
pub fn subscribe_msgs(coins: &[&str]) -> Vec<String> {
    coins.iter().flat_map(|c| ["trades", "l2Book"].map(|t|
        serde_json::json!({"method": "subscribe", "subscription": {"type": t, "coin": c}}).to_string())).collect()
}

pub fn parse_recording(s: &str) -> Result<Vec<Record>, String> {
    let mut out: Vec<Record> = Vec::new();
    for (i, l) in s.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let r: Record = serde_json::from_str(l).map_err(|e| format!("line {}: {e}", i + 1))?;
        if out.last().is_some_and(|p| p.t_ns > r.t_ns) { return Err(format!("line {}: timestamps go backwards", i + 1)); }
        out.push(r);
    }
    Ok(out)
}

/// Offsets from replay start at `speed`x (10.0 = ten times faster).
pub fn schedule(recs: &[Record], speed: f64) -> Result<Vec<Duration>, String> {
    if !(speed.is_finite() && speed > 0.0) { return Err(format!("bad speed {speed}")); }
    let t0 = recs.first().map_or(0, |r| r.t_ns);
    Ok(recs.iter().map(|r| Duration::from_nanos(((r.t_ns - t0) as f64 / speed).round() as u64)).collect())
}

/// Replay at `speed`x into `sink`, returning lateness (actual - scheduled) per message.
pub async fn replay<F: FnMut(&str)>(recs: &[Record], speed: f64, mut sink: F) -> Result<Vec<Duration>, String> {
    let sched = schedule(recs, speed)?;
    let start = tokio::time::Instant::now();
    let mut late = Vec::with_capacity(recs.len());
    for (r, off) in recs.iter().zip(sched) {
        tokio::time::sleep_until(start + off).await;
        late.push(start.elapsed().saturating_sub(off));
        sink(&r.msg);
    }
    Ok(late)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fx() -> Vec<Record> { parse_recording(include_str!("../tests/fixtures/hl_sample.jsonl")).unwrap() }
    #[test] fn parses_fixture() { let r = fx(); assert_eq!(r.len(), 4); assert_eq!(r[3].t_ns, 1_000_000_000); assert!(r[1].msg.contains("trades")); }
    #[test] fn rejects_bad_and_unordered() {
        assert!(parse_recording("nope\n").is_err());
        assert!(parse_recording("{\"t_ns\":5,\"msg\":\"a\"}\n{\"t_ns\":1,\"msg\":\"b\"}\n").is_err());
        assert_eq!(parse_recording("\n").unwrap().len(), 0);
    }
    #[test] fn schedule_1x_and_10x() {
        let r = fx();
        assert_eq!(schedule(&r, 1.0).unwrap()[3], Duration::from_secs(1));
        assert_eq!(schedule(&r, 10.0).unwrap()[3], Duration::from_millis(100));
        assert_eq!(schedule(&r, 10.0).unwrap()[1], Duration::from_millis(10));
        assert!(schedule(&r, 0.0).is_err());
    }
    #[test] fn subscribe_is_public_only() {
        let m = subscribe_msgs(&["BTC"]);
        assert_eq!(m.len(), 2);
        for s in &m { let v: serde_json::Value = serde_json::from_str(s).unwrap(); assert_eq!(v["method"], "subscribe"); assert_eq!(v["subscription"]["coin"], "BTC"); }
    }
    #[tokio::test(flavor = "current_thread")]
    async fn replay_10x_delivers_in_order_and_paced() {
        let r = fx(); let mut got = Vec::new();
        let t = std::time::Instant::now();
        let late = replay(&r, 10.0, |m| got.push(m.to_string())).await.unwrap();
        let el = t.elapsed();
        assert_eq!(got, r.iter().map(|x| x.msg.clone()).collect::<Vec<_>>());
        assert_eq!(late.len(), 4);
        assert!(el >= Duration::from_millis(100) && el < Duration::from_millis(900), "{el:?}");
    }
}
