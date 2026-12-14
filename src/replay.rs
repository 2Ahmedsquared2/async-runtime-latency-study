use hdrhistogram::Histogram;
use serde::Deserialize;
use std::time::{Duration, Instant};
use tokio::time::{sleep_until, Instant as TokioInstant};

#[derive(Debug, Clone)]
pub struct Event {
    pub offset_ns: u64,
    pub msg: String,
}

#[derive(Deserialize)]
struct RawEvent {
    t_ns: u64,
    msg: String,
}

/// Parse JSONL lines `{t_ns,msg}`, skipping blank lines. Offsets are relative to
/// the first event. Returns an error if `t_ns` decreases.
pub fn parse(src: &str) -> Result<Vec<Event>, String> {
    let mut out = Vec::new();
    let mut base: Option<u64> = None;
    let mut prev: Option<u64> = None;
    for (i, line) in src.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let raw: RawEvent = serde_json::from_str(line)
            .map_err(|e| format!("line {}: {}", i + 1, e))?;
        if let Some(p) = prev {
            if raw.t_ns < p {
                return Err(format!(
                    "line {}: decreasing t_ns {} < {}",
                    i + 1,
                    raw.t_ns,
                    p
                ));
            }
        }
        prev = Some(raw.t_ns);
        let b = *base.get_or_insert(raw.t_ns);
        out.push(Event {
            offset_ns: raw.t_ns.saturating_sub(b),
            msg: raw.msg,
        });
    }
    Ok(out)
}

/// Pace `events` at their recorded offsets with `tokio::time::sleep_until`.
/// Invokes `sink` for each event and records lateness (ns late vs schedule).
pub async fn play_tokio(
    events: &[Event],
    mut sink: impl FnMut(&Event),
) -> Histogram<u64> {
    let mut h = crate::workloads::hist();
    let start = Instant::now();
    let tokio_start = TokioInstant::now();
    for ev in events {
        let deadline = tokio_start + Duration::from_nanos(ev.offset_ns);
        sleep_until(deadline).await;
        let late = start
            .elapsed()
            .as_nanos()
            .saturating_sub(ev.offset_ns as u128) as u64;
        sink(ev);
        crate::workloads::record_ns(&mut h, late);
    }
    h
}
