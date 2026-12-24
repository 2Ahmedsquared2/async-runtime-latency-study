//! Timer tests for the `rt2` runtime (`--features rt2`).
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, Config, Idle, Runtime};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let secs = if cfg!(miri) { secs * 60 } else { secs };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(secs)).expect("rt2 timer test timed out")
}

/// Milliseconds, 100 times as long under Miri, where the code between two sleeps takes tens of milliseconds.
fn ms(n: u64) -> Duration {
    Duration::from_millis(if cfg!(miri) { n * 100 } else { n })
}

fn rt(idle: Idle) -> Runtime {
    Runtime::with_config(Config { idle, ..Config::default() })
}

struct CountWake(Arc<AtomicUsize>);
impl Wake for CountWake {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn poll_once<F: Future>(fut: Pin<&mut F>, wakes: &Arc<AtomicUsize>) -> Poll<F::Output> {
    let w = Waker::from(Arc::new(CountWake(wakes.clone())));
    let mut cx = Context::from_waker(&w);
    fut.poll(&mut cx)
}

#[test]
#[cfg_attr(miri, ignore)] // timerfd, and too slow
fn sleep_is_never_early_over_1000_sleeps() {
    for idle in [Idle::NeverPark, Idle::Park, Idle::Prewake] {
        with_timeout(30, move || {
            rt(idle).block_on(async {
                let d = Duration::from_millis(1);
                for i in 0..1000 {
                    let t = Instant::now();
                    rt2::sleep(d).await;
                    let elapsed = t.elapsed();
                    assert!(elapsed >= d, "{idle:?}: sleep {i} woke early: {elapsed:?} < {d:?}");
                }
            });
        });
    }
}

#[test]
fn several_timers_fire_in_deadline_order() {
    with_timeout(5, || {
        rt(Idle::NeverPark).block_on(async {
            let order = Arc::new(Mutex::new(Vec::new()));
            let spawn_one = |after: Duration, tag: u8, order: Arc<Mutex<Vec<u8>>>| {
                rt2::spawn(async move {
                    rt2::sleep(after).await;
                    order.lock().unwrap().push(tag);
                })
            };
            let a = spawn_one(ms(30), 3, order.clone());
            let b = spawn_one(ms(10), 1, order.clone());
            let c = spawn_one(ms(20), 2, order.clone());
            a.await;
            b.await;
            c.await;
            assert_eq!(*order.lock().unwrap(), vec![1, 2, 3]);
        });
    });
}

#[test]
fn dropping_a_sleep_cancels_it_and_does_not_wake() {
    with_timeout(5, || {
        rt(Idle::NeverPark).block_on(async {
            let wakes = Arc::new(AtomicUsize::new(0));
            {
                let mut sleep = std::pin::pin!(rt2::sleep(Duration::from_millis(30)));
                assert!(poll_once(sleep.as_mut(), &wakes).is_pending());
            }
            rt2::sleep(Duration::from_millis(50)).await;
            assert_eq!(wakes.load(Ordering::SeqCst), 0, "cancelled sleep must not wake");
        });
    });
}

#[test]
#[cfg_attr(miri, ignore)] // timerfd
fn prewake_parks_at_least_once_for_a_sleep_longer_than_prewake_us() {
    with_timeout(5, || {
        let r = Runtime::with_config(Config { idle: Idle::Prewake, ..Config::default() });
        r.block_on(async {
            rt2::sleep(Duration::from_millis(2)).await;
        });
        assert!(r.parks() >= 1, "prewake must park at least once, parks={}", r.parks());
    });
}

#[test]
fn unknown_idle_value_is_refused() {
    let mut k = serde_json::Map::new();
    k.insert("idle".into(), serde_json::Value::String("spin".into()));
    let err = rt2::config_from_knobs(&k).expect_err("unknown idle must be refused");
    assert!(err.contains("idle"), "refusal should name idle, got {err}");
}

#[test]
fn prewake_idle_and_prewake_us_are_accepted() {
    let mut k = serde_json::Map::new();
    k.insert("idle".into(), serde_json::Value::String("prewake".into()));
    k.insert("prewake_us".into(), serde_json::Value::from(300));
    let cfg = rt2::config_from_knobs(&k).expect("prewake knobs");
    assert_eq!(cfg.idle, Idle::Prewake);
    assert_eq!(cfg.prewake_us, 300);
}

#[test]
fn prewake_us_is_refused_unless_idle_is_prewake() {
    let mut k = serde_json::Map::new();
    k.insert("idle".into(), serde_json::Value::String("never_park".into()));
    k.insert("prewake_us".into(), serde_json::Value::from(300));
    let err = rt2::config_from_knobs(&k).expect_err("prewake_us without idle=prewake");
    assert!(err.contains("prewake_us"), "refusal should name prewake_us, got {err}");

    let mut k = serde_json::Map::new();
    k.insert("prewake_us".into(), serde_json::Value::from(300));
    let err = rt2::config_from_knobs(&k).expect_err("prewake_us with default idle");
    assert!(err.contains("prewake_us"), "refusal should name prewake_us, got {err}");
}

#[test]
fn prewake_us_out_of_range_is_refused() {
    for v in [0, 100_001] {
        let mut k = serde_json::Map::new();
        k.insert("idle".into(), serde_json::Value::String("prewake".into()));
        k.insert("prewake_us".into(), serde_json::Value::from(v));
        let err = rt2::config_from_knobs(&k).expect_err("prewake_us out of range");
        assert!(err.contains("prewake_us"), "refusal should name prewake_us, got {err}");
    }
}

#[test]
#[cfg_attr(miri, ignore)] // timerfd
fn a_sleep_longer_than_the_clock_can_hold_just_never_ends() {
    with_timeout(5, || {
        rt(Idle::Park).block_on(async {
            let wakes = Arc::new(AtomicUsize::new(0));
            let mut forever = std::pin::pin!(rt2::sleep(Duration::MAX));
            assert!(poll_once(forever.as_mut(), &wakes).is_pending());
            rt2::sleep(Duration::from_millis(2)).await;
            assert!(poll_once(forever.as_mut(), &wakes).is_pending());
        });
    });
}

#[test]
fn a_sleep_moved_to_another_runtime_still_fires_there() {
    with_timeout(5, || {
        let wakes = Arc::new(AtomicUsize::new(0));
        let (a, b) = (rt(Idle::NeverPark), rt(Idle::NeverPark));
        let mut sleep = Box::pin(rt2::sleep(ms(5)));
        a.block_on(async { assert!(poll_once(sleep.as_mut(), &wakes).is_pending()) });
        let t = Instant::now();
        b.block_on(sleep);
        assert!(t.elapsed() < ms(1000));
        drop(a);
    });
}

/// A waker whose drop enters the runtime again, as the wakers of a combinator may.
struct Reenter(Arc<AtomicUsize>);
impl Wake for Reenter {
    fn wake(self: Arc<Self>) {}
}
impl Drop for Reenter {
    fn drop(&mut self) {
        drop(rt2::spawn(async {}));
        let wakes = Arc::new(AtomicUsize::new(0));
        assert!(poll_once(std::pin::pin!(rt2::sleep(Duration::from_secs(9))), &wakes).is_pending());
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_waker_that_enters_the_runtime_when_dropped_is_safe() {
    // Under Miri this fails if a waker is dropped while the runtime's state is borrowed.
    with_timeout(5, || {
        rt(Idle::NeverPark).block_on(async {
            let drops = Arc::new(AtomicUsize::new(0));
            let poll = |s: Pin<&mut rt2::Sleep>| {
                let w = Waker::from(Arc::new(Reenter(drops.clone())));
                let _ = s.poll(&mut Context::from_waker(&w));
            };
            let mut replaced = Box::pin(rt2::sleep(Duration::from_secs(9)));
            poll(replaced.as_mut());
            poll(replaced.as_mut()); // the second waker replaces the first
            assert_eq!(drops.load(Ordering::SeqCst), 1);
            drop(replaced); // cancelling drops the second
            assert_eq!(drops.load(Ordering::SeqCst), 2);
            let mut fired = Box::pin(rt2::sleep(Duration::from_millis(1)));
            poll(fired.as_mut());
            rt2::sleep(Duration::from_millis(5)).await;
            assert_eq!(drops.load(Ordering::SeqCst), 3);
        });
    });
}

/// The runtime sleeps in the kernel with only the long deadline set, and another thread wakes it, so the timerfd is still
/// set to the long one when the short sleep begins.
#[test]
#[cfg_attr(miri, ignore)] // timerfd
fn a_shorter_sleep_set_after_a_longer_one_ends_in_time() {
    for idle in [Idle::NeverPark, Idle::Park, Idle::Prewake] {
        with_timeout(20, move || {
            rt(idle).block_on(async move {
                let long = rt2::spawn(rt2::sleep(Duration::from_secs(4)));
                let (mut asked, woken) = (false, Arc::new(AtomicUsize::new(0)));
                std::future::poll_fn(|cx| {
                    if woken.load(Ordering::SeqCst) == 1 {
                        return Poll::Ready(());
                    }
                    if !std::mem::replace(&mut asked, true) {
                        let (waker, woken) = (cx.waker().clone(), woken.clone());
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(100));
                            woken.store(1, Ordering::SeqCst);
                            waker.wake();
                        });
                    }
                    Poll::Pending
                })
                .await;
                let t = Instant::now();
                rt2::sleep(Duration::from_millis(20)).await;
                assert!(t.elapsed() < Duration::from_secs(2), "{idle:?}: 20 ms took {:?}", t.elapsed());
                drop(long);
            });
        });
    }
}

#[test]
fn a_sleep_that_moves_to_another_task_wakes_that_task() {
    with_timeout(5, || {
        rt(Idle::NeverPark).block_on(async {
            let wakes = Arc::new(AtomicUsize::new(0));
            let mut sleep = Box::pin(rt2::sleep(ms(20)));
            assert!(poll_once(sleep.as_mut(), &wakes).is_pending());
            rt2::spawn(sleep).await;
            assert_eq!(wakes.load(Ordering::SeqCst), 0, "the first task has given the sleep away");
        });
    });
}
