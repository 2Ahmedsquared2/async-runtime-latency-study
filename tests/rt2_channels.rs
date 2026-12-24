//! `tokio::sync` channels wake a task of `rt2` from another thread (`--features rt2`). No tokio runtime exists here.
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, Config, Idle, Runtime};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(secs)).expect("rt2 channel test failed or timed out")
}

/// The thread sends late enough for the runtime to have nothing to do before each value.
const LATE: Duration = Duration::from_millis(20);

/// Runs in a task and in the main future, on a runtime that sleeps and on one that spins. Returns how often it slept.
fn receive(idle: Idle) -> u64 {
    with_timeout(10, move || {
        let rt = Runtime::with_config(Config { idle, ..Config::default() });
        rt.block_on(async {
            assert!(tokio::runtime::Handle::try_current().is_err(), "a tokio runtime");
            let (one, answer) = oneshot::channel();
            let (many, mut values) = mpsc::channel(2);
            // Work that blocks belongs on such a thread: this is what replaces `spawn_blocking`.
            let thread = std::thread::spawn(move || {
                std::thread::sleep(LATE);
                one.send("from the thread").unwrap();
                for i in 0..5 {
                    std::thread::sleep(LATE);
                    many.blocking_send(i).unwrap();
                }
            });
            let task = rt2::spawn(async move {
                let mut got = Vec::new();
                while let Some(i) = values.recv().await {
                    got.push(i);
                }
                got
            });
            assert_eq!(answer.await.unwrap(), "from the thread");
            assert_eq!(task.await, [0, 1, 2, 3, 4]);
            thread.join().unwrap();
        });
        rt.parks()
    })
}

#[test]
fn a_thread_wakes_a_parked_runtime_through_tokio_channels() {
    assert!(receive(Idle::Park) > 0, "the runtime never slept, so nothing had to wake it");
}

#[test]
fn a_thread_reaches_a_spinning_runtime_through_tokio_channels() {
    assert_eq!(receive(Idle::NeverPark), 0);
}
