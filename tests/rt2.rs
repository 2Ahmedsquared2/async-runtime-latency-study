//! Tests for the `rt2` runtime (`--features rt2`).
#![cfg(feature = "rt2")]
// Several tests return a `JoinHandle` out of `block_on` on purpose, to use it on another runtime.
#![allow(clippy::async_yields_async)]

use async_runtime_latency::rt2::{self, Config, Idle, Runtime};
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

/// A hang must fail the test rather than stall the suite.
fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let secs = if cfg!(miri) { secs * 60 } else { secs };
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    match rx.recv_timeout(Duration::from_secs(secs)) {
        Ok(v) => v,
        // The closure panicked: re-raise its own panic so `should_panic(expected)` sees it.
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => match handle.join() {
            Err(p) => std::panic::resume_unwind(p),
            Ok(()) => panic!("rt2 test closure ended without a result"),
        },
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("rt2 test timed out"),
    }
}

fn rt() -> Runtime {
    Runtime::with_config(Config { idle: Idle::NeverPark, ..Config::default() })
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
            for _ in 0..(if cfg!(miri) { 50 } else { 20_000 }) {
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
fn detached_tasks_that_complete_give_their_slot_back() {
    with_timeout(60, || {
        rt().block_on(async {
            // The handle is dropped before the task first runs, so it completes detached.
            for _ in 0..64 {
                drop(rt2::spawn(async {}));
                rt2::yield_now().await;
            }
            let high = rt2::slab_capacity();
            for _ in 0..(if cfg!(miri) { 2_000 } else { 200_000 }) {
                drop(rt2::spawn(async {}));
                rt2::yield_now().await;
            }
            assert_eq!(rt2::slab_capacity(), high, "a detached task that completed kept its slot");
        });
    });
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
            for _ in 0..(if cfg!(miri) { 2_000 } else { 1_000_000 }) {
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

fn park_rt() -> Runtime {
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() })
}

type BWaker = Rc<RefCell<Option<Waker>>>;

/// Task B stores its waker and waits for `done`. Returns B's handle, the flag and the waker slot.
async fn spawn_waiting_b() -> (rt2::JoinHandle<()>, Rc<Cell<bool>>, BWaker) {
    let done = Rc::new(Cell::new(false));
    let bw: BWaker = Rc::new(RefCell::new(None));
    let (d, w) = (done.clone(), bw.clone());
    let hb = rt2::spawn(std::future::poll_fn(move |cx| {
        if d.get() {
            Poll::Ready(())
        } else {
            *w.borrow_mut() = Some(cx.waker().clone());
            Poll::Pending
        }
    }));
    rt2::yield_now().await; // B is polled once and its waker is stored
    (hb, done, bw)
}

/// A task that wakes itself, wakes B, and completes in the same poll.
fn self_waking_finisher(done: Rc<Cell<bool>>, bw: BWaker) -> impl Future<Output = u32> {
    std::future::poll_fn(move |cx| {
        cx.waker().wake_by_ref();
        done.set(true);
        bw.borrow_mut().take().unwrap().wake();
        Poll::Ready(42u32)
    })
}

/// How often the self-wake tests repeat their pattern: a slot that is never given back shows up
/// as a growing slab.
fn self_wake_rounds() -> usize {
    if cfg!(miri) {
        40
    } else {
        1_000
    }
}

#[test]
fn self_wake_then_complete_detached_does_not_cut_the_run_queue() {
    with_timeout(60, || {
        rt().block_on(async {
            let mut high = 0;
            for round in 0..self_wake_rounds() {
                let (hb, done, bw) = spawn_waiting_b().await;
                drop(rt2::spawn(self_waking_finisher(done, bw)));
                hb.await; // B is queued behind the finished task and must still run
                if round == 8 {
                    high = rt2::slab_capacity();
                }
            }
            assert_eq!(rt2::slab_capacity(), high, "a finished self-waking task kept its slot");
        });
    });
}

#[test]
fn self_wake_then_complete_then_output_taken_does_not_cut_the_run_queue() {
    with_timeout(60, || {
        rt().block_on(async {
            let mut high = 0;
            for round in 0..self_wake_rounds() {
                let (hb, done, bw) = spawn_waiting_b().await;
                let ha = rt2::spawn(self_waking_finisher(done, bw));
                // X runs after A in the queue and takes A's output while A's stale entry is queued.
                let hx = rt2::spawn(ha);
                assert_eq!(hx.await, 42);
                hb.await;
                if round == 8 {
                    high = rt2::slab_capacity();
                }
            }
            assert_eq!(rt2::slab_capacity(), high, "a finished self-waking task kept its slot");
        });
    });
}

#[test]
fn self_wake_then_complete_then_handle_dropped_does_not_cut_the_run_queue() {
    with_timeout(60, || {
        rt().block_on(async {
            let mut high = 0;
            for round in 0..self_wake_rounds() {
                let (hb, done, bw) = spawn_waiting_b().await;
                let ha = rt2::spawn(self_waking_finisher(done, bw));
                let hx = rt2::spawn(async move { drop(ha) });
                hx.await;
                hb.await;
                if round == 8 {
                    high = rt2::slab_capacity();
                }
            }
            assert_eq!(rt2::slab_capacity(), high, "a finished self-waking task kept its slot");
        });
    });
}

#[test]
#[should_panic(expected = "different runtime")]
fn a_handle_polled_in_another_runtime_panics() {
    with_timeout(10, || {
        let ra = rt();
        let h = ra.block_on(async {
            let h = rt2::spawn(async { 1u32 });
            rt2::yield_now().await;
            h
        });
        let rb = rt();
        rb.block_on(async {
            let _h2 = rt2::spawn(async { 2u32 });
            rt2::yield_now().await;
            h.await
        })
    });
}

#[test]
fn a_handle_dropped_in_another_runtime_does_nothing() {
    with_timeout(10, || {
        let ra = rt();
        let h = ra.block_on(async {
            let h = rt2::spawn(async { 1u32 });
            rt2::yield_now().await;
            h
        });
        let rb = rt();
        rb.block_on(async {
            let h2 = rt2::spawn(async { 2u32 });
            rt2::yield_now().await;
            drop(h); // must not touch runtime B's slot 0
            assert_eq!(h2.await, 2);
        });
    });
}

/// The same with both tasks still running: a mark meant for A's task must not land on the one that B has in that slot.
#[test]
fn a_handle_of_a_running_task_dropped_in_another_runtime_does_not_detach_one_there() {
    with_timeout(10, || {
        let ra = rt();
        let h = ra.block_on(async {
            let h = rt2::spawn(std::future::pending::<()>());
            rt2::yield_now().await;
            h
        });
        let rb = rt();
        rb.block_on(async {
            let dropped = Rc::new(Cell::new(false));
            let seen = dropped.clone();
            let h2 = rt2::spawn(async move {
                while !seen.get() {
                    rt2::yield_now().await;
                }
                2u32
            });
            rt2::yield_now().await;
            drop(h);
            dropped.set(true);
            assert_eq!(h2.await, 2);
        });
    });
}

#[test]
fn a_handle_dropped_after_the_runtime_moved_is_safe() {
    with_timeout(10, || {
        let r = rt();
        let h = r.block_on(async {
            let h = rt2::spawn(async { 1u32 });
            rt2::yield_now().await;
            h
        });
        let moved = Box::new(r); // the Runtime (and its Local) changes address
        drop(h); // CURRENT must not point at the old address
        drop(moved);
    });
}

#[test]
fn nested_block_on_restores_the_outer_runtime() {
    with_timeout(10, || {
        let outer = rt();
        outer.block_on(async {
            let inner = rt();
            inner.block_on(async { rt2::spawn(async {}).await });
            // `inner` is gone: if `CURRENT` still pointed at it, the spawn below would use freed memory.
            drop(inner);
            // Back on the outer runtime: spawn must land here, not in `inner`.
            assert_eq!(rt2::spawn(async { 5u32 }).await, 5);
        });
    });
}

#[test]
fn join_handle_is_not_send() {
    trait AmbiguousIfSend<A> {
        fn check() {}
    }
    impl<T: ?Sized> AmbiguousIfSend<()> for T {}
    impl<T: ?Sized + Send> AmbiguousIfSend<u8> for T {}
    // Compiles only while `JoinHandle<u32>` is not `Send` (a `Send` type makes this call ambiguous).
    <rt2::JoinHandle<u32> as AmbiguousIfSend<_>>::check();
}

/// A remote wake sent a little after the owner goes idle must reach a parked owner.
#[test]
#[cfg_attr(miri, ignore)] // eventfd/epoll
fn remote_wake_reaches_a_parked_owner() {
    with_timeout(60, || {
        park_rt().block_on(async {
            for _ in 0..500 {
                let slot: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
                let s2 = slot.clone();
                let t = std::thread::spawn(move || {
                    let w = loop {
                        if let Some(w) = s2.lock().unwrap().take() {
                            break w;
                        }
                        std::hint::spin_loop();
                    };
                    std::thread::sleep(Duration::from_micros(200));
                    w.wake();
                });
                let mut armed = false;
                std::future::poll_fn(|cx| {
                    if armed {
                        Poll::Ready(())
                    } else {
                        armed = true;
                        *slot.lock().unwrap() = Some(cx.waker().clone());
                        Poll::Pending
                    }
                })
                .await;
                t.join().unwrap();
            }
        });
    });
}

#[test]
#[cfg_attr(miri, ignore)] // eventfd/epoll
fn remote_wake_storm_under_park() {
    with_timeout(60, || {
        park_rt().block_on(async {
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
            for _ in 0..20_000 {
                WaitRemote { slot: slot.clone(), tx: tx.clone(), armed: false }.await;
            }
            drop(tx);
            worker.join().unwrap();
        });
    });
}

/// A stale waker (its slot reused by a live task) woken from another thread must not poll the new task.
#[test]
fn stale_waker_woken_from_another_thread_does_nothing() {
    with_timeout(10, || {
        rt().block_on(async {
            let stale = rt2::spawn(std::future::poll_fn(|cx| Poll::Ready(cx.waker().clone()))).await;
            let polls = Arc::new(AtomicUsize::new(0));
            let p = polls.clone();
            let release = Arc::new(AtomicBool::new(false));
            let rel = release.clone();
            let live = Arc::new(Mutex::new(None::<Waker>));
            let live2 = live.clone();
            let h = rt2::spawn(std::future::poll_fn(move |cx| {
                p.fetch_add(1, Ordering::SeqCst);
                *live2.lock().unwrap() = Some(cx.waker().clone());
                if rel.load(Ordering::SeqCst) {
                    Poll::Ready(())
                } else {
                    Poll::Pending
                }
            }));
            rt2::yield_now().await;
            let before = polls.load(Ordering::SeqCst);
            std::thread::spawn(move || stale.wake()).join().unwrap();
            for _ in 0..4 {
                rt2::yield_now().await;
            }
            assert_eq!(polls.load(Ordering::SeqCst), before, "a stale remote wake must not poll the reused slot");
            release.store(true, Ordering::SeqCst);
            live.lock().unwrap().take().unwrap().wake();
            h.await;
        });
    });
}

/// A remote wake racing `Runtime::drop` must never touch freed state.
/// (Run under Miri or a sanitizer for the strongest check; here a crash or hang fails it.)
#[test]
fn remote_wake_racing_runtime_drop_is_safe() {
    with_timeout(60, || {
        for _ in 0..(if cfg!(miri) { 3 } else { 300 }) {
            let r = rt();
            let w = r.block_on(std::future::poll_fn(|cx| Poll::Ready(cx.waker().clone())));
            let go = Arc::new(AtomicBool::new(false));
            let threads: Vec<_> = (0..3)
                .map(|_| {
                    let w = w.clone();
                    let go = go.clone();
                    std::thread::spawn(move || {
                        while !go.load(Ordering::Acquire) {
                            std::hint::spin_loop();
                        }
                        for _ in 0..(if cfg!(miri) { 20 } else { 200 }) {
                            w.wake_by_ref();
                        }
                    })
                })
                .collect();
            go.store(true, Ordering::Release);
            drop(r);
            for t in threads {
                t.join().unwrap();
            }
        }
    });
}

/// More remote wakes than the inbox holds, while the owner is blocked joining the waker thread,
/// must neither block the waker thread nor lose a later wake.
#[test]
fn full_inbox_does_not_block_wakers_and_loses_no_wake() {
    with_timeout(20, || {
        rt().block_on(async {
            let stored = Arc::new(Mutex::new(None::<Waker>));
            let st = stored.clone();
            let woke = Arc::new(AtomicBool::new(false));
            let wk = woke.clone();
            let b = rt2::spawn(std::future::poll_fn(move |cx| {
                if wk.load(Ordering::SeqCst) {
                    Poll::Ready(7u32)
                } else {
                    *st.lock().unwrap() = Some(cx.waker().clone());
                    Poll::Pending
                }
            }));
            rt2::yield_now().await; // b is polled once and has stored its waker
            let wb = stored.lock().unwrap().take().expect("b stored its waker");
            let main_waker = std::future::poll_fn(|cx| Poll::Ready(cx.waker().clone())).await;
            let wk2 = woke.clone();
            let t = std::thread::spawn(move || {
                for _ in 0..70_000 {
                    main_waker.wake_by_ref();
                }
                // The ring is full here: this wake of b cannot be queued.
                wk2.store(true, Ordering::SeqCst);
                wb.wake();
            });
            t.join().unwrap(); // owner blocked, so nothing drains
            assert_eq!(b.await, 7);
        });
    });
}

/// An output whose `Drop` panics. It counts every drop.
struct PanicOnDrop(Arc<AtomicUsize>);
impl Drop for PanicOnDrop {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
        panic!("rt2 test: output drop panics");
    }
}

/// A `Drop` that panics must leave the slot empty, so the same value is never dropped a second
/// time when the runtime later drops its remaining tasks.
#[test]
fn panicking_output_drop_is_not_dropped_twice() {
    let n = Arc::new(AtomicUsize::new(0));
    with_timeout(10, {
        let n = n.clone();
        move || {
            let r = rt();
            r.block_on(async {
                let h = rt2::spawn({
                    let n = n.clone();
                    async move { PanicOnDrop(n) }
                });
                rt2::yield_now().await; // the task has finished; its output sits in the slot
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(h)));
                assert!(res.is_err(), "the output's Drop panic must propagate");
            });
            drop(r);
        }
    });
    assert_eq!(n.load(Ordering::SeqCst), 1, "a value whose Drop panicked is not dropped again");
}

/// Same for a future that is dropped unfinished by `Runtime::drop`: the panic must not leave a
/// live-looking slot, and the other tasks must still be dropped.
#[test]
fn panicking_future_drop_in_runtime_drop_still_drops_the_rest() {
    let n = Arc::new(AtomicUsize::new(0));
    let other = Arc::new(AtomicUsize::new(0));
    with_timeout(10, {
        let (n, other) = (n.clone(), other.clone());
        move || {
            let r = rt();
            r.block_on(async {
                for _ in 0..4 {
                    let o = other.clone();
                    rt2::spawn(async move {
                        let _g = DropCount(o);
                        std::future::pending::<()>().await;
                    });
                }
                let n = n.clone();
                rt2::spawn(async move {
                    let _p = PanicOnDrop(n);
                    std::future::pending::<()>().await;
                });
                rt2::yield_now().await;
            });
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(r)));
            assert!(res.is_err(), "the Drop panic must reach the caller of Runtime::drop");
        }
    });
    assert_eq!(n.load(Ordering::SeqCst), 1);
    assert_eq!(other.load(Ordering::SeqCst), 4, "the other tasks are still dropped once each");
}

/// A `pin_core` outside the CPU set is refused as an `Err`, not an abort in `core_affinity`.
#[test]
#[cfg_attr(miri, ignore)] // sched_getaffinity / pinning
fn pin_core_out_of_range_is_an_error() {
    let r = Runtime::try_with_config(Config { idle: Idle::NeverPark, pin_core: Some(4096), ..Config::default() });
    assert!(r.is_err(), "pin_core 4096 must be refused");
}

/// The harness arm exits 2 for it and writes no record.
#[test]
#[cfg_attr(miri, ignore)] // spawns the binary (posix_spawn)
fn harness_exits_2_for_an_out_of_range_pin_core() {
    let out = std::env::temp_dir().join(format!("rt2-pin-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["rt2", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .env("ARL_KNOBS", r#"{"pin_core":4096}"#)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "stderr: {}", String::from_utf8_lossy(&o.stderr));
    assert!(!out.exists(), "no record may be written");
}

/// A task whose future holds another task's handle, dropped by `Runtime::drop`. The handle's
/// `Drop` re-enters the runtime while the outer task is being dropped.
#[test]
fn runtime_drop_of_a_task_holding_a_handle() {
    let n = Arc::new(AtomicUsize::new(0));
    with_timeout(30, {
        let n = n.clone();
        move || {
            let r = rt();
            r.block_on(async {
                let inner = rt2::spawn({
                    let n = n.clone();
                    async move {
                        let _g = DropCount(n);
                        std::future::pending::<()>().await;
                    }
                });
                rt2::spawn(async move {
                    let _h = inner;
                    std::future::pending::<()>().await;
                });
                rt2::yield_now().await;
            });
            drop(r);
        }
    });
    assert_eq!(n.load(Ordering::SeqCst), 1, "the inner task is dropped exactly once");
}

/// A detached task whose output is a handle: dropping the output runs the handle's `Drop` inside
/// the slot teardown.
#[test]
fn detached_task_whose_output_is_a_handle() {
    let n = Arc::new(AtomicUsize::new(0));
    with_timeout(30, {
        let n = n.clone();
        move || {
            rt().block_on(async {
                let done = rt2::spawn({
                    let n = n.clone();
                    async move { DropCount(n) }
                });
                rt2::yield_now().await;
                drop(rt2::spawn(async move { done }));
                rt2::yield_now().await;
                rt2::yield_now().await;
                assert_eq!(n.load(Ordering::SeqCst), 1, "the inner output is dropped with the outer one");
            });
        }
    });
}

/// A task whose `Drop` spawns another task, dropped by `Runtime::drop`: the new task is dropped
/// too (its captured guard is counted), not leaked.
#[test]
fn drop_that_spawns_during_runtime_drop_is_dropped_too() {
    struct SpawnOnDrop(Arc<AtomicUsize>);
    impl Drop for SpawnOnDrop {
        fn drop(&mut self) {
            let guard = DropCount(self.0.clone());
            drop(rt2::spawn(async move {
                let _g = guard;
                std::future::pending::<()>().await;
            }));
        }
    }
    let n = Arc::new(AtomicUsize::new(0));
    with_timeout(30, {
        let n = n.clone();
        move || {
            let r = rt();
            r.block_on(async {
                let n = n.clone();
                rt2::spawn(async move {
                    let _s = SpawnOnDrop(n);
                    std::future::pending::<()>().await;
                });
                rt2::yield_now().await;
            });
            drop(r);
        }
    });
    assert_eq!(n.load(Ordering::SeqCst), 1, "the task spawned by a Drop during Runtime::drop is dropped");
}

/// A waker whose last reference, when dropped, spawns a task: it re-enters the runtime.
struct SpawnOnWakerDrop(Arc<AtomicUsize>);
impl std::task::Wake for SpawnOnWakerDrop {
    fn wake(self: Arc<Self>) {}
}
impl Drop for SpawnOnWakerDrop {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
        drop(rt2::spawn(async {}));
    }
}

/// `JoinHandle::poll` replaces the stored join waker, and `JoinHandle::drop` drops it; both drop
/// foreign code that here re-enters the runtime.
#[test]
fn foreign_join_waker_drop_that_reenters_the_runtime() {
    with_timeout(30, || {
        rt().block_on(async {
            let n = Arc::new(AtomicUsize::new(0));
            let mut h = rt2::spawn(std::future::pending::<()>());
            rt2::yield_now().await;
            let w1 = Waker::from(Arc::new(SpawnOnWakerDrop(n.clone())));
            let w2 = Waker::from(Arc::new(SpawnOnWakerDrop(n.clone())));
            assert!(Pin::new(&mut h).poll(&mut Context::from_waker(&w1)).is_pending());
            drop(w1); // the handle's stored clone is now the last reference
            assert_eq!(n.load(Ordering::SeqCst), 0);
            assert!(Pin::new(&mut h).poll(&mut Context::from_waker(&w2)).is_pending());
            assert_eq!(n.load(Ordering::SeqCst), 1, "the replaced waker was dropped");
            drop(w2);
            drop(h); // drops the stored clone of w2: the last reference
            assert_eq!(n.load(Ordering::SeqCst), 2);
        });
    });
}

/// `Runtime::drop` drops a task that is still awaited through a foreign waker.
#[test]
fn foreign_join_waker_drop_during_runtime_drop() {
    let n = Arc::new(AtomicUsize::new(0));
    with_timeout(30, {
        let n = n.clone();
        move || {
            let r = rt();
            r.block_on(async {
                let mut h = rt2::spawn(std::future::pending::<()>());
                rt2::yield_now().await;
                let w = Waker::from(Arc::new(SpawnOnWakerDrop(n.clone())));
                assert!(Pin::new(&mut h).poll(&mut Context::from_waker(&w)).is_pending());
                drop(w);
                std::mem::forget(h); // the slot keeps the only reference to the waker
            });
            drop(r);
        }
    });
    assert_eq!(n.load(Ordering::SeqCst), 1);
}

struct WakeOnDrop(Waker);
impl Drop for WakeOnDrop {
    fn drop(&mut self) {
        self.0.wake_by_ref();
    }
}

#[test]
fn detached_output_drop_that_wakes_the_main_task_is_safe() {
    rt().block_on(async {
        let w = std::future::poll_fn(|cx| Poll::Ready(cx.waker().clone())).await;
        drop(rt2::spawn(async move { WakeOnDrop(w) }));
        rt2::yield_now().await;
        rt2::yield_now().await;
    });
}

#[test]
#[allow(clippy::async_yields_async, clippy::redundant_async_block)]
fn detached_task_awaiting_a_handle_is_dropped_with_the_runtime() {
    let r = rt();
    r.block_on(async {
        let inner = rt2::spawn(std::future::pending::<()>());
        drop(rt2::spawn(async move { inner.await }));
        rt2::yield_now().await;
    });
    drop(r);
}

#[test]
#[allow(clippy::async_yields_async)]
fn dropping_a_handle_whose_output_is_a_handle_is_safe() {
    rt().block_on(async {
        let outer = rt2::spawn(async { rt2::spawn(async { 1u8 }) });
        rt2::yield_now().await;
        rt2::yield_now().await;
        drop(outer);
    });
}

struct SetAndWakeOnDrop(Rc<Cell<bool>>, Rc<RefCell<Option<Waker>>>);
impl Drop for SetAndWakeOnDrop {
    fn drop(&mut self) {
        self.0.set(true);
        if let Some(w) = self.1.borrow_mut().take() {
            w.wake();
        }
    }
}

// An inner runtime dropped inside an outer `block_on`: a task's `Drop` during the inner teardown
// wakes a task of the outer runtime. That wake must reach the outer runtime, not the inner slab.
#[test]
fn wake_of_an_outer_task_from_an_inner_runtime_teardown_is_not_lost() {
    with_timeout(10, || {
        rt().block_on(async {
            let flag = Rc::new(Cell::new(false));
            let slot: Rc<RefCell<Option<Waker>>> = Rc::new(RefCell::new(None));
            let h = rt2::spawn({
                let (flag, slot) = (flag.clone(), slot.clone());
                std::future::poll_fn(move |cx| {
                    if flag.get() {
                        Poll::Ready(())
                    } else {
                        *slot.borrow_mut() = Some(cx.waker().clone());
                        Poll::Pending
                    }
                })
            });
            rt2::yield_now().await;
            assert!(slot.borrow().is_some(), "the outer task stored its waker");
            let inner = rt();
            inner.block_on(async {
                let g = SetAndWakeOnDrop(flag.clone(), slot.clone());
                rt2::spawn(async move {
                    let _g = g;
                    std::future::pending::<()>().await;
                });
                rt2::yield_now().await;
            });
            drop(inner);
            assert!(flag.get(), "the inner teardown dropped the task");
            h.await;
        });
    });
}

// Same wake, but sent from inside the inner `block_on`: the control case.
#[test]
fn wake_of_an_outer_task_from_inside_an_inner_block_on_is_not_lost() {
    with_timeout(10, || {
        rt().block_on(async {
            let flag = Rc::new(Cell::new(false));
            let slot: Rc<RefCell<Option<Waker>>> = Rc::new(RefCell::new(None));
            let h = rt2::spawn({
                let (flag, slot) = (flag.clone(), slot.clone());
                std::future::poll_fn(move |cx| {
                    if flag.get() {
                        Poll::Ready(())
                    } else {
                        *slot.borrow_mut() = Some(cx.waker().clone());
                        Poll::Pending
                    }
                })
            });
            rt2::yield_now().await;
            let inner = rt();
            inner.block_on(async {
                drop(SetAndWakeOnDrop(flag.clone(), slot.clone()));
            });
            drop(inner);
            h.await;
        });
    });
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

// A handle polled again after `Ready` is refused by the handle itself, not by the slot's
// generation, which a later task can bring back.
#[test]
fn a_handle_polled_again_after_ready_panics() {
    rt().block_on(async {
        let mut h = rt2::spawn(async { 1u8 });
        assert_eq!((&mut h).await, 1);
        let mut cx = Context::from_waker(Waker::noop());
        let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = Pin::new(&mut h).poll(&mut cx);
        }))
        .expect_err("polling after Ready must panic");
        assert!(panic_text(&*p).contains("after it returned Ready"), "{}", panic_text(&*p));
    });
}

// The same misuse once the slot's 24-bit generation has wrapped back to the handle's value, with a
// task of another output type in that slot: reading it would be a type confusion (a crash before).
#[test]
#[cfg_attr(miri, ignore)] // 2^24 spawns
fn a_handle_polled_after_ready_once_the_generation_wraps_does_not_read_another_task() {
    rt().block_on(async {
        let mut h: rt2::JoinHandle<String> = rt2::spawn(async { String::from("first") });
        assert_eq!((&mut h).await, "first");
        for _ in 0..((1u32 << 24) - 1) {
            rt2::spawn(async { 0u8 }).await;
        }
        assert_eq!(rt2::slab_capacity(), 1, "the same slot was reused every time");
        let _other = rt2::spawn(async { [0x4141_4141_4141_usize, 8usize, 8usize] });
        rt2::yield_now().await;
        let mut cx = Context::from_waker(Waker::noop());
        let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = Pin::new(&mut h).poll(&mut cx);
        }))
        .expect_err("a stale handle must panic, not read the other task");
        assert!(panic_text(&*p).contains("after it returned Ready"), "{}", panic_text(&*p));
    });
}

/// Counts its polls and gives way after each, until it is told to stop.
fn count_polls(stop: &Rc<Cell<bool>>) -> Rc<Cell<usize>> {
    let polls = Rc::new(Cell::new(0));
    let (count, stop) = (polls.clone(), stop.clone());
    drop(rt2::spawn(async move {
        while !stop.get() {
            count.set(count.get() + 1);
            rt2::yield_now().await;
        }
    }));
    polls
}

/// A task that wakes itself and ends in the same poll leaves its entry in the queue. A trip of the loop that has this
/// entry as its last one ends there all the same, and the slot is used again afterwards.
#[test]
fn a_trip_ends_at_the_entry_of_a_task_that_has_ended() {
    with_timeout(5, || {
        rt().block_on(async {
            let stop = Rc::new(Cell::new(false));
            let polls = count_polls(&stop);
            for round in 0..50 {
                if round % 2 == 0 {
                    drop(rt2::spawn(std::future::poll_fn(|cx| {
                        cx.waker().wake_by_ref();
                        Poll::Ready(())
                    })));
                } // in every other round the entry it left is the last one
                let before = polls.get();
                rt2::yield_now().await;
                assert_eq!(polls.get() - before, 1, "round {round}: polls of the other task in one trip");
            }
            assert_eq!(rt2::slab_capacity(), 2, "the slot was given back each time");
            stop.set(true);
        });
    });
}

/// The task that was spawned last is the last one of the trip, and an earlier task awaits it in that trip.
#[test]
fn a_trip_ends_when_its_last_task_is_awaited_by_an_earlier_one() {
    with_timeout(5, || {
        rt().block_on(async {
            let stop = Rc::new(Cell::new(false));
            for round in 0..20 {
                let handed: Rc<RefCell<Option<rt2::JoinHandle<usize>>>> = Rc::default();
                let theirs = handed.clone();
                let parent = rt2::spawn(async move {
                    let child = theirs.borrow_mut().take().expect("handed over before the first poll");
                    child.await
                });
                let polls = count_polls(&stop);
                *handed.borrow_mut() = Some(rt2::spawn(async move { round }));
                rt2::yield_now().await;
                assert_eq!(polls.get(), 1, "round {round}: polls of the other task in one trip");
                assert_eq!(parent.await, round);
                stop.set(true);
                rt2::yield_now().await;
                rt2::yield_now().await;
                stop.set(false);
            }
        });
    });
}

/// A child that was spawned in this trip and runs inside its spawner must leave the end of the trip where it was.
#[test]
fn a_child_that_runs_in_its_spawner_does_not_lengthen_the_trip() {
    with_timeout(5, || {
        rt().block_on(async {
            let stop = Rc::new(Cell::new(false));
            let polls = Rc::new(RefCell::new([0usize; 3]));
            for who in 0..3 {
                let (stop, polls) = (stop.clone(), polls.clone());
                drop(rt2::spawn(async move {
                    while !stop.get() {
                        polls.borrow_mut()[who] += 1;
                        if who > 0 {
                            rt2::spawn(async {}).await;
                        }
                        rt2::yield_now().await;
                    }
                }));
            }
            for round in 0..20 {
                let before = *polls.borrow();
                rt2::yield_now().await;
                let now = *polls.borrow();
                let ran = [now[0] - before[0], now[1] - before[1], now[2] - before[2]];
                assert_eq!(ran, [1; 3], "round {round}: polls of each task between two of the main future");
            }
            stop.set(true);
        });
    });
}

/// More remote wakes than one trip of the loop takes, nearly all for a task that has ended: they queue nothing, so the
/// runtime looks idle while the one that matters is still in the inbox.
#[test]
fn a_wake_behind_thousands_of_stale_ones_is_seen() {
    for idle in [Idle::NeverPark, Idle::Park] {
        if cfg!(miri) && idle == Idle::Park {
            continue; // timerfd
        }
        with_timeout(20, move || {
            Runtime::with_config(Config { idle, ..Config::default() }).block_on(async {
                let ended = rt2::spawn(std::future::poll_fn(|cx| Poll::Ready(cx.waker().clone()))).await;
                let mut woken = false;
                std::future::poll_fn(|cx| {
                    if std::mem::replace(&mut woken, true) {
                        return Poll::Ready(());
                    }
                    let (stale, live) = (ended.clone(), cx.waker().clone());
                    std::thread::spawn(move || {
                        for _ in 0..5_000 {
                            stale.wake_by_ref();
                        }
                        live.wake();
                    })
                    .join()
                    .unwrap();
                    Poll::Pending
                })
                .await;
            });
        });
    }
}
