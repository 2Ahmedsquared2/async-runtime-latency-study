//! The program `task_turns` through its real binary: every case gives a time on both runtimes, and `handover` the counts that follow
//! from the order in which each runtime runs its tasks.
use serde_json::Value;
use std::process::{Command, Output};

fn run(rt: &str, case: &str) -> (Output, Option<Value>) {
    let out = std::env::temp_dir().join(format!("turns-{rt}-{case}-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(env!("CARGO_BIN_EXE_task_turns")).args([rt, case, "2000", out.to_str().unwrap()]).output().unwrap();
    let j = std::fs::read_to_string(&out).ok().map(|t| serde_json::from_str(&t).unwrap());
    let _ = std::fs::remove_file(&out);
    (o, j)
}

fn record(rt: &str, case: &str) -> Value {
    let (o, j) = run(rt, case);
    assert!(o.status.success(), "{rt} {case}: {}", String::from_utf8_lossy(&o.stderr));
    j.unwrap()
}

#[test]
fn every_case_gives_a_time_on_both_runtimes() {
    let runtimes = if cfg!(feature = "rt2") { &["tokio", "rt2"][..] } else { &["tokio"] };
    for rt in runtimes {
        for case in ["yield-1", "yield-32", "ping-pong", "yield-1-beside", "yield-32-beside", "ping-pong-beside"] {
            let ns = record(rt, case)["ns_per_turn"].as_f64().unwrap();
            assert!(ns > 0.0, "{rt} {case}: {ns}");
        }
    }
}

/// The two tasks run up to 61 times between two polls of the main future, so nearly every message arrives at once.
#[test]
fn on_tokio_most_messages_between_two_tasks_do_not_wait_for_the_main_future() {
    let r = record("tokio", "handover");
    assert_eq!((r["median_reads"].as_u64(), r["most_reads"].as_u64()), (Some(0), Some(512)), "{r}");
}

/// The same with up to 64 polls: of the 64 messages in a trip only the last one waits, for one share of the main future.
#[cfg(feature = "rt2")]
#[test]
fn on_rt2_most_messages_between_two_tasks_do_not_wait_for_the_main_future() {
    let r = record("rt2", "handover");
    assert_eq!((r["messages"].as_u64(), r["at_once"].as_u64()), (Some(31 * 64), Some(31 * 63)), "{r}");
    assert_eq!((r["median_reads"].as_u64(), r["most_reads"].as_u64()), (Some(0), Some(512)), "{r}");
}

#[test]
fn an_unknown_runtime_or_case_is_refused() {
    for (rt, case) in [("smol", "yield-1"), ("tokio", "yield-2"), ("tokio", "handover-beside")] {
        let (o, j) = run(rt, case);
        assert!(o.status.code() == Some(2) && j.is_none(), "{rt} {case}: {}", String::from_utf8_lossy(&o.stderr));
    }
}
