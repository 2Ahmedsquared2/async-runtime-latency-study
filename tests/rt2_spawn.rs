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
    assert!(polls <= 1000 / 128 + 1, "{polls} polls: the await of a fresh child ends inside the poll of the caller, 128 times a poll");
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

/// 60 levels of 40 KB each are more than the 2 MB of this thread's stack, so not all of them may run inside each other.
#[test]
#[cfg_attr(miri, ignore)] // the size of the stack
fn a_chain_of_children_with_large_polls_does_not_overflow_the_stack() {
    struct Big(Pin<Box<dyn Future<Output = u32>>>);
    impl Future for Big {
        type Output = u32;
        #[inline(never)]
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
            let mut local = [1u8; 40 * 1024];
            std::hint::black_box(&mut local);
            let r = self.0.as_mut().poll(cx);
            std::hint::black_box(&mut local);
            r
        }
    }
    fn chain(n: u32) -> Big {
        Big(Box::pin(async move { if n == 0 { 0 } else { rt2::spawn(chain(n - 1)).await + 1 } }))
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().stack_size(2 << 20).spawn(move || tx.send(rt().block_on(chain(60)))).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(20)).unwrap(), 60);
}

async fn caught<F: Future>(f: F) -> Result<F::Output, String> {
    let mut f = std::pin::pin!(f);
    std::future::poll_fn(|cx| match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f.as_mut().poll(cx))) {
        Ok(p) => p.map(Ok),
        Err(e) => {
            let text = e.downcast_ref::<&str>().map(ToString::to_string).or_else(|| e.downcast_ref::<String>().cloned());
            Poll::Ready(Err(text.expect("a panic with a text")))
        }
    })
    .await
}

/// A child that panics while it runs inside its spawner's poll, where the spawner can catch it.
#[test]
fn awaiting_a_child_again_after_its_panic_was_caught_panics_and_does_not_hang() {
    with_timeout(5, || {
        rt().block_on(async {
            let mut child = rt2::spawn(async { panic!("the child's own panic") });
            assert_eq!(caught(&mut child).await, Err::<(), _>("the child's own panic".into()));
            assert_eq!(caught(&mut child).await, Err::<(), _>("rt2: the awaited task panicked".into()));
            drop(child);
            assert_eq!(rt2::spawn(async { 3 }).await, 3);
        });
    });
}

/// A queued child that panics stops `block_on`. Used again, the runtime must not leave the one who awaits it waiting.
#[test]
fn whoever_awaits_a_child_that_panicked_in_the_queue_is_told_when_the_runtime_goes_on() {
    with_timeout(5, || {
        let r = rt();
        let waits = Rc::new(RefCell::new(None));
        let w = waits.clone();
        let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            r.block_on(async move {
                let child = rt2::spawn(async {
                    rt2::yield_now().await;
                    rt2::yield_now().await;
                    panic!("in the queue");
                });
                *w.borrow_mut() = Some(rt2::spawn(caught(child)));
                std::future::pending::<()>().await;
            });
        }));
        assert!(stopped.is_err());
        let waiting = waits.borrow_mut().take().unwrap();
        let told = r.block_on(waiting);
        assert_eq!(told, Err::<(), _>("rt2: the awaited task panicked".into()));
    });
}

/// The fresh child stays in front of a task that is woken after it was spawned.
#[test]
fn a_woken_task_does_not_overtake_the_fresh_child() {
    let order = with_timeout(5, || {
        rt().block_on(async {
            let order = Rc::new(RefCell::new(Vec::new()));
            let waker = Rc::new(RefCell::new(None));
            let (o, w) = (order.clone(), waker.clone());
            let mut second = false;
            drop(rt2::spawn(std::future::poll_fn(move |cx| {
                if std::mem::replace(&mut second, true) {
                    o.borrow_mut().push("woken");
                    return Poll::Ready(());
                }
                *w.borrow_mut() = Some(cx.waker().clone());
                Poll::Pending
            })));
            rt2::yield_now().await;
            let o = order.clone();
            drop(rt2::spawn(async move { o.borrow_mut().push("child") }));
            waker.borrow_mut().take().unwrap().wake();
            for _ in 0..5 {
                rt2::yield_now().await;
            }
            let v = order.borrow().clone();
            v
        })
    });
    assert_eq!(order, ["child", "woken"]);
}

/// Sockets are in `src/rt2/fair_tests.rs`.
#[test]
fn a_loop_of_spawn_and_await_does_not_shut_out_a_task_or_a_timer() {
    for by_timer in [false, true] {
        let children = with_timeout(10, move || {
            rt().block_on(async move {
                let stop = Rc::new(Cell::new(false));
                let s = stop.clone();
                drop(rt2::spawn(async move {
                    if by_timer {
                        rt2::sleep(Duration::from_millis(1)).await;
                    } else {
                        rt2::yield_now().await;
                    }
                    s.set(true);
                }));
                let mut n = 0u64;
                while !stop.get() {
                    rt2::spawn(async {}).await;
                    n += 1;
                }
                n
            })
        });
        assert!(by_timer || children < 1_000, "{children} children before the other task ran");
    }
}
