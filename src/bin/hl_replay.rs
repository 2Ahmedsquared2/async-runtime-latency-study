//! Replay a recorded Hyperliquid public feed at Nx speed (via `replay::play_tokio`) through a
//! tokio channel to a consumer task, printing lateness and handoff percentiles as JSON.
//! Usage: hl_replay <recording.jsonl> <speed, e.g. 1 or 10>
use async_runtime_latency::{hl, replay, workloads::hist};
use hdrhistogram::Histogram;

fn pct(h: &Histogram<u64>) -> String {
    format!("{{\"n\":{},\"p50_ns\":{},\"p99_ns\":{},\"p999_ns\":{},\"max_ns\":{}}}",
        h.len(), h.value_at_quantile(0.5), h.value_at_quantile(0.99), h.value_at_quantile(0.999), h.max())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 3 { eprintln!("usage: hl_replay <recording.jsonl> <speed>"); std::process::exit(2); }
    let ev = replay::parse(&std::fs::read_to_string(&a[1]).expect("read recording")).expect("parse");
    let speed: f64 = a[2].parse().expect("speed");
    let ev = hl::at_speed(&ev, speed).expect("speed");
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(std::time::Instant, usize)>();
        let consumer = tokio::spawn(async move {
            let mut h = hist();
            while let Some((sent, len)) = rx.recv().await {
                std::hint::black_box(len);
                h.saturating_record((sent.elapsed().as_nanos() as u64).max(1));
            }
            h
        });
        let late = replay::play_tokio(&ev, |e| { let _ = tx.send((std::time::Instant::now(), e.msg.len())); }).await;
        drop(tx);
        let hand = consumer.await.unwrap();
        println!("{{\"speed\":{speed},\"messages\":{},\"lateness\":{},\"handoff\":{}}}", ev.len(), pct(&late), pct(&hand));
    });
}
