//! The workload `order-burst` through its real binary. What must hold, written before the code:
//!
//! - every runtime, with and without its own tool, sends every order once and reads every feed byte;
//! - `plain`, which looks at the marked feed first, is not held up by the other feeds;
//! - `plain-held`, the same loop with the order kept until no feed has anything left, comes out slower, and only in a flood;
//! - a setting that a runtime does not have is refused, and so is a pinned runtime that the exchange could share a CPU with.
use std::process::{Command, Output};

const FLOODS: [&str; 3] = ["order-burst-8", "order-burst-32", "order-burst-64"];

/// One run at a time: each has two threads that never sleep, and cargo starts the tests of a file side by side.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn run(rt: &str, wl: &str, measure_s: &str, knobs: &str) -> (Output, Option<serde_json::Value>) {
    let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
    let out = std::env::temp_dir().join(format!("order-{rt}-{wl}-{}-{:?}.json", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(env!("CARGO_BIN_EXE_order_burst"))
        .args([rt, wl, "0.1", measure_s, out.to_str().unwrap()])
        .envs([("ARL_KNOBS", knobs)])
        .output()
        .unwrap();
    let j = std::fs::read_to_string(&out).ok().map(|t| serde_json::from_str(&t).unwrap());
    let _ = std::fs::remove_file(&out);
    (o, j)
}

fn good(rt: &str, wl: &str, measure_s: &str, knobs: &str) -> Option<serde_json::Value> {
    let (o, j) = run(rt, wl, measure_s, knobs);
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    if o.status.code() == Some(3) {
        eprintln!("NOT RUN here: {rt}: {err}");
        return None;
    }
    assert!(o.status.success(), "{rt} {knobs} {wl}: {err}");
    j
}

/// (name, runtime, settings) of the trials file, without the CPU numbers of the measured host.
fn trials() -> Vec<(String, String, String)> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/configs/order-burst/trials")).unwrap();
    let mut v = Vec::new();
    for l in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let f: Vec<&str> = l.split('|').collect();
        let knobs = f[3].split(';').find_map(|e| e.strip_prefix("ARL_KNOBS=")).unwrap_or("{}");
        let mut k: serde_json::Map<String, serde_json::Value> = serde_json::from_str(knobs).unwrap();
        k.remove("pin_core");
        if f[2] != "rt2" || cfg!(feature = "rt2") {
            v.push((f[0].into(), f[2].into(), serde_json::Value::Object(k).to_string()));
        }
    }
    v
}

#[test]
fn every_trial_sends_every_order_and_reads_every_feed() {
    let all = trials();
    assert!(all.len() >= 14, "{} trials", all.len());
    for (name, rt, knobs) in all {
        for (wl, feeds, orders, messages) in
            [("order-calm", 8, 100, 800), ("order-alone", 8, 100, 20_000), ("order-burst-8", 8, 100, 160_000), ("order-burst-64", 64, 12, 153_600)]
        {
            let Some(j) = good(&rt, wl, "0.4", &knobs) else { continue };
            assert_eq!(j["count"], orders, "{name} {wl}");
            assert_eq!(j["order_feeds"], feeds, "{name} {wl}");
            assert_eq!(j["order_feed_messages"], messages, "{name} {wl}");
            assert!(j["order_feed_kept_up_pct"].as_f64().unwrap() > 0.0, "{name} {wl}");
            assert!(j["order_feed_delay_p99_ns"].as_u64().unwrap() > 0, "{name} {wl}");
            let from_sent = j["order_from_sent_p50_ns"].as_u64().unwrap();
            assert!(from_sent > 0 && j["p50"].as_u64().unwrap() >= from_sent, "{name} {wl}: a message is never sent before its time");
        }
    }
}

/// From the hand-over, as in the decision: on a busy host the exchange itself is late, for both programs alike.
fn median_p50(rt: &str, wl: &str) -> u64 {
    let mut v: Vec<u64> = (0..5).map(|_| good(rt, wl, "1", "{}").unwrap()["order_from_sent_p50_ns"].as_u64().unwrap()).collect();
    v.sort_unstable();
    v[2]
}

/// The planted case. Medians, and far apart, so that a busy host does not decide it.
#[test]
fn an_order_held_behind_the_feeds_is_slower_and_one_sent_at_once_is_not() {
    let (now_alone, held_alone) = (median_p50("plain", "order-alone"), median_p50("plain-held", "order-alone"));
    assert!(held_alone < 3 * now_alone, "no flood, so nothing holds the order: {held_alone} against {now_alone} ns");
    for wl in FLOODS {
        let (now, held) = (median_p50("plain", wl), median_p50("plain-held", wl));
        eprintln!("{wl}: at once {now} ns, held {held} ns; one feed: {now_alone} and {held_alone} ns");
        assert!(held > 2 * now, "{wl}: held {held} ns, at once {now} ns");
        assert!(now < 3 * now_alone, "{wl}: sent at once, {now} ns, against {now_alone} ns with one feed");
    }
}

#[test]
fn what_a_runtime_does_not_have_is_refused() {
    for (rt, knobs, says) in [
        ("compio", r#"{"urgent":"biased"}"#, "compio has no"),
        ("glommio", r#"{"urgent":"biased"}"#, "glommio has no"),
        ("tokio", r#"{"urgent":"latency"}"#, "tokio has no"),
        ("tokio", r#"{"urgnt":"biased"}"#, "unsupported setting urgnt"),
        ("tokio", r#"{"pin_core":0}"#, "ARL_ORDER_CPUS"),
        ("nothing", "{}", "no runtime nothing"),
    ] {
        let (o, j) = run(rt, "order-calm", "0.1", knobs);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "{rt} {knobs}: {err}");
        assert!(j.is_none() && err.contains(says), "{rt} {knobs}: {err}");
    }
    assert_eq!(run("plain", "order-burst-9", "0.1", "{}").0.status.code(), Some(2));
}
