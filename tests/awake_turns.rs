//! `awake: "turn"` on smol and compio: how many turns of the loop pass between an event being ready and the task having it.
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
fn on_compio<T: 'static>(turns: &Turns, body: impl std::future::Future<Output = T> + 'static) -> T {
    // The interval of the measured trials.
    let (rt, t) = (compio::runtime::RuntimeBuilder::new().event_interval(256).build().unwrap(), turns.clone());
    awake::compio(&rt, body, move || t.turn())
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

#[test]
fn compio_takes_a_ready_socket_within_a_few_turns() {
    let t = Turns::default();
    let u = t.clone();
    on_compio(&t, async move {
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
    t.check("compio socket");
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
fn compio_fires_a_due_timer_within_a_few_turns() {
    let t = Turns::default();
    let u = t.clone();
    on_compio(&t, async move {
        for i in 0..SAMPLES {
            let due = Instant::now() + wait_of(i);
            u.expect(move || Instant::now() >= due);
            compio::time::sleep_until(due).await;
            u.taken();
        }
    });
    t.check("compio timer");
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

/// compio's own loop takes such a wake between any two tasks, so this one is good with the always-ready task too.
#[test]
fn compio_takes_a_wake_from_another_thread_within_a_few_turns() {
    let (t, w) = (Turns::default(), Waker::new());
    let u = t.clone();
    on_compio(&t, async move { for i in 0..SAMPLES { w.sample(&u, i).await; } });
    t.check("compio wake");
}

/// Sets its flag when it is dropped.
struct Dropped(Arc<AtomicBool>);
impl Drop for Dropped { fn drop(&mut self) { self.0.store(true, SeqCst); } }

/// One task never ends and is always ready, one never ends and always waits: neither may hold back the others or the end.
#[test]
fn smol_runs_spawned_tasks_and_ends_cleanly() {
    let (ends, flags) = (Turns::default(), [(); 2].map(|()| Arc::new(AtomicBool::new(false))));
    let ex = smol::LocalExecutor::new();
    let [busy, idle] = flags.clone().map(Dropped);
    let e = &ex;
    let t = ends.clone();
    let sum = alone(|| awake::smol(&ex, async {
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
    }, move || t.turn()));
    assert_eq!(sum, 499_500);
    drop(ex);
    assert!(flags.iter().all(|f| f.load(SeqCst)), "a task outlived its executor");
}

#[test]
fn compio_runs_spawned_tasks_and_ends_cleanly() {
    let flags = [(); 2].map(|()| Arc::new(AtomicBool::new(false)));
    let [busy, idle] = flags.clone().map(Dropped);
    let sum = on_compio(&Turns::default(), async move {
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
}

/// A panic of the body reaches the caller, as it does with the runtime's own `block_on`.
#[test]
fn a_panic_in_the_body_reaches_the_caller() {
    let said = |r: std::thread::Result<()>| r.unwrap_err().downcast_ref::<&str>().map(|s| s.to_string());
    let both: [fn(); 2] = [|| on_smol(&Turns::default(), async { panic!("from the body") }), || on_compio(&Turns::default(), async { panic!("from the body") })];
    for run in both {
        assert_eq!(said(std::panic::catch_unwind(run)).as_deref(), Some("from the body"));
    }
}
