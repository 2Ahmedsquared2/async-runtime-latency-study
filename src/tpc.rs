//! Our own runtime (spec B3, Session 671286df), v1 core: one executor per
//! pinned core, `!Send` tasks that never migrate, no work stealing, and a loop
//! that never parks (busy-poll). Each iteration runs at most `budget` ready
//! tasks, then fires due timers. I/O (epoll, zero-timeout) is a later PR.
//!
//! No lost wakeups: a task's `queued` flag is cleared *before* it is polled,
//! so a wake that comes after that re-queues it. A wake that came before finds
//! the flag set and pushes nothing, so the poll has to see what the waking
//! thread wrote. That is why the flag is cleared with a swap: it reads what the
//! wakes left there. A store reads nothing, and the poll could miss it. (Not
//! covered: `block_on` inside `block_on` of the same runtime. The inner loop
//! drops wakes of the future or task around it.)
//! A finished task's flag is left set forever and its slot generation is
//! bumped, so stale wakers do nothing; no poll follows, so a store is enough
//! there. Wakes from any thread go through one lock-free queue per core.
#![forbid(unsafe_code)]
use crossbeam_queue::SegQueue;
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::future::Future;
use std::pin::Pin as StdPin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

const MAIN: u32 = u32::MAX;

#[derive(Debug, Clone)]
pub struct Config {
    /// Core to pin the executor thread to; `None` = do not pin.
    pub core: Option<usize>,
    /// Slab size, including the slot reserved for the `block_on` future.
    pub capacity: usize,
    /// Max task polls per loop iteration (frozen at 64 in the spec).
    pub budget: usize,
}
impl Default for Config {
    fn default() -> Self { Config { core: None, capacity: 65_536, budget: 64 } }
}

/// Outcome of the pin request; recorded so a run is never silently unpinned.
#[derive(Debug, Clone, PartialEq)]
pub enum Pin { Pinned(usize), Unpinned(String) }

fn try_pin(core: Option<usize>) -> Pin {
    let Some(c) = core else { return Pin::Unpinned("not requested".into()) };
    let ids = core_affinity::get_core_ids().unwrap_or_default();
    match ids.into_iter().find(|i| i.id == c) {
        None => Pin::Unpinned(format!("core {c} not available")),
        Some(id) if core_affinity::set_for_current(id) => Pin::Pinned(c),
        Some(_) => Pin::Unpinned(format!("affinity to core {c} refused")),
    }
}

struct TaskWaker { slot: u32, gen: u32, queued: AtomicBool, inbox: Arc<SegQueue<(u32, u32)>> }
impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) { self.wake_by_ref() }
    fn wake_by_ref(self: &Arc<Self>) {
        if !self.queued.swap(true, Ordering::AcqRel) { self.inbox.push((self.slot, self.gen)); }
    }
}

type Task = StdPin<Box<dyn Future<Output = ()>>>;
struct Slot { gen: u32, task: Option<Task>, flag: Option<Arc<TaskWaker>> }

struct Timer { at: Instant, seq: u64, waker: Waker }
impl PartialEq for Timer { fn eq(&self, o: &Self) -> bool { (self.at, self.seq) == (o.at, o.seq) } }
impl Eq for Timer {}
impl PartialOrd for Timer { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
impl Ord for Timer { fn cmp(&self, o: &Self) -> std::cmp::Ordering { (self.at, self.seq).cmp(&(o.at, o.seq)) } }

struct Local {
    inbox: Arc<SegQueue<(u32, u32)>>,
    slots: RefCell<Vec<Slot>>,
    free: RefCell<Vec<u32>>,
    timers: RefCell<BinaryHeap<Reverse<Timer>>>,
    seq: Cell<u64>,
    max_polls: Cell<usize>,
}

thread_local! { static CUR: RefCell<Option<Rc<Local>>> = const { RefCell::new(None) }; }
fn cur() -> Rc<Local> {
    CUR.with(|c| c.borrow().clone()).expect("not inside tpc::Runtime::block_on")
}

pub struct Runtime { cfg: Config, pin: Pin, local: Rc<Local> }

impl Runtime {
    /// Pins the calling thread (the one that will call `block_on`) if asked.
    pub fn new(cfg: Config) -> Self {
        assert!(cfg.capacity >= 1 && cfg.budget >= 1);
        let pin = try_pin(cfg.core);
        let n = cfg.capacity - 1; // one slot is the block_on future
        let local = Rc::new(Local {
            inbox: Arc::new(SegQueue::new()),
            slots: RefCell::new((0..n).map(|_| Slot { gen: 0, task: None, flag: None }).collect()),
            free: RefCell::new((0..n as u32).rev().collect()),
            timers: RefCell::new(BinaryHeap::with_capacity(1024)),
            seq: Cell::new(0),
            max_polls: Cell::new(0),
        });
        Runtime { cfg, pin, local }
    }
    pub fn pin(&self) -> Pin { self.pin.clone() }

    pub fn block_on<F: Future>(&self, f: F) -> F::Output {
        struct Reset(Option<Rc<Local>>);
        impl Drop for Reset { fn drop(&mut self) { let p = self.0.take(); CUR.with(|c| *c.borrow_mut() = p); } }
        let _reset = Reset(CUR.with(|c| c.borrow_mut().replace(self.local.clone())));
        let l = &self.local;
        let mut f = std::pin::pin!(f);
        let main = Arc::new(TaskWaker { slot: MAIN, gen: 0, queued: AtomicBool::new(true), inbox: l.inbox.clone() });
        let main_w = Waker::from(main.clone());
        l.inbox.push((MAIN, 0));
        loop {
            let mut polls = 0;
            while polls < self.cfg.budget {
                let Some((slot, gen)) = l.inbox.pop() else { break };
                if slot == MAIN {
                    polls += 1;
                    main.queued.swap(false, Ordering::AcqRel);
                    if let Poll::Ready(v) = f.as_mut().poll(&mut Context::from_waker(&main_w)) {
                        l.max_polls.set(l.max_polls.get().max(polls));
                        return v;
                    }
                    continue;
                }
                let (mut task, flag) = {
                    let mut s = l.slots.borrow_mut();
                    let s = &mut s[slot as usize];
                    if s.gen != gen { continue; } // stale wake
                    match s.task.take() { Some(t) => (t, s.flag.clone().unwrap()), None => continue }
                };
                polls += 1;
                flag.queued.swap(false, Ordering::AcqRel);
                let w = Waker::from(flag.clone());
                let done = task.as_mut().poll(&mut Context::from_waker(&w)).is_ready();
                let mut s = l.slots.borrow_mut();
                let s = &mut s[slot as usize];
                if done {
                    flag.queued.store(true, Ordering::Release); // close: later wakes are no-ops
                    s.gen = s.gen.wrapping_add(1);
                    s.flag = None;
                    l.free.borrow_mut().push(slot);
                } else {
                    s.task = Some(task);
                }
            }
            l.max_polls.set(l.max_polls.get().max(polls));
            fire_timers(l);
            if polls == 0 { std::hint::spin_loop(); } // busy-poll, never park
        }
    }
}

fn fire_timers(l: &Local) {
    let now = Instant::now();
    let mut h = l.timers.borrow_mut();
    while h.peek().is_some_and(|t| t.0.at <= now) { h.pop().unwrap().0.waker.wake(); }
}

#[derive(Debug, PartialEq)]
pub struct Full;

struct JoinState<T> { val: Option<T>, waker: Option<Waker> }
/// Await for the task's output; dropping it detaches the task.
pub struct JoinHandle<T>(Rc<RefCell<JoinState<T>>>);
impl<T> Future for JoinHandle<T> {
    type Output = T;
    fn poll(self: StdPin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let mut s = self.0.borrow_mut();
        match s.val.take() { Some(v) => Poll::Ready(v), None => { s.waker = Some(cx.waker().clone()); Poll::Pending } }
    }
}

/// Spawn onto the current core. Errors instead of growing when the slab is full.
pub fn spawn_local<F: Future + 'static>(f: F) -> Result<JoinHandle<F::Output>, Full> {
    let l = cur();
    let slot = l.free.borrow_mut().pop().ok_or(Full)?;
    let st = Rc::new(RefCell::new(JoinState { val: None, waker: None }));
    let st2 = st.clone();
    let task: Task = Box::pin(async move {
        let v = f.await;
        let w = { let mut s = st2.borrow_mut(); s.val = Some(v); s.waker.take() };
        if let Some(w) = w { w.wake(); }
    });
    let mut slots = l.slots.borrow_mut();
    let s = &mut slots[slot as usize];
    s.task = Some(task);
    s.flag = Some(Arc::new(TaskWaker { slot, gen: s.gen, queued: AtomicBool::new(true), inbox: l.inbox.clone() }));
    l.inbox.push((slot, s.gen));
    Ok(JoinHandle(st))
}

/// Re-queue the current task behind the others that are ready.
pub async fn yield_now() {
    let mut yielded = false;
    std::future::poll_fn(|cx| if yielded { Poll::Ready(()) } else { yielded = true; cx.waker().wake_by_ref(); Poll::Pending }).await
}

/// Timer checked every loop iteration, so resolution is one iteration, not 1 ms.
pub async fn sleep(d: Duration) {
    let at = Instant::now() + d;
    let mut armed = false;
    std::future::poll_fn(|cx| {
        if Instant::now() >= at { return Poll::Ready(()); }
        if !armed {
            armed = true;
            let l = cur();
            let seq = l.seq.get(); l.seq.set(seq + 1);
            l.timers.borrow_mut().push(Reverse(Timer { at, seq, waker: cx.waker().clone() }));
        }
        Poll::Pending
    }).await
}

pub struct Stats { pub max_polls_per_iter: usize }
pub fn stats() -> Stats { Stats { max_polls_per_iter: cur().max_polls.get() } }

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    #[test]
    fn pinning_falls_back_when_core_unavailable() {
        let rt = Runtime::new(Config { core: Some(1_000_000), ..Config::default() });
        assert!(matches!(rt.pin(), Pin::Unpinned(_)), "got {:?}", rt.pin());
        assert_eq!(rt.block_on(async { 7 }), 7, "must still run unpinned");
    }

    #[test]
    fn pins_to_an_available_core() {
        let rt = Runtime::new(Config { core: Some(0), ..Config::default() });
        // Some sandboxes refuse affinity; then the fallback must say why.
        match rt.pin() { Pin::Pinned(0) | Pin::Unpinned(_) => {}, p => panic!("{p:?}") }
        assert!(matches!(Runtime::new(Config::default()).pin(), Pin::Unpinned(_)));
    }

    #[test]
    fn spawned_tasks_all_complete() {
        let rt = Runtime::new(Config::default());
        let n = Arc::new(AtomicUsize::new(0));
        let sum = rt.block_on({ let n = n.clone(); async move {
            let hs: Vec<_> = (0..1000u64).map(|i| { let n = n.clone();
                spawn_local(async move { yield_now().await; n.fetch_add(1, Ordering::SeqCst); i }).unwrap() }).collect();
            let mut s = 0; for h in hs { s += h.await; } s } });
        assert_eq!(n.load(Ordering::SeqCst), 1000);
        assert_eq!(sum, 999 * 1000 / 2);
    }

    #[test]
    fn spawn_beyond_capacity_errors_and_slots_are_reused() {
        let rt = Runtime::new(Config { capacity: 4, ..Config::default() });
        rt.block_on(async {
            let hs: Vec<_> = (0..3).map(|_| spawn_local(async {}).unwrap()).collect(); // block_on holds slot 0
            assert!(spawn_local(async {}).is_err());
            for h in hs { h.await; }
            for _ in 0..100 { spawn_local(async {}).unwrap().await; } // reuse, never grows
        });
    }

    #[test]
    fn stale_generation_wake_is_ignored() {
        let rt = Runtime::new(Config { capacity: 2, ..Config::default() });
        rt.block_on(async {
            let w = spawn_local(async { std::future::poll_fn(|cx| std::task::Poll::Ready(cx.waker().clone())).await }).unwrap().await;
            let polled = Arc::new(AtomicUsize::new(0));
            let p = polled.clone();
            let h = spawn_local(async move { p.fetch_add(1, Ordering::SeqCst); std::future::pending::<()>().await }).unwrap();
            yield_now().await;
            w.wake(); // old task's waker, same slot, old generation
            yield_now().await; yield_now().await;
            assert_eq!(polled.load(Ordering::SeqCst), 1);
            drop(h);
        });
    }

    #[test]
    fn no_lost_wakeups_from_other_threads() {
        let rt = Runtime::new(Config::default());
        rt.block_on(async {
            for _ in 0..20_000 {
                let ev = Arc::new(event_listener::Event::new());
                let l = ev.listen();
                let e2 = ev.clone();
                let t = std::thread::spawn(move || { e2.notify(1); });
                l.await;
                t.join().unwrap();
            }
        });
    }

    /// On a cache line of its own: on x86 the fault below needs a read that does not wait for the write to `queued`.
    #[repr(align(128))]
    struct Sent(AtomicU32);

    /// Another thread writes a number and wakes a future, twice in a row. The second wake may find `queued` still set. Then it leaves
    /// everything to the poll that the first one asked for, so that poll has to see the second number. A probe task is woken after both:
    /// the inbox is first in, first out, so once the probe is polled that poll is over. Returns in how many rounds the number was not seen.
    /// The probe itself cannot be missed: its next wake comes after its answer, and by then the thread sees its flag cleared.
    fn lost_wakes(rounds: u32, spawned: bool) -> u32 {
        let sent = Arc::new(Sent(AtomicU32::new(0)));
        let answered = Arc::new(AtomicU32::new(0));
        let (to_thread, wakers) = std::sync::mpsc::channel::<(bool, Waker)>();
        let thread = std::thread::spawn({ let (sent, answered) = (sent.clone(), answered.clone()); move || {
            let (a, b) = (wakers.recv().unwrap(), wakers.recv().unwrap());
            let (target, probe) = if a.0 { (a.1, b.1) } else { (b.1, a.1) };
            for round in 1..=rounds {
                sent.0.store(2 * round - 1, Ordering::Relaxed);
                target.wake_by_ref();
                // Another distance in each round, so that some second wakes meet the owner while it clears the flag. Miri needs none.
                for step in 0..if cfg!(miri) { 0 } else { round % 1024 } { std::hint::black_box(step); }
                sent.0.store(2 * round, Ordering::Relaxed);
                target.wake_by_ref();
                probe.wake_by_ref();
                while answered.load(Ordering::Acquire) != round { std::hint::spin_loop(); }
            }
        }});
        let (seen, lost, over) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
        let end = Rc::new(RefCell::new(None::<Waker>));
        let mut hello = Some(to_thread.clone());
        let target = { let (seen, over, end) = (seen.clone(), over.clone(), end.clone()); std::future::poll_fn(move |cx| {
            seen.set(sent.0.load(Ordering::Relaxed)); // first, right after the flag was cleared
            if let Some(h) = hello.take() { *end.borrow_mut() = Some(cx.waker().clone()); h.send((true, cx.waker().clone())).unwrap(); }
            if over.get() { Poll::Ready(()) } else { Poll::Pending }
        })};
        let (lost2, mut hello, mut round) = (lost.clone(), Some(to_thread), 0);
        let probe = std::future::poll_fn(move |cx| {
            if let Some(h) = hello.take() { h.send((false, cx.waker().clone())).unwrap(); return Poll::Pending; }
            round += 1;
            if seen.get() != 2 * round { lost2.set(lost2.get() + 1); }
            answered.store(round, Ordering::Release);
            if round < rounds { return Poll::Pending; }
            over.set(true);
            end.borrow().as_ref().unwrap().wake_by_ref();
            Poll::Ready(())
        });
        let rt = Runtime::new(Config { capacity: 4, ..Config::default() });
        rt.block_on(async {
            drop(spawn_local(probe).unwrap());
            if spawned { spawn_local(target).unwrap().await } else { target.await }
        });
        thread.join().unwrap();
        println!("LOST {} of {rounds} rounds, {}", lost.get(), if spawned { "a spawned task" } else { "the main future" });
        lost.get()
    }

    const WAKE_ROUNDS: u32 = if cfg!(miri) { 200 } else { 200_000 };

    #[test]
    fn the_main_future_sees_what_a_second_wake_brought() { assert_eq!(lost_wakes(WAKE_ROUNDS, false), 0); }

    #[test]
    fn a_spawned_task_sees_what_a_second_wake_brought() { assert_eq!(lost_wakes(WAKE_ROUNDS, true), 0); }

    #[test]
    fn budget_bounds_tasks_per_iteration() {
        let rt = Runtime::new(Config { budget: 8, ..Config::default() });
        let max = rt.block_on(async {
            for _ in 0..100 { spawn_local(async { loop { yield_now().await } }).unwrap(); }
            yield_now().await;
            stats().max_polls_per_iter
        });
        assert!(max <= 8, "max polls per iteration {max}");
    }

    #[test]
    fn sleep_has_sub_millisecond_resolution() {
        // Median, not max: the max is set by OS preemption when the test
        // threads share cores, which is not the runtime's timer resolution.
        let rt = Runtime::new(Config::default());
        let mut late = rt.block_on(async {
            let d = Duration::from_micros(100);
            let mut v = Vec::new();
            for _ in 0..200 { let t = Instant::now(); sleep(d).await;
                let e = t.elapsed(); assert!(e >= d, "woke early: {e:?}"); v.push(e - d); }
            v });
        late.sort();
        assert!(late[100] < Duration::from_millis(1), "median lateness {:?}", late[100]);
    }
}
