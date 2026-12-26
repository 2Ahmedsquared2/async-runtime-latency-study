//! `awake` on smol (`"turn"`) and compio (`"turn"` and `"op"`): how many turns pass between an event being ready and the task having it.
//! `"helper"` on smol takes no events itself, so there the question is which thread brings them.
//! Expected: a few, whatever the turn the event falls on. With an always-ready task beside the body (`spinner_us`) smol looks at
//! events once in 200 turns and compio once in `event_interval`, so the same counts reach 200 there.
#![cfg(target_os = "linux")]
use async_runtime_latency::awake;
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SAMPLES: u64 = 200;
/// The turn that sees the event, the look at events, and the turn that runs the task, and one to spare.
const FEW: u64 = 3;

type Due = Box<dyn FnMut() -> bool>;
/// Counts turns, and notes the first turn on which the event of this sample is ready.
#[derive(Clone, Default)]
struct Turns(Rc<Inner>);
#[derive(Default)]
struct Inner { now: Cell<u64>, due: RefCell<Option<Due>>, ready: Cell<u64>, late: RefCell<Vec<u64>> }
impl Turns {
    /// Called by the loop on every turn.
    fn turn(&self) {
        self.0.now.set(self.0.now.get() + 1);
        let mut due = self.0.due.borrow_mut();
        if due.as_mut().is_some_and(|d| d()) { *due = None; self.0.ready.set(self.0.now.get()); }
    }
    /// `due` is asked on every turn and says when the event is ready. It may also be what makes it ready.
    fn expect(&self, due: impl FnMut() -> bool + 'static) { *self.0.due.borrow_mut() = Some(Box::new(due)); }
    /// Turns until the task had the event. None passed when it came before a turn could see it.
    fn taken(&self) {
        let seen = self.0.due.borrow_mut().take().is_none();
        self.0.late.borrow_mut().push(if seen { self.0.now.get() - self.0.ready.get() } else { 0 });
    }
    /// Nine in ten within `FEW`: a machine that stops a thread between two steps can spoil single samples.
    fn check(&self, what: &str) {
        let mut l = self.0.late.take();
        l.sort_unstable();
        assert_eq!(l.len() as u64, SAMPLES, "{what}");
        let (mid, p90, max) = (l[l.len() / 2], l[l.len() * 9 / 10], l[l.len() - 1]);
        println!("{what}: turns until taken: median {mid}, p90 {p90}, max {max}");
        assert!(p90 <= FEW, "{what}: turns until taken: median {mid}, p90 {p90}, max {max}");
    }
}

/// All smol loops of a process share one reactor, and a loop that finds it taken waits for the other one to pass its events on.
/// A measured process has one loop, so the tests here take turns.
static ONE_SMOL: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn alone<T>(run: impl FnOnce() -> T) -> T {
    let _turn = ONE_SMOL.lock().unwrap_or_else(|e| e.into_inner()); // the panic test poisons it
    run()
}

/// `body` runs as a spawned task, which is polled only when something wakes it. The body itself is polled on every turn, and smol's
/// sockets and timers then try again by themselves, so a loop that never looks at events would pass.
fn on_smol<'a, T: 'a>(turns: &Turns, body: impl std::future::Future<Output = T> + 'a) -> T {
    let (ex, t) = (smol::LocalExecutor::new(), turns.clone());
    let task = ex.spawn(body);
    alone(|| awake::smol(&ex, task, move || t.turn()))
}
/// The same with `"helper"`: this thread never looks at events, so what wakes `body` has to come from the "async-io" thread.
fn on_smol_helper<'a, T: 'a>(turns: &Turns, body: impl std::future::Future<Output = T> + 'a) -> T {
    let (ex, t) = (smol::LocalExecutor::new(), turns.clone());
    let task = ex.spawn(body);
    alone(|| awake::smol_helper(&ex, task, move || t.turn()))
}
/// The two ways that keep compio awake: `"turn"`, a loop that never waits, and `"op"`, an operation that is always done.
#[derive(Clone, Copy)]
enum Way { Turn, Op }
fn on_compio<T: 'static>(way: Way, turns: &Turns, body: impl std::future::Future<Output = T> + 'static) -> T {
    // The interval of the measured trials.
    let (rt, t) = (compio::runtime::RuntimeBuilder::new().event_interval(256).build().unwrap(), turns.clone());
    match way {
        Way::Turn => awake::compio(&rt, body, move || t.turn()),
        Way::Op => awake::compio_op(&rt, body, move || t.turn()),
    }
}

/// A write to `peer` on a turn that differs from sample to sample, once the reader waits.
fn write_later(turns: &Turns, peer: &Rc<std::net::TcpStream>, sample: u64) {
    let (mut left, peer) = (5 + sample * 37 % 300, peer.clone());
    turns.expect(move || { left -= 1; if left == 0 { (&*peer).write_all(&[7]).unwrap(); } left == 0 });
}
fn wait_of(sample: u64) -> Duration { Duration::from_micros(200 + sample * 7) }

#[test]
fn smol_takes_a_ready_socket_within_a_few_turns() {
    let t = Turns::default();
    on_smol(&t, async {
        use futures_lite::AsyncReadExt;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let peer = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        peer.set_nodelay(true).unwrap();
        let (peer, mut s) = (Rc::new(peer), smol::net::TcpStream::try_from(l.accept().unwrap().0).unwrap());
        for i in 0..SAMPLES {
            write_later(&t, &peer, i);
            s.read_exact(&mut [0]).await.unwrap();
            t.taken();
        }
    });
    t.check("smol socket");
}

/// While the loop stands still for some 10 ms, the "async-io" thread takes the reactor and waits without a limit. The next event makes it let go, but `spawn`
/// and `wake` have none, and every turn would skip the look at events until the end of the run. So the loop has to get the reactor back by itself:
/// a socket that becomes ready 40,000 turns after a pause is brought by this thread and not by the other one.
#[test]
fn smol_takes_events_itself_again_after_a_pause() {
    const PAUSES: usize = 20;
    let (t, w) = (Turns::default(), Arc::new(Wakers::default()));
    on_smol(&t, async {
        use futures_lite::AsyncReadExt;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let peer = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        peer.set_nodelay(true).unwrap();
        let (peer, mut s) = (Rc::new(peer), smol::net::TcpStream::try_from(l.accept().unwrap().0).unwrap());
        for _ in 0..PAUSES {
            std::thread::sleep(Duration::from_millis(30));
            let (mut left, peer) = (40_000, peer.clone());
            t.expect(move || { left -= 1; if left == 0 { (&*peer).write_all(&[7]).unwrap(); } left == 0 });
            w.watch(s.read_exact(&mut [0])).await.unwrap();
        }
    });
    let from = w.from.lock().unwrap();
    let other = from.iter().filter(|n| *n == "async-io").count();
    println!("smol after a pause: {} wakes, {other} from the async-io thread", from.len());
    // A machine that stops this thread once more can spoil single samples.
    assert!(from.len() >= PAUSES && other <= PAUSES / 4, "after a pause of 30 ms: {} wakes, {other} from the async-io thread", from.len());
}

#[test]
fn compio_takes_a_ready_socket_within_a_few_turns() { compio_socket(Way::Turn, "compio socket"); }
#[test]
fn compio_op_takes_a_ready_socket_within_a_few_turns() { compio_socket(Way::Op, "compio op socket"); }
fn compio_socket(way: Way, what: &str) {
    let t = Turns::default();
    let u = t.clone();
    on_compio(way, &t, async move {
        use compio::io::AsyncReadExt;
        let l = compio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let peer = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        peer.set_nodelay(true).unwrap();
        let (peer, (mut s, _)) = (Rc::new(peer), l.accept().await.unwrap());
        for i in 0..SAMPLES {
            write_later(&u, &peer, i);
            s.read_exact(vec![0u8]).await.0.unwrap();
            u.taken();
        }
    });
    t.check(what);
}

#[test]
fn smol_fires_a_due_timer_within_a_few_turns() {
    let t = Turns::default();
    on_smol(&t, async {
        for i in 0..SAMPLES {
            let due = Instant::now() + wait_of(i);
            t.expect(move || Instant::now() >= due);
            smol::Timer::at(due).await;
            t.taken();
        }
    });
    t.check("smol timer");
}

#[test]
fn compio_fires_a_due_timer_within_a_few_turns() { compio_timer(Way::Turn, "compio timer"); }
#[test]
fn compio_op_fires_a_due_timer_within_a_few_turns() { compio_timer(Way::Op, "compio op timer"); }
fn compio_timer(way: Way, what: &str) {
    let t = Turns::default();
    let u = t.clone();
    on_compio(way, &t, async move {
        for i in 0..SAMPLES {
            let due = Instant::now() + wait_of(i);
            u.expect(move || Instant::now() >= due);
            compio::time::sleep_until(due).await;
            u.taken();
        }
    });
    t.check(what);
}

/// Passes wakes on, and notes the names of the threads that they come from.
#[derive(Default)]
struct Wakers { from: std::sync::Mutex<Vec<String>>, to: std::sync::Mutex<Option<std::task::Waker>> }
impl std::task::Wake for Wakers {
    fn wake(self: Arc<Self>) {
        self.from.lock().unwrap().push(std::thread::current().name().unwrap_or("no name").to_string());
        let to = self.to.lock().unwrap().clone();
        if let Some(w) = to { w.wake(); }
    }
}
impl Wakers {
    async fn watch<T>(self: &Arc<Self>, f: impl std::future::Future<Output = T>) -> T {
        let (mut f, w) = (std::pin::pin!(f), std::task::Waker::from(self.clone()));
        std::future::poll_fn(|cx| {
            *self.to.lock().unwrap() = Some(cx.waker().clone());
            f.as_mut().poll(&mut std::task::Context::from_waker(&w))
        }).await
    }
    /// Every sample waited, so each had at least one wake.
    fn check(&self, what: &str) {
        let from = self.from.lock().unwrap();
        let others: Vec<_> = from.iter().filter(|n| *n != "async-io").collect();
        println!("{what}: {} wakes, {} not from the async-io thread", from.len(), others.len());
        assert!(from.len() as u64 >= SAMPLES && others.is_empty(), "{what}: {} wakes, not from the async-io thread: {others:?}", from.len());
    }
}

#[test]
fn smol_helper_brings_every_socket_event() {
    let (t, w) = (Turns::default(), Arc::new(Wakers::default()));
    on_smol_helper(&t, async {
        use futures_lite::AsyncReadExt;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let peer = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        peer.set_nodelay(true).unwrap();
        let (peer, mut s) = (Rc::new(peer), smol::net::TcpStream::try_from(l.accept().unwrap().0).unwrap());
        for i in 0..SAMPLES {
            write_later(&t, &peer, i);
            w.watch(s.read_exact(&mut [0])).await.unwrap();
        }
    });
    w.check("smol helper socket");
}

#[test]
fn smol_helper_brings_every_timer() {
    let w = Arc::new(Wakers::default());
    on_smol_helper(&Turns::default(), async {
        for i in 0..SAMPLES {
            let due = Instant::now() + wait_of(i);
            w.watch(smol::Timer::at(due)).await;
            assert!(Instant::now() >= due, "too early");
        }
    });
    w.check("smol helper timer");
}

/// A thread that wakes `event` a while after each request, and counts the wakes that are done.
struct Waker { event: Arc<event_listener::Event>, done: Arc<AtomicU64>, ask: std::sync::mpsc::Sender<Duration> }
impl Waker {
    fn new() -> Self {
        let (event, done) = (Arc::new(event_listener::Event::new()), Arc::new(AtomicU64::new(0)));
        let ((ask, asked), e, d) = (std::sync::mpsc::channel(), event.clone(), done.clone());
        std::thread::spawn(move || for wait in asked { std::thread::sleep(wait); e.notify(1); d.fetch_add(1, SeqCst); });
        Waker { event, done, ask }
    }
    async fn sample(&self, turns: &Turns, i: u64) {
        let (woken, done) = (self.event.listen(), self.done.clone());
        turns.expect(move || done.load(SeqCst) > i);
        self.ask.send(wait_of(i)).unwrap();
        woken.await;
        turns.taken();
    }
}

#[test]
fn smol_takes_a_wake_from_another_thread_within_a_few_turns() {
    let (t, w) = (Turns::default(), Waker::new());
    on_smol(&t, async { for i in 0..SAMPLES { w.sample(&t, i).await; } });
    t.check("smol wake");
}
/// Such a wake goes straight to the task, the reactor has no part in it.
#[test]
fn smol_helper_takes_a_wake_from_another_thread_within_a_few_turns() {
    let (t, w) = (Turns::default(), Waker::new());
    on_smol_helper(&t, async { for i in 0..SAMPLES { w.sample(&t, i).await; } });
    t.check("smol helper wake");
}

/// compio's own loop takes such a wake between any two tasks, so this one is good with the always-ready task too.
#[test]
fn compio_takes_a_wake_from_another_thread_within_a_few_turns() { compio_wake(Way::Turn, "compio wake"); }
#[test]
fn compio_op_takes_a_wake_from_another_thread_within_a_few_turns() { compio_wake(Way::Op, "compio op wake"); }
fn compio_wake(way: Way, what: &str) {
    let (t, w) = (Turns::default(), Waker::new());
    let u = t.clone();
    on_compio(way, &t, async move { for i in 0..SAMPLES { w.sample(&u, i).await; } });
    t.check(what);
}

/// Sets its flag when it is dropped.
struct Dropped(Arc<AtomicBool>);
impl Drop for Dropped { fn drop(&mut self) { self.0.store(true, SeqCst); } }

/// One task never ends and is always ready, one never ends and always waits: neither may hold back the others or the end.
#[test]
fn smol_runs_spawned_tasks_and_ends_cleanly() { smol_ends(false); }
#[test]
fn smol_helper_runs_spawned_tasks_and_ends_cleanly() { smol_ends(true); }
fn smol_ends(helper: bool) {
    let (ends, flags) = (Turns::default(), [(); 2].map(|()| Arc::new(AtomicBool::new(false))));
    let ex = smol::LocalExecutor::new();
    let [busy, idle] = flags.clone().map(Dropped);
    let e = &ex;
    let t = ends.clone();
    let body = async {
        e.spawn(async move { let _held = busy; loop { futures_lite::future::yield_now().await } }).detach();
        e.spawn(async move { let _held = idle; std::future::pending::<()>().await }).detach();
        let tasks: Vec<_> = (0..1000u64).map(|i| e.spawn(async move {
            futures_lite::future::yield_now().await;
            if i % 100 == 0 { smol::Timer::after(Duration::from_millis(1)).await; }
            i
        })).collect();
        let mut sum = 0;
        for t in tasks { sum += t.await; }
        sum
    };
    let sum = alone(|| if helper { awake::smol_helper(&ex, body, move || t.turn()) } else { awake::smol(&ex, body, move || t.turn()) });
    assert_eq!(sum, 499_500);
    drop(ex);
    assert!(flags.iter().all(|f| f.load(SeqCst)), "a task outlived its executor");
}

#[test]
fn compio_runs_spawned_tasks_and_ends_cleanly() { compio_ends(Way::Turn); }
#[test]
fn compio_op_runs_spawned_tasks_and_ends_cleanly() { compio_ends(Way::Op); }
fn compio_ends(way: Way) {
    let flags = [(); 2].map(|()| Arc::new(AtomicBool::new(false)));
    let [busy, idle] = flags.clone().map(Dropped);
    let turns = Turns::default();
    let sum = on_compio(way, &turns, async move {
        compio::runtime::spawn(async move { let _held = busy; loop { futures_lite::future::yield_now().await } }).detach();
        compio::runtime::spawn(async move { let _held = idle; std::future::pending::<()>().await }).detach();
        let tasks: Vec<_> = (0..1000u64).map(|i| compio::runtime::spawn(async move {
            futures_lite::future::yield_now().await;
            if i % 100 == 0 { compio::time::sleep(Duration::from_millis(1)).await; }
            i
        })).collect();
        let mut sum = 0;
        for t in tasks { sum += t.await.unwrap(); }
        sum
    });
    assert_eq!(sum, 499_500);
    assert!(flags.iter().all(|f| f.load(SeqCst)), "a task outlived its runtime");
    // Whoever counts the turns holds a second one: with `"op"` that is the task that keeps the thread awake.
    assert_eq!(Rc::strong_count(&turns.0), 1, "what kept the thread awake outlived its runtime");
}

/// A panic of the body reaches the caller, as it does with the runtime's own `block_on`.
#[test]
fn a_panic_in_the_body_reaches_the_caller() {
    let said = |r: std::thread::Result<()>| r.unwrap_err().downcast_ref::<&str>().map(|s| s.to_string());
    let all: [fn(); 4] = [
        || on_smol(&Turns::default(), async { panic!("from the body") }),
        || on_smol_helper(&Turns::default(), async { panic!("from the body") }),
        || on_compio(Way::Turn, &Turns::default(), async { panic!("from the body") }),
        || on_compio(Way::Op, &Turns::default(), async { panic!("from the body") }),
    ];
    for run in all {
        assert_eq!(said(std::panic::catch_unwind(run)).as_deref(), Some("from the body"));
    }
}
