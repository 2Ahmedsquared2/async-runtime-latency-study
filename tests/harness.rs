use async_runtime_latency::{fakex, replay, workloads};

#[test]
fn replay_parses_jsonl_and_schedules_relative_offsets() {
    let src = "{\"t_ns\":1000,\"msg\":\"a\"}\n{\"t_ns\":1500,\"msg\":\"b\"}\n\n{\"t_ns\":4000,\"msg\":\"c\"}\n";
    let evs = replay::parse(src).unwrap();
    assert_eq!(evs.len(), 3);
    assert_eq!(evs.iter().map(|e| e.offset_ns).collect::<Vec<_>>(), vec![0, 500, 3000]);
    assert_eq!(evs[2].msg, "c");
}

#[test]
fn replay_rejects_non_monotonic_timestamps() {
    assert!(replay::parse("{\"t_ns\":5,\"msg\":\"a\"}\n{\"t_ns\":4,\"msg\":\"b\"}\n").is_err());
}

#[test]
fn fake_exchange_acks_valid_order_and_rejects_bad_signature() {
    let key = fakex::ThrowawayKey::generate();
    let ord = fakex::Order { cloid: 7, coin: "BTC".into(), is_buy: true, px: 100.0, sz: 0.01 };
    let line = fakex::encode(&key, &ord);
    assert_eq!(fakex::handle(&key, &line), "{\"ack\":7}");
    let bad = line.replacen("\"sig\":\"", "\"sig\":\"00", 1);
    assert!(fakex::handle(&key, &bad).starts_with("{\"reject\""));
}

#[test]
fn fanout_and_uneven_produce_samples_on_tokio_mt() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let h = rt.block_on(workloads::fanout_tokio(16, std::time::Duration::from_millis(50)));
    assert!(!h.is_empty());
    let h = rt.block_on(workloads::uneven_tokio(std::time::Duration::from_millis(50)));
    assert!(!h.measured.is_empty());
}
