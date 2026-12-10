//! Replay a recorded Hyperliquid public feed at Nx speed through a tokio channel to a consumer
//! task (the harness side) and print lateness/handoff percentiles as JSON.
//! Usage: hl_replay <recording.jsonl> <speed, e.g. 1 or 10>
#[path = "../hl.rs"] #[allow(dead_code)] mod hl;
use hdrhistogram::Histogram;

fn pct(h: &Histogram<u64>) -> String {
    format!("{{\"n\":{},\"p50_ns\":{},\"p99_ns\":{},\"p999_ns\":{},\"max_ns\":{}}}",
        h.len(), h.value_at_quantile(0.5), h.value_at_quantile(0.99), h.value_at_quantile(0.999), h.max())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 3 { eprintln!("usage: hl_replay <recording.jsonl> <speed>"); std::process::exit(2); }
    let recs = hl::parse_recording(&std::fs::read_to_string(&a[1]).expect("read recording")).expect("parse");
    let speed: f64 = a[2].parse().expect("speed");
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(std::time::Instant, usize)>();
        let consumer = tokio::spawn(async move {
            let mut h = Histogram::<u64>::new_with_bounds(1, 60_000_000_000, 3).unwrap();
            while let Some((sent, len)) = rx.recv().await {
                std::hint::black_box(len);
                h.saturating_record(sent.elapsed().as_nanos() as u64);
            }
            h
        });
        let late = hl::replay(&recs, speed, |m| { let _ = tx.send((std::time::Instant::now(), m.len())); }).await.expect("replay");
        drop(tx);
        let hand = consumer.await.unwrap();
        let mut lh = Histogram::<u64>::new_with_bounds(1, 60_000_000_000, 3).unwrap();
        for d in late { lh.saturating_record(d.as_nanos() as u64); }
        println!("{{\"speed\":{speed},\"messages\":{},\"lateness\":{},\"handoff\":{}}}", recs.len(), pct(&lh), pct(&hand));
    });
}
