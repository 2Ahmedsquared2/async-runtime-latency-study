//! Spawn-then-await path of `rt2`: the child may run inline when its spawner awaits it.
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, Config, JoinHandle, Runtime};
use std::cell::{Cell, RefCell};
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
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

// The waker that a poll of a handle leaves in its child's slot. It may stay there only while the child is a running task
// and the last poll of its handle returned `Pending`. "Path n" below is one way a poll of a handle can end (1 to 11) or
// one way the waiting can end without a poll (12 to 16).

/// What a handle says when its task is known to have panicked.
const TOLD: &str = "rt2: the awaited task panicked";

/// What one poll of a handle by hand gave. `Err` is the text of a panic.
type Polled<T> = Result<Poll<T>, String>;

/// A waker that counts how often it is woken and shows whether somebody still holds it.
#[derive(Default)]
struct Watch(Arc<Wakes>);

#[derive(Default)]
struct Wakes(AtomicU32);

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl Watch {
    fn wakes(&self) -> u32 {
        self.0 .0.load(Ordering::SeqCst)
    }
    fn held(&self) -> usize {
        Arc::strong_count(&self.0) - 1
    }
    /// One poll of `h` with this waker.
    fn poll<T>(&self, h: &mut JoinHandle<T>) -> Polled<T> {
        let waker = Waker::from(self.0.clone());
        let poll = || Pin::new(h).poll(&mut Context::from_waker(&waker));
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(poll)).map_err(panic_text)
    }
    #[track_caller]
    fn check(&self, held: usize, wakes: u32, when: &str) {
        assert_eq!((self.held(), self.wakes()), (held, wakes), "(times held, wakes) {when}");
    }
}

#[allow(clippy::needless_pass_by_value, reason = "the shape that map_err wants")]
fn panic_text(e: Box<dyn std::any::Any + Send>) -> String {
    let text = e.downcast_ref::<&str>().map(ToString::to_string).or_else(|| e.downcast_ref::<String>().cloned());
    text.expect("a panic with a text")
}

/// `block_on` that gives back the text of a panic. The runtime can be used again.
fn run<F: Future>(r: &Runtime, f: F) -> Result<F::Output, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.block_on(f))).map_err(panic_text)
}

/// Turns, not time: enough of them for every queued task of these tests.
async fn turns() {
    for _ in 0..10 {
        rt2::yield_now().await;
    }
}

/// Unrelated tasks in the free slots. They end in the queue and nobody has polled their handles, so a waker that was left
/// in one of the slots is woken by them.
async fn use_the_slots_again() {
    let tasks: Vec<_> = (0..4u32).map(|i| rt2::spawn(async move { i })).collect();
    turns().await;
    for (i, h) in (0u32..).zip(tasks) {
        assert_eq!(h.await, i);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    Ready,
    PanicsInPoll,
    PanicsInDrop,
}

const ENDS: [End; 3] = [End::Ready, End::PanicsInPoll, End::PanicsInDrop];

impl End {
    /// What the poll of the handle gives that runs the child to this end on the spot.
    fn on_the_spot(self) -> Polled<u32> {
        match self {
            End::Ready => Ok(Poll::Ready(7)),
            End::PanicsInPoll => Err("in its poll".into()),
            End::PanicsInDrop => Err("in its drop".into()),
        }
    }
    /// What a poll of the handle gives once the child has come to this end.
    fn later(self) -> Polled<u32> {
        if self == End::Ready { Ok(Poll::Ready(7)) } else { Err(TOLD.into()) }
    }
    /// What `block_on` gives while the child comes to this end in the queue.
    fn in_block_on(self) -> Result<(), String> {
        self.on_the_spot().map(|_| ())
    }
}

/// Wakes itself and is pending `yields` times, then ends as told.
struct Child {
    yields: u32,
    end: End,
    polls: Rc<Cell<u32>>,
    returned: bool,
}

impl Child {
    fn new(yields: u32, end: End) -> Self {
        Child { yields, end, polls: Rc::default(), returned: false }
    }
}

impl Future for Child {
    type Output = u32;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        self.polls.set(self.polls.get() + 1);
        if self.yields > 0 {
            self.yields -= 1;
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        if self.end == End::PanicsInPoll {
            panic!("in its poll");
        }
        self.returned = true;
        Poll::Ready(7)
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        // Only after Ready: the drop that the runtime does in the same poll, and none in a teardown.
        if self.returned && self.end == End::PanicsInDrop {
            panic!("in its drop");
        }
    }
}

/// Why a handle may not run its child on the spot although the child is still `fresh`: paths 5, 6 and 7.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Refusal {
    ShareUsedUp,
    TooDeep,
    TooMuchStack,
}

fn refusals() -> Vec<Refusal> {
    let mut all = vec![Refusal::ShareUsedUp];
    // Miri gives locals addresses of its own choice, and the stack rule is off there.
    if !cfg!(miri) {
        all.push(Refusal::TooMuchStack);
    }
    // In a debug build 64 levels need more than 64 KB, so there it is the stack rule that ends the chain.
    if cfg!(miri) || !cfg!(debug_assertions) {
        all.push(Refusal::TooDeep);
    }
    all
}

/// Spawn and await children until one is refused. That one stays in the queue, detached.
fn use_up_the_share() {
    let w = Watch::default();
    for _ in 0..1000 {
        if w.poll(&mut rt2::spawn(async {})) == Ok(Poll::Pending) {
            return;
        }
    }
    panic!("1000 children ran in one poll");
}

#[inline(never)]
fn with_80_kb_of_stack<R>(f: impl FnOnce() -> R) -> R {
    let mut local = [1u8; 80 * 1024];
    std::hint::black_box(&mut local);
    let r = f();
    std::hint::black_box(&mut local);
    r
}

/// Runs `leaf` inside `n` tasks that wait for each other.
fn nested(n: u32, leaf: Pin<Box<dyn Future<Output = ()>>>) -> Pin<Box<dyn Future<Output = ()>>> {
    if n == 0 {
        return leaf;
    }
    Box::pin(async move { rt2::spawn(nested(n - 1, leaf)).await })
}

/// A task polls the handle of `child` with the waker of `first`, and that poll is refused for the reason `why`. The task
/// was queued before it spawned the child, so when it is polled again the child is still `fresh`. There `then` goes on.
async fn refused_then(why: Refusal, child: Child, first: &Watch, then: impl FnOnce(JoinHandle<u32>) + 'static) {
    let (first, polls) = (Watch(first.0.clone()), child.polls.clone());
    let leaf = async move {
        std::future::poll_fn(|cx| {
            cx.waker().wake_by_ref();
            Poll::Ready(())
        })
        .await;
        if why == Refusal::ShareUsedUp {
            use_up_the_share();
        }
        let mut h = rt2::spawn(child);
        let mut poll = || first.poll(&mut h);
        let refused = if why == Refusal::TooMuchStack { with_80_kb_of_stack(poll) } else { poll() };
        assert_eq!((refused, polls.get()), (Ok(Poll::Pending), 0), "{why:?}: the child ran");
        drop(first);
        rt2::yield_now().await;
        assert_eq!(polls.get(), 0, "{why:?}: the child ran before its spawner was polled again");
        then(h);
    };
    nested(if why == Refusal::TooDeep { 64 } else { 1 }, Box::pin(leaf)).await;
}

type Shared<T> = Rc<RefCell<Option<T>>>;
type Kept = Shared<JoinHandle<u32>>;

fn keep(kept: &Kept) -> impl FnOnce(JoinHandle<u32>) + 'static {
    let kept = kept.clone();
    move |h| *kept.borrow_mut() = Some(h)
}

/// The first reported program. With 200 tasks ahead of it, the child is still `fresh` in the second poll of the main
/// future.
#[test]
fn a_handle_polled_again_while_its_child_is_fresh_returns_the_value() {
    let v = with_timeout(5, || {
        rt().block_on(async {
            for _ in 0..200 {
                drop(rt2::spawn(async {}));
            }
            for _ in 0..128 {
                rt2::spawn(async {}).await;
            }
            let mut h = rt2::spawn(async { 7u32 });
            std::future::poll_fn(|cx| {
                let p = Pin::new(&mut h).poll(cx);
                if p.is_pending() {
                    cx.waker().wake_by_ref();
                }
                p
            })
            .await
        })
    });
    assert_eq!(v, 7);
}

/// Polls both halves in every poll, `a` first, until both are done.
async fn join(a: impl Future<Output = ()>, b: impl Future<Output = ()>) {
    let (mut a, mut b) = (std::pin::pin!(a), std::pin::pin!(b));
    let (mut a_done, mut b_done) = (false, false);
    std::future::poll_fn(|cx| {
        a_done = a_done || a.as_mut().poll(cx).is_ready();
        b_done = b_done || b.as_mut().poll(cx).is_ready();
        if a_done && b_done { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;
}

/// The second reported program. `yield_now` queues the task ahead of the children it spawns later in the same poll.
#[test]
fn a_task_that_joins_a_sleep_with_a_loop_of_spawn_and_await_finishes() {
    with_timeout(10, || {
        rt().block_on(async {
            let sleeps = async {
                rt2::yield_now().await;
                rt2::sleep(Duration::from_millis(1)).await;
            };
            let spawns = async {
                for i in 0..200u32 {
                    assert_eq!(rt2::spawn(async move { i }).await, i);
                }
            };
            rt2::spawn(join(sleeps, spawns)).await;
        });
    });
}

/// Path 1.
#[test]
fn a_child_that_is_ready_on_the_spot_does_not_keep_the_waker() {
    with_timeout(5, || {
        rt().block_on(async {
            let a = Watch::default();
            let mut h = rt2::spawn(Child::new(0, End::Ready));
            assert_eq!(a.poll(&mut h), Ok(Poll::Ready(7)));
            a.check(0, 0, "after Ready");
            drop(h);
            use_the_slots_again().await;
            a.check(0, 0, "after unrelated tasks");
        });
    });
}

/// Path 2, then 12, 13 or 14 (the child ends in the queue), then 9 or 10 (the next poll finds it ended).
#[test]
fn a_child_that_waits_wakes_the_waker_once_however_it_ends_in_the_queue() {
    for end in ENDS {
        with_timeout(5, move || {
            let (r, a, b) = (rt(), Watch::default(), Watch::default());
            let [mut h] = r.block_on(async {
                let mut h = rt2::spawn(Child::new(1, end));
                assert_eq!(a.poll(&mut h), Ok(Poll::Pending));
                a.check(1, 0, "while the child waits");
                [h]
            });
            assert_eq!(run(&r, turns()), end.in_block_on());
            a.check(0, 1, "after the child ended");
            r.block_on(async move {
                assert_eq!(b.poll(&mut h), end.later());
                drop(h);
                use_the_slots_again().await;
                a.check(0, 1, "after unrelated tasks");
                b.check(0, 0, "after unrelated tasks");
            });
        });
    }
}

/// Paths 3 and 4.
#[test]
fn a_child_that_panics_on_the_spot_does_not_keep_the_waker() {
    for end in [End::PanicsInPoll, End::PanicsInDrop] {
        with_timeout(5, move || {
            rt().block_on(async move {
                let (a, b) = (Watch::default(), Watch::default());
                let mut h = rt2::spawn(Child::new(0, end));
                assert_eq!(a.poll(&mut h), end.on_the_spot());
                a.check(0, 0, "after the panic");
                assert_eq!(b.poll(&mut h), end.later());
                drop(h);
                use_the_slots_again().await;
                a.check(0, 0, "after unrelated tasks");
                b.check(0, 0, "after unrelated tasks");
            });
        });
    }
}

/// Paths 5, 6 and 7, then 12, 13 or 14.
#[test]
fn a_refused_await_is_woken_once_by_the_child_in_the_queue() {
    for why in refusals() {
        for end in ENDS {
            with_timeout(5, move || {
                let (r, a, b, kept) = (rt(), Watch::default(), Watch::default(), Kept::default());
                let ended = run(&r, async {
                    refused_then(why, Child::new(0, end), &a, keep(&kept)).await;
                    turns().await;
                });
                assert_eq!(ended, end.in_block_on(), "{why:?}");
                a.check(0, 1, "after the child ended");
                let mut h = kept.take().unwrap();
                r.block_on(async move {
                    assert_eq!(b.poll(&mut h), end.later(), "{why:?}");
                    drop(h);
                    use_the_slots_again().await;
                    a.check(0, 1, "after unrelated tasks");
                    b.check(0, 0, "after unrelated tasks");
                });
            });
        }
    }
}

/// Paths 5, 6 and 7, then 1, 3 or 4: the child ends inside the second poll of the handle.
fn refused_then_ends_on_the_spot(end: End) {
    for why in refusals() {
        with_timeout(5, move || {
            rt().block_on(async move {
                let (a, b) = (Watch::default(), Watch::default());
                let (a2, b2) = (Watch(a.0.clone()), Watch(b.0.clone()));
                refused_then(why, Child::new(0, end), &a, move |mut h| {
                    assert_eq!(a2.held(), 2, "the test's own second hold, and the slot's");
                    assert_eq!(b2.poll(&mut h), end.on_the_spot(), "{why:?}");
                    assert_eq!((a2.held(), a2.wakes()), (1, 0), "{why:?}: the older waker is still in the slot, or was woken");
                    if end != End::Ready {
                        assert_eq!(b2.poll(&mut h), end.later(), "{why:?}");
                    }
                })
                .await;
                use_the_slots_again().await;
                a.check(0, 0, "of the older waker after unrelated tasks");
                b.check(0, 0, "of the newer waker after unrelated tasks");
            });
        });
    }
}

#[test]
fn a_refused_await_leaves_no_waker_when_the_child_is_then_ready_on_the_spot() {
    refused_then_ends_on_the_spot(End::Ready);
}

#[test]
fn a_refused_await_leaves_no_waker_when_the_child_then_panics_on_the_spot() {
    refused_then_ends_on_the_spot(End::PanicsInPoll);
}

#[test]
fn a_refused_await_leaves_no_waker_when_the_child_then_panics_in_its_drop_on_the_spot() {
    refused_then_ends_on_the_spot(End::PanicsInDrop);
}

/// Paths 5, 6 and 7, then 2: only the newer waker is kept, and only it is woken.
#[test]
fn a_refused_await_is_replaced_when_the_child_then_waits() {
    for why in refusals() {
        with_timeout(5, move || {
            rt().block_on(async move {
                let (a, b, c, kept) = (Watch::default(), Watch::default(), Watch::default(), Kept::default());
                let (b2, keep) = (Watch(b.0.clone()), keep(&kept));
                refused_then(why, Child::new(1, End::Ready), &a, move |mut h| {
                    assert_eq!(b2.poll(&mut h), Ok(Poll::Pending));
                    assert_eq!((b2.held(), b2.wakes()), (2, 0), "{why:?}: the slot holds the newer waker");
                    keep(h);
                })
                .await;
                a.check(0, 0, "of the older waker");
                turns().await;
                b.check(0, 1, "of the newer waker after the child ended");
                let mut h = kept.take().unwrap();
                assert_eq!(c.poll(&mut h), Ok(Poll::Ready(7)));
                drop(h);
                use_the_slots_again().await;
                a.check(0, 0, "of the older waker after unrelated tasks");
                b.check(0, 1, "of the newer waker after unrelated tasks");
                c.check(0, 0, "of the last waker after unrelated tasks");
            });
        });
    }
}

/// Path 8, twice each: a task was queued after the child, or the child was polled before.
#[test]
fn a_newer_waker_replaces_the_older_one_which_is_never_woken() {
    for polled_before in [false, true] {
        with_timeout(5, move || {
            rt().block_on(async move {
                let (a, b) = (Watch::default(), Watch::default());
                let mut h = rt2::spawn(Child::new(u32::from(polled_before), End::Ready));
                if !polled_before {
                    drop(rt2::spawn(async {}));
                }
                assert_eq!(a.poll(&mut h), Ok(Poll::Pending));
                a.check(1, 0, "of the older waker while it waits");
                assert_eq!(b.poll(&mut h), Ok(Poll::Pending));
                a.check(0, 0, "of the older waker once replaced");
                b.check(1, 0, "of the newer waker while it waits");
                turns().await;
                a.check(0, 0, "of the older waker after the child ended");
                b.check(0, 1, "of the newer waker after the child ended");
                assert_eq!(h.await, 7);
            });
        });
    }
}

/// Paths 9 and 10, with no earlier poll of the handle.
#[test]
fn a_child_that_already_ended_in_the_queue_does_not_keep_the_waker() {
    for end in ENDS {
        with_timeout(5, move || {
            let (r, a) = (rt(), Watch::default());
            let mut h = r.block_on(async { [rt2::spawn(Child::new(0, end))] });
            assert_eq!(run(&r, turns()), end.in_block_on());
            r.block_on(async move {
                assert_eq!(a.poll(&mut h[0]), end.later());
                a.check(0, 0, "after the poll");
                drop(h);
                use_the_slots_again().await;
                a.check(0, 0, "after unrelated tasks");
            });
        });
    }
}

/// Path 11: a handle that returned Ready. Its slot is another task's by now, and a waker waits there.
#[test]
fn a_handle_polled_after_ready_does_not_touch_the_waker_of_the_next_task() {
    with_timeout(5, || {
        rt().block_on(async {
            let (a, b) = (Watch::default(), Watch::default());
            let mut old = rt2::spawn(Child::new(0, End::Ready));
            assert_eq!(a.poll(&mut old), Ok(Poll::Ready(7)));
            let high = rt2::slab_capacity();
            let mut next = rt2::spawn(Child::new(1, End::Ready));
            assert_eq!(rt2::slab_capacity(), high, "the next task has the same slot");
            assert_eq!(b.poll(&mut next), Ok(Poll::Pending));
            assert_eq!(a.poll(&mut old), Err("rt2: JoinHandle polled after it returned Ready".into()));
            drop(old);
            a.check(0, 0, "of the misused waker");
            b.check(1, 0, "of the next task's waiter");
            turns().await;
            b.check(0, 1, "of the next task's waiter after it ended");
            assert_eq!(next.await, 7);
        });
    });
}

/// Path 11: a handle on another runtime, which has a task with a waiter in the slot of the same number.
#[test]
fn a_handle_on_another_runtime_does_not_touch_a_waker_there() {
    with_timeout(5, || {
        let (ra, rb) = (rt(), rt());
        let mut foreign = ra.block_on(async { [rt2::spawn(Child::new(0, End::Ready))] });
        rb.block_on(async {
            let (a, b) = (Watch::default(), Watch::default());
            let mut own = rt2::spawn(Child::new(1, End::Ready));
            assert_eq!(b.poll(&mut own), Ok(Poll::Pending));
            let refused = a.poll(&mut foreign[0]).unwrap_err();
            assert!(refused.contains("different runtime"), "{refused}");
            a.check(0, 0, "of the misused waker");
            b.check(1, 0, "of the waiter there");
            assert_eq!(own.await, 7);
            b.check(0, 0, "of the waiter there, replaced by the await");
        });
        let [foreign] = foreign;
        assert_eq!(ra.block_on(foreign), 7);
    });
}

/// Path 15, after a refused poll of a fresh child, after a poll that ran the child, and after one that found it queued.
#[test]
fn dropping_a_waiting_handle_drops_its_waker_and_the_child_still_runs() {
    for why in refusals() {
        with_timeout(5, move || {
            rt().block_on(async move {
                let (a, child) = (Watch::default(), Child::new(0, End::Ready));
                let polls = child.polls.clone();
                refused_then(why, child, &a, drop).await;
                a.check(0, 0, "after the handle was dropped");
                use_the_slots_again().await;
                a.check(0, 0, "after unrelated tasks");
                assert_eq!(polls.get(), 1, "{why:?}: the child runs once");
            });
        });
    }
    for yields in [0, 1] {
        with_timeout(5, move || {
            rt().block_on(async move {
                let (a, child) = (Watch::default(), Child::new(yields, End::Ready));
                let polls = child.polls.clone();
                let mut h = rt2::spawn(child);
                if yields == 0 {
                    drop(rt2::spawn(async {}));
                }
                assert_eq!(a.poll(&mut h), Ok(Poll::Pending));
                drop(h);
                a.check(0, 0, "after the handle was dropped");
                use_the_slots_again().await;
                a.check(0, 0, "after unrelated tasks");
                assert_eq!(polls.get(), yields + 1, "the child runs to its end");
            });
        });
    }
}

/// Path 16.
#[test]
fn dropping_the_runtime_drops_the_wakers_of_waiting_handles() {
    with_timeout(5, || {
        let (r, a, b) = (rt(), Watch::default(), Watch::default());
        let handles = r.block_on(async {
            let mut ran = rt2::spawn(Child::new(1, End::Ready));
            assert_eq!(a.poll(&mut ran), Ok(Poll::Pending));
            let mut queued = rt2::spawn(Child::new(0, End::Ready));
            drop(rt2::spawn(async {}));
            assert_eq!(b.poll(&mut queued), Ok(Poll::Pending));
            [ran, queued]
        });
        a.check(1, 0, "while it waits");
        b.check(1, 0, "while it waits");
        drop(r);
        a.check(0, 0, "after the runtime was dropped");
        b.check(0, 0, "after the runtime was dropped");
        drop(handles);
    });
}

/// Path 14 with a real task as the waiter: it must be told, not left waiting.
#[test]
fn whoever_awaits_a_child_that_panicked_in_its_drop_in_the_queue_is_told() {
    with_timeout(5, || {
        let r = rt();
        let waiting = r.block_on(async {
            let child = rt2::spawn(Child::new(2, End::PanicsInDrop));
            [rt2::spawn(caught(child))]
        });
        assert_eq!(run(&r, turns()), Err("in its drop".into()));
        let [waiting] = waiting;
        assert_eq!(r.block_on(waiting), Err(TOLD.into()));
    });
}

/// Path 4, then 10.
#[test]
fn awaiting_a_child_again_after_its_drop_panicked_on_the_spot_is_told() {
    with_timeout(5, || {
        rt().block_on(async {
            let mut child = rt2::spawn(Child::new(0, End::PanicsInDrop));
            assert_eq!(caught(&mut child).await, Err("in its drop".into()));
            assert_eq!(caught(&mut child).await, Err(TOLD.into()));
            drop(child);
            assert_eq!(rt2::spawn(async { 3 }).await, 3);
        });
    });
}

/// 30 children that panic, each with a handle that is dropped afterwards, must not take 30 slots.
fn failed_children_give_their_slots_back(end: End) {
    with_timeout(10, move || {
        // On the spot, with the panic caught inside the task.
        let high = rt().block_on(async {
            for _ in 0..30 {
                assert_eq!(caught(rt2::spawn(Child::new(0, end))).await.map(Poll::Ready), end.on_the_spot());
            }
            rt2::slab_capacity()
        });
        assert!(high <= 2, "on the spot: {high} slots");
        // In the queue, once with an entry of the child still linked there when the handle is dropped.
        for yields in [0, 1] {
            let r = rt();
            for _ in 0..30 {
                let h = r.block_on(async { [rt2::spawn(Child::new(yields, end))] });
                assert_eq!(run(&r, turns()), end.in_block_on());
                r.block_on(async { drop(h) });
            }
            let high = r.block_on(async { rt2::slab_capacity() });
            assert!(high <= 2, "in the queue, {yields} yields: {high} slots");
        }
    });
}

#[test]
fn children_that_panicked_in_their_drop_give_their_slots_back() {
    failed_children_give_their_slots_back(End::PanicsInDrop);
    // The handle is dropped by the same unwind. Nothing of the child is left that could panic again.
    with_timeout(5, || {
        let r = rt();
        for _ in 0..30 {
            assert_eq!(run(&r, async { rt2::spawn(Child::new(0, End::PanicsInDrop)).await }), Err("in its drop".into()));
        }
        let high = r.block_on(async { rt2::slab_capacity() });
        assert!(high <= 2, "in the unwind: {high} slots");
    });
}

#[test]
fn children_that_panicked_in_their_poll_give_their_slots_back() {
    failed_children_give_their_slots_back(End::PanicsInPoll);
}

/// Many tasks one after the other, none of which has a handle when it ends: the slab stays at its size.
const MANY: usize = if cfg!(miri) { 30 } else { 1000 };

#[test]
fn detached_children_that_panicked_give_their_slots_back() {
    with_timeout(20, || {
        for (end, yields) in [(End::PanicsInPoll, 0), (End::PanicsInPoll, 1), (End::PanicsInDrop, 0), (End::PanicsInDrop, 1)] {
            let r = rt();
            for _ in 0..MANY {
                let stopped = run(&r, async {
                    drop(rt2::spawn(Child::new(yields, end)));
                    turns().await;
                });
                assert_eq!(stopped, end.in_block_on());
            }
            let high = r.block_on(async { rt2::slab_capacity() });
            assert!(high <= 2, "{end:?}, {yields} yields: {high} slots");
        }
        // The handle goes in the unwind of the panic itself.
        let r = rt();
        for _ in 0..MANY {
            assert_eq!(run(&r, async { rt2::spawn(Child::new(0, End::PanicsInPoll)).await }), Err("in its poll".into()));
        }
        let high = r.block_on(async { rt2::slab_capacity() });
        assert!(high <= 2, "in the unwind: {high} slots");
    });
}

/// Panics in its poll and again when it is dropped.
struct PanicsTwice;

impl Future for PanicsTwice {
    type Output = ();
    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
        panic!("in its poll");
    }
}

impl Drop for PanicsTwice {
    fn drop(&mut self) {
        panic!("in its drop");
    }
}

/// The future of a detached task that panicked is dropped by the next `block_on`, and its panic comes out like any other.
#[test]
fn a_detached_child_that_panicked_is_dropped_once_and_outside_the_unwind() {
    with_timeout(5, || {
        let r = rt();
        let spawned = run(&r, async {
            drop(rt2::spawn(PanicsTwice));
            turns().await;
        });
        assert_eq!(spawned, Err("in its poll".into()));
        assert_eq!(run(&r, turns()), Err("in its drop".into()));
        assert_eq!(run(&r, turns()), Ok(()));
    });
}

#[test]
fn handles_dropped_outside_block_on_give_their_slots_back() {
    with_timeout(20, || {
        for end in ENDS {
            for in_another in [false, true] {
                let (r, other) = (rt(), rt());
                for _ in 0..MANY {
                    let h = r.block_on(async { [rt2::spawn(Child::new(0, end))] });
                    assert_eq!(run(&r, turns()), end.in_block_on());
                    if in_another {
                        other.block_on(async { drop(h) });
                    } else {
                        drop(h);
                    }
                }
                let high = r.block_on(async { rt2::slab_capacity() });
                assert!(high <= 2, "{end:?}, in another runtime: {in_another}: {high} slots");
            }
        }
    });
}

/// The same for a task that is not finished: it runs on, and its output goes when it ends.
#[test]
fn a_handle_dropped_outside_block_on_detaches_its_task() {
    with_timeout(5, || {
        let (r, out) = (rt(), Rc::new(()));
        let o = out.clone();
        let h = r.block_on(async {
            [rt2::spawn(async move {
                turns().await;
                o
            })]
        });
        drop(h);
        r.block_on(async {
            turns().await;
            turns().await;
        });
        assert_eq!(Rc::strong_count(&out), 1, "the output that nobody can read was kept");
    });
}

/// Wakes itself, then panics: its slot is queued when it fails.
struct WakesThenPanics(Rc<Cell<u32>>);

impl Future for WakesThenPanics {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        self.0.set(self.0.get() + 1);
        cx.waker().wake_by_ref();
        panic!("after its own wake");
    }
}

#[test]
fn a_child_that_woke_itself_and_panicked_is_never_polled_again() {
    with_timeout(5, || {
        let (r, polls) = (rt(), Rc::new(Cell::new(0)));
        // On the spot.
        let mut h = r.block_on(async {
            let mut h = rt2::spawn(WakesThenPanics(polls.clone()));
            assert_eq!(caught(&mut h).await, Err("after its own wake".into()));
            [h]
        });
        assert_eq!(run(&r, turns()), Ok(()));
        assert_eq!(polls.get(), 1);
        r.block_on(async {
            assert_eq!(caught(&mut h[0]).await, Err(TOLD.into()));
            drop(h);
        });
        // In the queue.
        let h = r.block_on(async { [rt2::spawn(WakesThenPanics(polls.clone()))] });
        assert_eq!(run(&r, turns()), Err("after its own wake".into()));
        assert_eq!(run(&r, turns()), Ok(()));
        assert_eq!(polls.get(), 2);
        r.block_on(async { drop(h) });
    });
}

#[test]
fn the_next_task_in_the_slot_of_a_failed_one_is_polled_in_the_queue() {
    for end in [End::PanicsInPoll, End::PanicsInDrop] {
        with_timeout(5, move || {
            rt().block_on(async move {
                assert!(caught(rt2::spawn(Child::new(0, end))).await.is_err());
                let next = Child::new(1, End::Ready);
                let polls = next.polls.clone();
                drop(rt2::spawn(next));
                assert_eq!(rt2::slab_capacity(), 1, "the next task has the slot of the failed one");
                turns().await;
                assert_eq!(polls.get(), 2, "{end:?}: the next task runs to its end");
            });
        });
    }
}

type OwnHandle<T> = Shared<JoinHandle<T>>;

/// A future that owns the handle of its own task. The field is dropped with the future, after its last poll.
struct Owner {
    me: OwnHandle<Rc<()>>,
    out: Rc<()>,
    /// Waits for this very task, through the handle.
    waits: Watch,
    end: End,
    polled: bool,
}

impl Future for Owner {
    type Output = Rc<()>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Rc<()>> {
        if self.end == End::PanicsInPoll {
            panic!("in its poll");
        }
        if !std::mem::replace(&mut self.polled, true) {
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        assert_eq!(self.waits.poll(self.me.borrow_mut().as_mut().unwrap()), Ok(Poll::Pending));
        Poll::Ready(self.out.clone())
    }
}

fn spawn_owner(end: End, out: &Rc<()>, waits: &Watch) {
    let me = OwnHandle::default();
    let h = rt2::spawn(Owner { me: me.clone(), out: out.clone(), waits: Watch(waits.0.clone()), end, polled: false });
    *me.borrow_mut() = Some(h);
}

/// Path 15, where the handle goes while the runtime drops the future that has just returned Ready.
#[test]
fn a_handle_dropped_with_its_own_future_detaches_the_task_and_is_not_woken() {
    with_timeout(5, || {
        rt().block_on(async {
            let (out, a) = (Rc::new(()), Watch::default());
            for _ in 0..30 {
                spawn_owner(End::Ready, &out, &a);
                turns().await;
            }
            a.check(0, 0, "after its handle was dropped");
            assert_eq!(Rc::strong_count(&out), 1, "an output that nobody can read any more was kept");
            assert!(rt2::slab_capacity() <= 2, "{} slots for 30 tasks one after the other", rt2::slab_capacity());
        });
    });
}

/// Spawns two tasks when it is dropped, and tells how many new slots they took and what a poll of the first gave. If a slot
/// was given back twice before, they get the same one.
struct SpawnsTwoInDrop(Shared<(usize, Polled<u32>)>);

impl Drop for SpawnsTwoInDrop {
    fn drop(&mut self) {
        let before = rt2::slab_capacity();
        let mut first = rt2::spawn(async { 1u32 });
        drop(rt2::spawn(async { 2u32 }));
        *self.0.borrow_mut() = Some((rt2::slab_capacity() - before, Watch::default().poll(&mut first)));
    }
}

/// The task that panicked stays in its slot until the runtime is dropped. Then its future goes, and with it the handle.
#[test]
fn a_failed_task_that_owns_its_handle_gives_its_slot_back_once() {
    with_timeout(5, || {
        let (r, seen) = (rt(), Rc::new(RefCell::new(None)));
        let guard = SpawnsTwoInDrop(seen.clone());
        let stopped = run(&r, async {
            spawn_owner(End::PanicsInPoll, &Rc::new(()), &Watch::default());
            drop(rt2::spawn(async move {
                let _guard = guard;
                std::future::pending::<()>().await;
            }));
            turns().await;
        });
        assert_eq!(stopped, Err("in its poll".into()));
        assert_eq!(run(&r, turns()), Ok(()));
        drop(r);
        // One free slot and a new one. The first task is not the last one spawned, so it waits in the queue.
        assert_eq!(seen.take(), Some((1, Ok(Poll::Pending))), "(new slots, the first task)");
    });
}

// Random trees of tasks.

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // Spread small seeds, and never zero, which xorshift cannot leave.
        Rng(seed.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 8
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// What happened to one task of a tree.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    polled: bool,
    /// It returned Ready or panicked.
    over: bool,
    drops: u32,
    outputs: u32,
    outputs_dropped: u32,
}

/// What one seed made, and what went wrong. A failed check is written down and not raised, because a parent catches the
/// panics of its children.
#[derive(Default)]
struct Trace {
    /// In the order of the spawns.
    tasks: RefCell<Vec<Seen>>,
    /// Polls that are running, inside each other. A task whose first poll is inside another one runs on the spot.
    inside: Cell<u32>,
    /// The last task that had its first poll from the queue.
    queued: Cell<Option<usize>>,
    /// Wakers used by hand, with the wakes each had when its handle was done with it.
    watches: RefCell<Vec<(Watch, u32)>>,
    wrong: RefCell<Vec<String>>,
}

/// Counts a running poll, also when it unwinds.
struct Inside<'a>(&'a Trace);

impl Drop for Inside<'_> {
    fn drop(&mut self) {
        self.0.inside.set(self.0.inside.get() - 1);
    }
}

impl Trace {
    fn enter(&self) -> Inside<'_> {
        self.inside.set(self.inside.get() + 1);
        Inside(self)
    }
    fn see<R>(&self, id: usize, f: impl FnOnce(&mut Seen) -> R) -> R {
        f(&mut self.tasks.borrow_mut()[id])
    }
    /// Tasks have their first poll in the order of their spawns, but the last one spawned may run on the spot.
    fn first_poll(&self, id: usize) {
        let spawned = self.tasks.borrow().len();
        if self.inside.get() > 0 {
            if id + 1 != spawned {
                self.wrong(format!("task {id} of {spawned} ran on the spot"));
            }
        } else if self.queued.replace(Some(id)) >= Some(id) {
            self.wrong(format!("task {id} had its turn in the queue after a later one"));
        }
    }
    fn wrong(&self, what: String) {
        self.wrong.borrow_mut().push(what);
    }
    /// The handle is done with this waker: Ready, a panic, a newer waker, or the handle is gone.
    fn done(&self, w: Watch, when: &str) {
        if w.held() != 0 || w.wakes() > 1 {
            self.wrong(format!("a waker is held {} times and was woken {} times {when}", w.held(), w.wakes()));
        }
        let wakes = w.wakes();
        self.watches.borrow_mut().push((w, wakes));
    }
}

/// The output of a task. It counts its drops.
#[derive(Debug)]
struct Out {
    value: u64,
    id: usize,
    trace: Rc<Trace>,
}

impl fmt::Debug for Trace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Trace")
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        self.trace.see(self.id, |t| t.outputs_dropped += 1);
    }
}

/// One task of a tree. `PAD` decides whether it fits into its slot.
struct Node<const PAD: usize> {
    body: Pin<Box<dyn Future<Output = u64>>>,
    /// `PanicsInPoll` is done by the body.
    end: End,
    returned: bool,
    id: usize,
    trace: Rc<Trace>,
    spawns_in_drop: bool,
    /// The handle of this very task, for some. It goes with the future, after `drop` below.
    _me: Option<OwnHandle<Out>>,
    _pad: [u64; PAD],
}

impl<const PAD: usize> Future for Node<PAD> {
    type Output = Out;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Out> {
        let (trace, id) = (self.trace.clone(), self.id);
        let before = trace.see(id, |t| {
            let before = *t;
            (t.polled, t.over) = (true, true);
            before
        });
        if before.over || before.drops > 0 {
            trace.wrong(format!("task {id} was polled again: {before:?}"));
        }
        if !before.polled {
            trace.first_poll(id);
        }
        let _inside = trace.enter();
        // `over` stays if this unwinds.
        let p = self.body.as_mut().poll(cx);
        self.returned = p.is_ready();
        trace.see(id, |t| t.over = p.is_ready());
        p.map(|value| {
            trace.see(id, |t| t.outputs += 1);
            Out { value, id, trace: trace.clone() }
        })
    }
}

impl<const PAD: usize> Drop for Node<PAD> {
    fn drop(&mut self) {
        self.trace.see(self.id, |t| t.drops += 1);
        if self.spawns_in_drop {
            // Two, because a slot that was given back twice goes to both.
            for _ in 0..2 {
                drop(rt2::spawn(node::<0>(LEAF, 0, &self.trace, None)));
            }
        }
        if self.returned && self.end == End::PanicsInDrop {
            panic!("in its drop");
        }
    }
}

/// The seed of a task that has no children, panics nowhere and spawns nothing in its `Drop`.
const LEAF: u64 = 2;

fn node<const PAD: usize>(seed: u64, depth: u32, trace: &Rc<Trace>, me: Option<OwnHandle<Out>>) -> Node<PAD> {
    let id = trace.tasks.borrow().len();
    trace.tasks.borrow_mut().push(Seen::default());
    let body = Box::pin(body(seed, depth, trace.clone(), me.clone()));
    Node { body, end: end_of(seed), returned: false, id, trace: trace.clone(), spawns_in_drop: seed & 0x700 == 0x700, _me: me, _pad: [0; PAD] }
}

fn end_of(seed: u64) -> End {
    match seed % 12 {
        0 => End::PanicsInPoll,
        1 => End::PanicsInDrop,
        _ => End::Ready,
    }
}

fn value_of(seed: u64) -> u64 {
    seed.rotate_left(17) ^ 0x5555
}

fn spawn_node(seed: u64, depth: u32, trace: &Rc<Trace>, me: Option<OwnHandle<Out>>) -> JoinHandle<Out> {
    if seed & 64 == 0 { rt2::spawn(node::<0>(seed, depth, trace, me)) } else { rt2::spawn(node::<40>(seed, depth, trace, me)) }
}

fn check_child(got: &Result<Out, String>, seed: u64, trace: &Trace) {
    let right = match (got, end_of(seed)) {
        (Ok(out), End::Ready) => out.value == value_of(seed),
        (Err(e), End::PanicsInPoll) => e == "in its poll" || e == TOLD,
        (Err(e), End::PanicsInDrop) => e == "in its drop" || e == TOLD,
        _ => false,
    };
    if !right {
        trace.wrong(format!("child {seed}, which ends {:?}, gave {got:?}", end_of(seed)));
    }
}

async fn await_node(mut h: JoinHandle<Out>, seed: u64, again: bool, trace: &Trace) {
    let got = caught(&mut h).await;
    check_child(&got, seed, trace);
    if got.is_err() && again {
        let second = caught(&mut h).await;
        if !matches!(&second, Err(e) if e == TOLD) {
            trace.wrong(format!("child {seed}, awaited again after its panic, gave {second:?}"));
        }
    }
}

/// Queues the running task now, so that a child it spawns after this is still `fresh` in its next poll.
async fn wake_self() {
    std::future::poll_fn(|cx| {
        cx.waker().wake_by_ref();
        Poll::Ready(())
    })
    .await;
}

async fn yields(n: u64) {
    for _ in 0..n {
        rt2::yield_now().await;
    }
}

async fn spawn_and_await(n: u64, trace: &Trace) {
    for i in 0..n {
        let got = rt2::spawn(async move { i }).await;
        if got != i {
            trace.wrong(format!("child {i} of a loop gave {got}"));
        }
    }
}

/// Polls the handle by hand one to three times, each time with a new counting waker, then drops or awaits it.
async fn poll_by_hand(rng: &mut Rng, depth: u32, trace: &Rc<Trace>) {
    if rng.below(2) == 0 {
        wake_self().await;
    }
    if rng.below(2) == 0 {
        spawn_and_await(127, trace).await;
        use_up_the_share();
    }
    let seed = rng.next();
    let mut h = spawn_node(seed, depth, trace, None);
    let mut last: Option<Watch> = None;
    for _ in 0..=rng.below(3) {
        let w = Watch::default();
        let wakes = last.as_ref().map(Watch::wakes);
        let got = w.poll(&mut h);
        if let Some(older) = last.take() {
            if Some(older.wakes()) != wakes {
                trace.wrong("a newer poll woke the older waker".into());
            }
            trace.done(older, "after a newer poll");
        }
        match got {
            Ok(Poll::Pending) => last = Some(w),
            Ok(Poll::Ready(v)) => {
                trace.done(w, "after Ready");
                return check_child(&Ok(v), seed, trace);
            }
            Err(e) => {
                trace.done(w, "after a panic");
                return check_child(&Err(e), seed, trace);
            }
        }
        yields(rng.below(3)).await;
    }
    let last = last.expect("every poll was Pending");
    let wakes = last.wakes();
    if rng.below(3) == 0 {
        drop(h);
    } else {
        await_node(h, seed, true, trace).await;
    }
    if last.wakes() != wakes {
        trace.wrong("the drop of a handle, or a newer waker, woke the older waker".into());
    }
    trace.done(last, "after its handle was awaited or dropped");
}

async fn body(seed: u64, depth: u32, trace: Rc<Trace>, me: Option<OwnHandle<Out>>) -> u64 {
    let mut rng = Rng::new(seed);
    let steps = if depth == 0 { 0 } else { 1 + rng.below(4) };
    for _ in 0..steps {
        let child = rng.next();
        match rng.below(9) {
            0 | 1 => await_node(spawn_node(child, depth - 1, &trace, None), child, rng.below(2) == 0, &trace).await,
            2 => {
                let first = spawn_node(child, depth - 1, &trace, None);
                let other = rng.next();
                let second = spawn_node(other, depth - 1, &trace, None);
                yields(rng.below(3)).await;
                await_node(second, other, false, &trace).await;
                await_node(first, child, true, &trace).await;
            }
            3 => drop(spawn_node(child, depth - 1, &trace, None)),
            4 => {
                let (n, early) = (rng.below(4), rng.below(200));
                let other = async {
                    spawn_and_await(early, &trace).await;
                    await_node(spawn_node(child, depth - 1, &trace, None), child, true, &trace).await;
                };
                join(yields(n), other).await;
            }
            5 => {
                wake_self().await;
                spawn_and_await(100 + rng.below(100), &trace).await;
            }
            6 => {
                // The task keeps its own handle: nobody else awaits it.
                let me = OwnHandle::default();
                let h = spawn_node(child, depth - 1, &trace, Some(me.clone()));
                *me.borrow_mut() = Some(h);
            }
            _ => poll_by_hand(&mut rng, depth - 1, &trace).await,
        }
    }
    yields(rng.below(4)).await;
    if end_of(seed) == End::PanicsInPoll {
        panic!("in its poll");
    }
    if let Some(me) = me {
        // The handle goes with this future, so this waker may not be woken when the task is over.
        let w = Watch::default();
        let got = w.poll(me.borrow_mut().as_mut().expect("the spawner put it there"));
        if !matches!(got, Ok(Poll::Pending)) {
            trace.wrong(format!("a task that polled its own handle got {got:?}"));
        }
        trace.watches.borrow_mut().push((w, 0));
    }
    value_of(seed)
}

/// `block_on` until it returns: a task that panics in the queue ends it, and the others go on in the next one. `None`: a
/// panic that no task was to make.
fn run_through<F: Future>(r: &Runtime, trace: &Trace, f: impl Fn() -> F) -> Option<F::Output> {
    loop {
        match run(r, f()) {
            Ok(v) => return Some(v),
            Err(e) if e == "in its poll" || e == "in its drop" => {}
            Err(e) => {
                trace.wrong(format!("block_on panicked: {e}"));
                return None;
            }
        }
    }
}

/// A whole tree. Its root handle is outside `block_on`, so it outlives one that a panic ends.
fn tree(r: &Runtime, root: u64, drain: bool, trace: &Rc<Trace>) -> Option<()> {
    let h = RefCell::new(None);
    run_through(r, trace, || async { *h.borrow_mut() = Some(spawn_node(root, 3, trace, None)) })?;
    let got = run_through(r, trace, || {
        caught(std::future::poll_fn(|cx| {
            let _inside = trace.enter();
            Pin::new(h.borrow_mut().as_mut().unwrap()).poll(cx)
        }))
    })?;
    check_child(&got, root, trace);
    run_through(r, trace, || async { drop(h.take()) })?;
    if drain {
        run_through(r, trace, use_the_slots_again)?;
    }
    Some(())
}

/// Everything wrong with one seed; empty if nothing is.
fn random_tree(seed: u64) -> Vec<String> {
    let trace = Rc::new(Trace::default());
    let mut rng = Rng::new(seed);
    let r = rt();
    for _ in 0..2 {
        // Half the time the detached rest runs on, else it meets the next tree or goes with the runtime.
        if tree(&r, rng.next(), rng.below(2) == 0, &trace).is_none() {
            return trace.wrong.take();
        }
    }
    if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(r))) {
        trace.wrong(format!("the drop of the runtime panicked: {}", panic_text(e)));
    }
    for (id, t) in trace.tasks.borrow().iter().enumerate() {
        if t.drops != 1 || t.outputs != t.outputs_dropped {
            trace.wrong(format!("task {id}: {t:?}"));
        }
    }
    for (i, (w, wakes)) in trace.watches.borrow().iter().enumerate() {
        if w.held() != 0 || w.wakes() != *wakes {
            trace.wrong(format!("waker {i}: held {} times at the end, {} wakes, {wakes} when its handle was done", w.held(), w.wakes()));
        }
    }
    trace.wrong.take()
}

/// One seed again: `RT2_SEED=17 cargo test --features rt2 --test rt2_spawn random`.
#[test]
fn random_trees_of_tasks_give_the_right_values_and_leave_no_waker() {
    let one = std::env::var("RT2_SEED").ok().map(|s| s.parse::<u64>().expect("RT2_SEED is a number"));
    let seeds = one.map_or(0..if cfg!(miri) { 4 } else { 300 }, |s| s..s + 1);
    for seed in seeds {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(random_tree(seed)));
        let got = rx.recv_timeout(Duration::from_secs(if cfg!(miri) { 1200 } else { 20 }));
        assert_eq!(got, Ok(Vec::new()), "seed {seed} (a timeout: it hangs; a closed channel: its thread panicked, see above)");
    }
}
