//! `awake` = `"op"` on monoio, against the two things it must not be: the sleeping monoio, and a task that only wakes itself.
//! Awake means three things here. (a) The thread uses a core while nothing happens. (b) It does not block in the kernel.
//! (c) A socket, a timer and a wake from another thread each reach their task within a few turns of the loop.
//! The sleeping monoio fails (a) and (b). The self-waking task fails (c): monoio puts a task that wakes itself while it runs at the
//! front of its queue, so no other task runs. It also never parks then, and only a park fires timers and takes wakes from other threads.
#![cfg(target_os = "linux")]
use async_runtime_latency::awake;
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SAMPLES: u64 = 200;
/// The turn that sees the event, the trip that takes it, and one to spare.
const FEW: u64 = 3;
/// The self-waking task stops after this many turns with an event that is ready and not taken, or the event would never come.
const GIVE_UP: u64 = 1000;

type Due = Box<dyn FnMut() -> bool>;
#[derive(Clone, Default)]
struct Turns(Rc<Inner>);
#[derive(Default)]
struct Inner { now: Cell<u64>, due: RefCell<Option<Due>>, ready: Cell<Option<u64>>, late: RefCell<Vec<u64>>, over: Cell<bool> }
impl Turns {
    fn turn(&self) {
        self.0.now.set(self.0.now.get() + 1);
        let mut due = self.0.due.borrow_mut();
        if due.as_mut().is_some_and(|d| d()) { *due = None; self.0.ready.set(Some(self.0.now.get())); }
    }
    /// `due` is asked on every turn and says when the event is ready. It may also be what makes it ready.
    fn expect(&self, due: impl FnMut() -> bool + 'static) { *self.0.due.borrow_mut() = Some(Box::new(due)); }
    /// Turns that passed since the event of this sample was ready.
    fn waiting(&self) -> u64 { self.0.ready.get().map_or(0, |r| self.0.now.get() - r) }
    fn taken(&self) {
        self.0.due.borrow_mut().take();
        let late = self.waiting();
        self.0.ready.set(None);
        self.0.late.borrow_mut().push(late);
    }
    /// Nine in ten: a machine that stops a thread between two steps can spoil single samples.
    fn p90(&self, what: &str) -> u64 {
        let mut l = self.0.late.take();
        l.sort_unstable();
        assert_eq!(l.len() as u64, SAMPLES, "{what}");
        println!("{what}: turns until taken: median {}, p90 {}, max {}", l[l.len() / 2], l[l.len() * 9 / 10], l[l.len() - 1]);
        l[l.len() * 9 / 10]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way { Asleep, Spinner, Op }

type Rt = monoio::Runtime<monoio::time::TimeDriver<monoio::IoUringDriver>>;
fn runtime() -> Rt { monoio::RuntimeBuilder::<monoio::IoUringDriver>::new().enable_timer().build().unwrap() }

fn on_monoio<T>(way: Way, turns: &Turns, body: impl Future<Output = T>) -> T {
    let (mut rt, t) = (runtime(), turns.clone());
    match way {
        Way::Asleep => rt.block_on(body),
        Way::Op => awake::monoio_op(&mut rt, body, move || t.turn()),
        Way::Spinner => rt.block_on(async move {
            let u = t.clone();
            let spinner = monoio::spawn(async move {
                while !u.0.over.get() {
                    u.turn();
                    if u.waiting() < GIVE_UP { async_runtime_latency::w2::yield_once().await; }
                    else { monoio::time::sleep(Duration::from_millis(1)).await; }
                }
            });
            let v = body.await;
            t.0.over.set(true);
            spinner.await;
            v
        }),
    }
}
fn wait_of(sample: u64) -> Duration { Duration::from_micros(200 + sample * 7) }

fn socket(way: Way) -> u64 {
    let t = Turns::default();
    on_monoio(way, &t, async {
        use monoio::io::AsyncReadRentExt;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let peer = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        peer.set_nodelay(true).unwrap();
        let (peer, mut s) = (Rc::new(peer), monoio::net::TcpStream::from_std(l.accept().unwrap().0).unwrap());
        for i in 0..SAMPLES {
            let (mut left, peer) = (5 + i * 37 % 300, peer.clone());
            t.expect(move || { left -= 1; if left == 0 { (&*peer).write_all(&[7]).unwrap(); } left == 0 });
            s.read_exact(vec![0u8]).await.0.unwrap();
            t.taken();
        }
    });
    t.p90(&format!("{way:?} socket"))
}

/// monoio's own timer counts whole milliseconds and rounds up. The earliest tick it can fire on is not visible from outside, so the
/// event here is a timerfd, which the measured trial uses too, and `builtin_timer` below asks about monoio's own timer.
fn timerfd(way: Way) -> u64 {
    use async_runtime_latency::w2::timerfd_arm_deadline;
    use std::os::fd::{AsRawFd, FromRawFd};
    let t = Turns::default();
    on_monoio(way, &t, async {
        // Not nonblocking: on such a descriptor io_uring fails a read that is too early, and does not wait.
        // SAFETY: no pointers; the descriptor is new, and nothing else owns it.
        let f = unsafe {
            let fd = libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_CLOEXEC);
            assert!(fd >= 0, "timerfd_create: {}", std::io::Error::last_os_error());
            monoio::fs::File::from_std(std::fs::File::from_raw_fd(fd)).unwrap()
        };
        for i in 0..SAMPLES {
            let due = Instant::now() + wait_of(i);
            timerfd_arm_deadline(f.as_raw_fd(), due).unwrap();
            t.expect(move || Instant::now() >= due);
            f.read_at(vec![0u8; 8], 0).await.0.unwrap();
            t.taken();
        }
    });
    t.p90(&format!("{way:?} timerfd"))
}

/// A sleep of `d` ends at the latest on the first whole millisecond of the runtime's clock after the deadline, so within 1 ms.
fn builtin_timer(way: Way) -> u64 {
    let t = Turns::default();
    on_monoio(way, &t, async {
        for i in 0..SAMPLES {
            let due = Instant::now() + wait_of(i);
            t.expect(move || Instant::now() >= due + Duration::from_millis(1));
            monoio::time::sleep_until(due.into()).await;
            assert!(Instant::now() >= due, "too early");
            t.taken();
        }
    });
    t.p90(&format!("{way:?} timer"))
}

fn wake(way: Way) -> u64 {
    let (event, done) = (Arc::new(event_listener::Event::new()), Arc::new(AtomicU64::new(0)));
    let ((ask, asked), e, d) = (std::sync::mpsc::channel(), event.clone(), done.clone());
    let waker = std::thread::spawn(move || for wait in asked { std::thread::sleep(wait); e.notify(1); d.fetch_add(1, SeqCst); });
    let t = Turns::default();
    on_monoio(way, &t, async {
        for i in 0..SAMPLES {
            let (woken, done) = (event.listen(), done.clone());
            t.expect(move || done.load(SeqCst) > i);
            ask.send(wait_of(i)).unwrap();
            woken.await;
            t.taken();
        }
    });
    drop(ask);
    waker.join().unwrap();
    t.p90(&format!("{way:?} wake"))
}

#[test]
fn op_takes_a_ready_socket_within_a_few_turns() { assert!(socket(Way::Op) <= FEW); }
#[test]
fn op_takes_a_due_timerfd_within_a_few_turns() { assert!(timerfd(Way::Op) <= FEW); }
#[test]
fn op_fires_a_due_timer_within_a_few_turns() { assert!(builtin_timer(Way::Op) <= FEW); }
#[test]
fn op_takes_a_wake_from_another_thread_within_a_few_turns() { assert!(wake(Way::Op) <= FEW); }

/// The same questions put to the task that only wakes itself: it holds every event until it stops.
#[test]
fn a_self_waking_task_holds_back_every_event() {
    assert!(socket(Way::Spinner) >= GIVE_UP);
    assert!(timerfd(Way::Spinner) >= GIVE_UP);
    assert!(builtin_timer(Way::Spinner) >= GIVE_UP);
    assert!(wake(Way::Spinner) >= GIVE_UP);
}

/// Over 300 ms in which nothing happens: the share of the time in which the thread neither ran nor waited for a core, and how often
/// it went to sleep by itself. A busy machine adds waiting for a core and no sleep.
fn idle(way: Way) -> (f64, u64) {
    let ran_or_waited = || {
        let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
        s.split_whitespace().take(2).map(|n| n.parse::<u64>().unwrap()).sum::<u64>()
    };
    let got = on_monoio(way, &Turns::default(), async {
        let (busy, sleeps, start) = (ran_or_waited(), async_runtime_latency::thread_vcsw(), Instant::now());
        monoio::time::sleep(Duration::from_millis(300)).await;
        let (wall, busy) = (start.elapsed().as_nanos() as f64, (ran_or_waited() - busy) as f64);
        (1.0 - busy / wall, async_runtime_latency::thread_vcsw() - sleeps)
    });
    println!("{way:?} idle: asleep {:.1}% of the time, {} sleeps", got.0 * 100.0, got.1);
    got
}

#[test]
fn op_keeps_the_thread_on_its_core_while_nothing_happens() {
    let (asleep, sleeps) = idle(Way::Op);
    assert!(asleep < 0.5 && sleeps < 10,"asleep {asleep}, {sleeps} sleeps");
    let (asleep, sleeps) = idle(Way::Asleep);
    assert!(asleep > 0.5 && sleeps >= 1, "the plain runtime should sleep: asleep {asleep}, {sleeps} sleeps");
}

/// Spawned tasks run beside it, one that is always ready and one that never is, and what keeps the thread awake ends with the body.
#[test]
fn op_runs_spawned_tasks_and_ends_cleanly() {
    let turns = Turns::default();
    let sum = on_monoio(Way::Op, &turns, async {
        drop(monoio::spawn(std::future::pending::<()>()));
        let tasks: Vec<_> = (0..1000u64).map(|i| monoio::spawn(async move {
            async_runtime_latency::w2::yield_once().await;
            if i % 100 == 0 { monoio::time::sleep(Duration::from_millis(1)).await; }
            i
        })).collect();
        let mut sum = 0;
        for t in tasks { sum += t.await; }
        sum
    });
    assert_eq!(sum, 499_500);
    assert_eq!(Rc::strong_count(&turns.0), 1, "what kept the thread awake outlived its runtime");
}

#[test]
fn a_panic_in_the_body_reaches_the_caller() {
    let r = std::panic::catch_unwind(|| on_monoio(Way::Op, &Turns::default(), async { panic!("from the body") }));
    assert_eq!(r.unwrap_err().downcast_ref::<&str>(), Some(&"from the body"));
}
