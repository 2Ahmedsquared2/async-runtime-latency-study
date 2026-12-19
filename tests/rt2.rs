//! Tests for the `rt2` runtime (`--features rt2`).
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, Config, Idle, Runtime};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

/// A hang must fail the test rather than stall the suite.
fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(secs)).expect("rt2 test timed out")
}

fn rt() -> Runtime {
    Runtime::with_config(Config { idle: Idle::NeverPark, pin_core: None, prewake_us: 300 })
}

#[test]
fn join_returns_the_output() {
    let v = with_timeout(5, || rt().block_on(async { rt2::spawn(async { 7u32 }).await }));
    assert_eq!(v, 7);
}

#[test]
fn stale_waker_after_slot_reuse_does_nothing() {
    with_timeout(5, || {
        rt().block_on(async {
            let stale = rt2::spawn(std::future::poll_fn(|cx| Poll::Ready(cx.waker().clone()))).await;
            let polls = Arc::new(AtomicUsize::new(0));
            let p = polls.clone();
            let hold = Arc::new(AtomicBool::new(false));
            let hld = hold.clone();
            let live = Arc::new(Mutex::new(None::<Waker>));
            let live2 = live.clone();
            let h = rt2::spawn(async move {
                std::future::poll_fn(move |cx| {
                    p.fetch_add(1, Ordering::SeqCst);
                    *live2.lock().unwrap() = Some(cx.waker().clone());
                    if hld.load(Ordering::SeqCst) {
                        Poll::Ready(())
                    } else {
                        Poll::Pending
                    }
                })
                .await
            });
            rt2::yield_now().await;
            let before = polls.load(Ordering::SeqCst);
            stale.wake();
            rt2::yield_now().await;
            rt2::yield_now().await;
            assert_eq!(polls.load(Ordering::SeqCst), before, "stale waker must not poll the reused slot");
            hold.store(true, Ordering::SeqCst);
            live.lock().unwrap().take().unwrap().wake();
            h.await;
        });
    });
}

/// First poll stores the waker, asks another thread to wake it, and returns Pending.
/// The poll after the wake returns Ready.
struct WaitRemote {
    slot: Arc<Mutex<Option<Waker>>>,
    tx: std::sync::mpsc::Sender<()>,
    armed: bool,
}

impl Future for WaitRemote {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.armed {
            Poll::Ready(())
        } else {
            self.armed = true;
            *self.slot.lock().unwrap() = Some(cx.waker().clone());
            self.tx.send(()).unwrap();
            Poll::Pending
        }
    }
}

#[test]
fn wake_from_another_thread_is_not_lost() {
    with_timeout(60, || {
        rt().block_on(async {
            let slot: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let slot2 = slot.clone();
            let worker = std::thread::spawn(move || {
                for () in rx {
                    loop {
                        if let Some(w) = slot2.lock().unwrap().take() {
                            w.wake();
                            break;
                        }
                        std::hint::spin_loop();
                    }
                }
            });
            for _ in 0..100_000 {
                WaitRemote { slot: slot.clone(), tx: tx.clone(), armed: false }.await;
            }
            drop(tx);
            worker.join().unwrap();
        });
    });
}

struct DropCount(Arc<AtomicUsize>);
impl Drop for DropCount {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn unfinished_tasks_are_dropped_once() {
    let n = Arc::new(AtomicUsize::new(0));
    with_timeout(5, {
        let n = n.clone();
        move || {
            let r = rt();
            r.block_on({
                let n = n.clone();
                async move {
                    for _ in 0..8 {
                        let n = n.clone();
                        rt2::spawn(async move {
                            let _g = DropCount(n);
                            std::future::pending::<()>().await;
                        });
                    }
                    rt2::yield_now().await;
                }
            });
            drop(r);
        }
    });
    assert_eq!(n.load(Ordering::SeqCst), 8, "each unfinished task is dropped exactly once");
}

#[test]
fn million_spawn_await_pairs_do_not_grow_the_slab_past_the_high_water_mark() {
    with_timeout(60, || {
        rt().block_on(async {
            for _ in 0..64 {
                rt2::spawn(async {}).await;
            }
            let high = rt2::slab_capacity();
            assert!(high >= 1, "slab must have grown to hold a live task");
            for _ in 0..1_000_000 {
                rt2::spawn(async {}).await;
            }
            assert_eq!(rt2::slab_capacity(), high, "slab must not grow past the first high-water mark");
        });
    });
}

#[test]
fn waker_cloned_and_woken_after_the_task_finished_is_harmless() {
    with_timeout(5, || {
        rt().block_on(async {
            let w = rt2::spawn(std::future::poll_fn(|cx| Poll::Ready(cx.waker().clone()))).await;
            let c = w.clone();
            w.wake();
            c.wake_by_ref();
            assert_eq!(rt2::spawn(async { 9u32 }).await, 9);
        });
    });
}
