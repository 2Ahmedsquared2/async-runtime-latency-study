//! Spawn-then-await path of `rt2`: the child may run inline when its spawner awaits it.
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, Config, Runtime};
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::Duration;

fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    let secs = if cfg!(miri) { secs * 60 } else { secs };
    rx.recv_timeout(Duration::from_secs(secs)).expect("rt2 spawn check timed out")
}

fn rt() -> Runtime {
    Runtime::with_config(Config::default())
}

/// Counts how often the runtime polls the future it wraps.
struct CountPolls<F> {
    inner: Pin<Box<F>>,
    polls: Rc<Cell<u32>>,
}

impl<F: Future> Future for CountPolls<F> {
    type Output = F::Output;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        self.polls.set(self.polls.get() + 1);
        self.inner.as_mut().poll(cx)
    }
}

#[test]
fn spawn_then_await_does_not_leave_the_main_poll() {
    let polls = with_timeout(5, || {
        let polls = Rc::new(Cell::new(0));
        let fut = CountPolls {
            inner: Box::pin(async {
                for i in 0..1000u32 {
                    assert_eq!(rt2::spawn(async move { i + 1 }).await, i + 1);
                }
            }),
            polls: polls.clone(),
        };
        rt().block_on(fut);
        polls.get()
    });
    assert_eq!(polls, 1, "each await of a fresh child must finish inside one poll of the caller");
}

#[test]
fn detached_spawns_still_run_in_spawn_order() {
    let order = with_timeout(5, || {
        let order = Rc::new(RefCell::new(Vec::new()));
        let o = order.clone();
        rt().block_on(async move {
            let mut hs = Vec::new();
            for i in 0..5u32 {
                let o = o.clone();
                hs.push(rt2::spawn(async move { o.borrow_mut().push(i) }));
            }
            // Detach the first three, await the last two in order.
            let tail = hs.split_off(3);
            drop(hs);
            for h in tail {
                h.await;
            }
        });
        let v = order.borrow().clone();
        v
    });
    assert_eq!(order, vec![0, 1, 2, 3, 4]);
}

#[test]
fn awaiting_the_second_child_first_still_runs_the_first_child() {
    let (a, b) = with_timeout(5, || {
        rt().block_on(async {
            let h1 = rt2::spawn(async { 1u32 });
            let h2 = rt2::spawn(async { 2u32 });
            let b = h2.await;
            let a = h1.await;
            (a, b)
        })
    });
    assert_eq!((a, b), (1, 2));
}

#[test]
fn a_child_that_yields_completes_while_its_spawner_awaits() {
    let v = with_timeout(5, || {
        rt().block_on(async {
            rt2::spawn(async {
                rt2::yield_now().await;
                rt2::yield_now().await;
                9u8
            })
            .await
        })
    });
    assert_eq!(v, 9);
}

#[test]
fn dropping_a_fresh_handle_detaches_and_the_child_runs_once() {
    let n = with_timeout(5, || {
        let n = Rc::new(Cell::new(0u32));
        let m = n.clone();
        rt().block_on(async move {
            let c = m.clone();
            drop(rt2::spawn(async move { c.set(c.get() + 1) }));
            // Turns, not time: a sleep that is over when it is first polled ends `block_on` before the child ran.
            for _ in 0..10 {
                rt2::yield_now().await;
            }
        });
        n.get()
    });
    assert_eq!(n, 1);
}

#[test]
fn deep_spawn_await_chains_do_not_overflow_the_stack() {
    fn chain(n: u32) -> Pin<Box<dyn Future<Output = u32>>> {
        Box::pin(async move {
            if n == 0 {
                0
            } else {
                rt2::spawn(chain(n - 1)).await + 1
            }
        })
    }
    let depth = if cfg!(miri) { 300 } else { 20_000 };
    let v = with_timeout(20, move || rt().block_on(chain(depth)));
    assert_eq!(v, depth);
}

#[test]
fn a_child_spawned_inside_an_inline_child_runs() {
    let v = with_timeout(5, || {
        rt().block_on(async {
            rt2::spawn(async {
                let inner = rt2::spawn(async { 5u32 });
                inner.await + 1
            })
            .await
        })
    });
    assert_eq!(v, 6);
}

#[test]
fn big_future_and_big_output_still_round_trip_inline() {
    let v = with_timeout(5, || {
        rt().block_on(async {
            let pad = [3u8; 512];
            rt2::spawn(async move { [pad[0]; 600] }).await[599]
        })
    });
    assert_eq!(v, 3);
}

/// Wakes itself once, then finishes: a self-wake during an inline run must neither be lost
/// nor queue the task twice.
struct SelfWakeOnce {
    polls: Rc<Cell<u32>>,
}

impl Future for SelfWakeOnce {
    type Output = u32;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        let n = self.polls.get() + 1;
        self.polls.set(n);
        if n == 1 {
            cx.waker().wake_by_ref();
            Poll::Pending
        } else {
            Poll::Ready(n)
        }
    }
}

#[test]
fn a_self_wake_during_an_inline_run_is_not_lost_and_polls_once_more() {
    with_timeout(10, || {
        let r = rt();
        let polls = Rc::new(Cell::new(0));
        let p = polls.clone();
        let out = r.block_on(async move { rt2::spawn(SelfWakeOnce { polls: p }).await });
        assert_eq!(out, 2);
        assert_eq!(polls.get(), 2);
    });
}

#[test]
#[should_panic(expected = "different runtime")]
#[allow(clippy::async_yields_async, reason = "the handle is returned unawaited on purpose")]
fn a_foreign_handle_never_runs_its_fresh_child_inline() {
    let ran = Rc::new(Cell::new(false));
    let ra = rt();
    let r2 = ran.clone();
    // The child is still the fresh tail of `ra` when its handle leaves.
    let h = ra.block_on(async move { rt2::spawn(async move { r2.set(true) }) });
    let rb = rt();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rb.block_on(h)));
    assert!(!ran.get(), "the foreign child ran inline");
    if let Err(p) = res {
        std::panic::resume_unwind(p);
    }
}
