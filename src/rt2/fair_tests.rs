//! How long the loop may go without looking at the sockets, counted in task polls and timer wakes, so that a slow
//! machine cannot change the answer.

use super::{
    channel, join, join_all, select, sleep, sleep_until, spawn, timeout, with_local_if_present, yield_now, Config, Either, Elapsed, Idle, Runtime, TcpListener,
    TcpStream, POLLS_PER_TURN,
};
use std::cell::{Cell, RefCell};
use std::future::{poll_fn, Future};
use std::pin::{pin, Pin};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct Gauge {
    looks: u64,
    since: usize,
    longest: usize,
    total: usize,
    at: Instant,
    longest_time: Duration,
}

thread_local! {
    /// Looks seen, calls since the last of them, most calls between two.
    static CALLS: Cell<(u64, usize, usize)> = const { Cell::new((0, 0, 0)) };
    static GAUGE: Cell<Option<Gauge>> = const { Cell::new(None) };
}

fn total() -> usize {
    GAUGE.get().map_or(0, |g| g.total)
}

/// One unit of work was done.
fn tick() {
    let Some(looks) = with_local_if_present(|l| l.io.looks.get()) else { return };
    let now = Instant::now();
    let mut g = GAUGE.get().unwrap_or(Gauge { looks, since: 0, longest: 0, total: 0, at: now, longest_time: Duration::ZERO });
    if g.looks != looks {
        (g.looks, g.since, g.at) = (looks, 0, now);
    }
    g.since += 1;
    g.total += 1;
    g.longest = g.longest.max(g.since);
    g.longest_time = g.longest_time.max(now - g.at);
    GAUGE.set(Some(g));
}

/// One socket call was made, or one child ran inside a poll. It costs more than a poll, so there is a limit for calls too.
fn calls() {
    CALLS.with(|c| {
        let Some(looks) = with_local_if_present(|l| l.io.looks.get()) else { return };
        let (seen, n, longest) = c.get();
        let n = if seen == looks { n + 1 } else { 1 };
        c.set((looks, n, longest.max(n)));
    });
}

/// Counts the polls of the future in it.
struct Counted<F>(Pin<Box<F>>);
impl<F: Future> Future for Counted<F> {
    type Output = F::Output;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        tick();
        self.0.as_mut().poll(cx)
    }
}

fn busy<F: Future<Output = ()> + 'static>(f: F) {
    drop(spawn(Counted(Box::pin(f))));
}

async fn pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = spawn(async move { listener.accept().await.unwrap().0 });
    let client = TcpStream::connect(addr).await.unwrap();
    (client, server.await)
}

const UNITS: usize = 20_000;

async fn load(kind: &str, stop: &Arc<AtomicBool>) {
    let all = kind == "all of them";
    if all || kind == "very short sleeps" {
        for _ in 0..4 {
            busy(async {
                while total() < UNITS {
                    sleep(Duration::from_nanos(50)).await;
                }
            });
        }
    }
    if all || kind == "sleeps that are over at once" {
        busy(async {
            while total() < UNITS {
                sleep(Duration::ZERO).await;
            }
        });
    }
    if all || kind == "children awaited at once" {
        busy(async {
            // Each child runs inside this poll, and counts like a call.
            while total() < UNITS {
                spawn(async { calls() }).await;
            }
        });
    }
    if all || kind == "many ready tasks" {
        for _ in 0..300 {
            busy(async {
                while total() < UNITS {
                    yield_now().await;
                }
            });
        }
    }
    for _ in 0..if all || kind == "a busy connection" { 1 } else if kind == "40 busy connections" { 40 } else { 0 } {
        let (mut out, mut input) = pair().await;
        out.set_nodelay(true).unwrap(); // or it waits for acknowledgements most of the time
        out.write_all(&[1; 4096]).await.unwrap();
        busy(async move {
            let mut b = [0u8; 16];
            // One poll is up to 128 calls, so fewer of them are enough.
            while total() < UNITS / 10 {
                // Never waits: what is read goes straight back in.
                input.read_exact(&mut b).await.unwrap();
                calls();
                out.write_all(&b).await.unwrap();
                calls();
            }
        });
    }
    if all || kind == "reads from the buffer" {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut far = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (mut near, _) = l.accept().await.unwrap();
        // Ends when the reader drops its stream.
        std::thread::spawn(move || while std::io::Write::write_all(&mut far, &[1; 4096]).is_ok() {});
        busy(async move {
            let mut read = 0_usize;
            while total() < UNITS / 10 {
                near.read_exact(&mut [0]).await.unwrap();
                read += 1;
                // Four of them count as one call.
                if read % 4 == 0 {
                    calls();
                }
            }
        });
    }
    if all || kind == "wakes from another thread" {
        let slot: Arc<Mutex<Option<Waker>>> = Arc::default();
        let (theirs, stop) = (slot.clone(), stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                let w = theirs.lock().unwrap().clone();
                if let Some(w) = w {
                    w.wake();
                }
            }
        });
        busy(std::future::poll_fn(move |cx| {
            *slot.lock().unwrap() = Some(cx.waker().clone());
            if total() < UNITS { Poll::Pending } else { Poll::Ready(()) }
        }));
    }
}

fn modes() -> [(&'static str, Config); 4] {
    [
        ("spin, direct", Config { direct_sockets: 1024, ..Config::default() }),
        ("spin, epoll", Config { direct_sockets: 0, ..Config::default() }),
        ("park", Config { idle: Idle::Park, ..Config::default() }),
        ("prewake", Config { idle: Idle::Prewake, ..Config::default() }),
    ]
}

fn longest_gap(cfg: Config, what: String, body: impl AsyncFnOnce() + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel();
    let name = what.clone();
    std::thread::spawn(move || {
        Runtime::with_config(cfg).block_on(async {
            // Somebody has to wait for a socket, or there is nothing to look at.
            let (client, mut server) = pair().await;
            drop(spawn(async move { server.read(&mut [0u8; 1]).await }));
            yield_now().await;
            GAUGE.set(None);
            body().await;
            drop(client);
        });
        let g = GAUGE.get().expect("the load ran");
        println!("{what}: {} units of work and {:?} at most between two looks, {} units, {} calls at most", g.longest, g.longest_time, g.total, CALLS.get().2);
        tx.send((g.longest, CALLS.get().2)).unwrap();
    });
    let (longest, calls) = rx.recv_timeout(Duration::from_secs(60)).unwrap_or_else(|_| panic!("{name}: the loop does not come round"));
    assert!(longest <= 2 * POLLS_PER_TURN, "{name}: {longest} units of work without a look at the sockets");
    // 128 units of four calls, and the last poll of the trip and the main future with a full share each.
    assert!(calls <= 4 * 2 * POLLS_PER_TURN + 2 * 128, "{name}: {calls} calls or children without a look at the sockets");
}

#[test]
#[cfg_attr(miri, ignore)] // sockets
fn no_load_keeps_the_loop_from_its_sockets() {
    for (mode, cfg) in modes() {
        for kind in ["very short sleeps", "sleeps that are over at once", "children awaited at once", "many ready tasks", "a busy connection", "40 busy connections", "reads from the buffer", "wakes from another thread", "all of them"] {
            longest_gap(cfg.clone(), format!("{mode}, {kind}"), async move || {
                let stop = Arc::new(AtomicBool::new(false));
                load(kind, &stop).await;
                while total() < if kind.contains("busy connection") || kind == "reads from the buffer" { UNITS / 10 } else { UNITS } {
                    sleep(Duration::from_micros(200)).await;
                }
                stop.store(true, Ordering::SeqCst);
            });
        }
    }
}

struct TickWake;
impl Wake for TickWake {
    fn wake(self: Arc<Self>) {
        tick();
    }
}

#[test]
#[cfg_attr(miri, ignore)] // sockets
fn many_timers_due_at_once_do_not_keep_the_loop_from_its_sockets() {
    for (mode, cfg) in modes() {
        longest_gap(cfg, format!("{mode}, 5000 timers"), async || {
            let due = Instant::now() + Duration::from_millis(100);
            let w = Waker::from(Arc::new(TickWake));
            let mut sleeps: Vec<_> = (0..5000).map(|_| Box::pin(sleep_until(due))).collect();
            for s in &mut sleeps {
                assert!(s.as_mut().poll(&mut Context::from_waker(&w)).is_pending(), "5000 inserts took 100 ms");
            }
            while total() < 5000 {
                sleep(Duration::from_millis(1)).await;
            }
        });
    }
}

/// An event for urgent data costs a call or two that find nothing. It does not leave the reader trying again and again.
#[test]
#[cfg(target_os = "linux")] // epoll
#[cfg_attr(miri, ignore)] // sockets
fn urgent_data_with_nothing_behind_it_does_not_keep_the_reader_busy() {
    const BYTES: u64 = 20;
    for idle in [Idle::NeverPark, Idle::Park] {
        Runtime::with_config(Config { idle, direct_sockets: 0, ..Config::default() }).block_on(async {
            let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let far = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
            let (mut near, _) = l.accept().await.unwrap();
            // Linux may hand out an urgent byte as an ordinary one when the next one is here before it was passed.
            let reader = spawn(async move { while near.read(&mut [0; 64]).await.unwrap() > 0 {} });
            yield_now().await;
            let calls = || with_local_if_present(|l| l.io.kernel_calls.get()).unwrap();
            let before = calls();
            for _ in 0..BYTES {
                // SAFETY: sends one byte from a live buffer on a live socket.
                let sent = unsafe { libc::send(std::os::fd::AsRawFd::as_raw_fd(&far), b"!".as_ptr().cast(), 1, libc::MSG_OOB) };
                assert_eq!(sent, 1);
                sleep(Duration::from_millis(2)).await;
            }
            let made = calls() - before;
            println!("{idle:?}: {made} calls for {BYTES} urgent bytes");
            assert!((1..=4 * BYTES).contains(&made), "{idle:?}: {made} calls for {BYTES} urgent bytes");
            drop(far);
            reader.await;
        });
    }
}

/// Eight messages that wait together are taken with one call, and the short read shows that the socket is empty: the
/// ninth read asks nothing. Without reading ahead every message costs a call, and so does finding out that it was the last.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn reading_ahead_takes_all_that_waits_with_one_call() {
    for (read_ahead, want) in [(true, 1), (false, 9)] {
        let rt = Runtime::with_config(Config { idle: Idle::Park, read_ahead, ..Config::default() });
        rt.block_on(async {
            let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let mut far = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
            let (mut near, _) = l.accept().await.unwrap();
            std::io::Write::write_all(&mut far, &[7; 8 * 64]).unwrap();
            sleep(Duration::from_millis(50)).await;
            let calls = || with_local_if_present(|l| l.io.kernel_calls.get()).unwrap();
            let before = calls();
            let mut b = [0; 64];
            for left in (0..8).rev() {
                near.read_exact(&mut b).await.unwrap();
                assert_eq!(near.buffered(), if read_ahead { left * 64 } else { 0 });
            }
            let ninth = std::future::poll_fn(|cx| Poll::Ready(near.poll_read(cx, &mut b).is_pending())).await;
            assert!(ninth, "nothing is left");
            assert_eq!(calls() - before, want, "read_ahead {read_ahead}");
        });
    }
}

/// A task sends a message, gives way and sends the next. The main future waits for them and must not find a pile.
#[test]
fn a_task_that_yields_after_each_message_does_not_pile_them_up_for_the_main_future() {
    const MESSAGES: usize = 200;
    let deepest = Runtime::new().block_on(async {
        let (tx, mut rx) = channel::<usize>(MESSAGES);
        let sent = Rc::new(Cell::new(0));
        let count = sent.clone();
        drop(spawn(async move {
            for i in 0..MESSAGES {
                assert!(tx.try_send(i).is_ok());
                count.set(i + 1);
                yield_now().await;
            }
        }));
        let mut deepest = 0;
        for i in 0..MESSAGES {
            assert_eq!(rx.recv().await, Some(i));
            deepest = deepest.max(sent.get() - i);
        }
        deepest
    });
    assert!(deepest <= 2, "{deepest} messages were waiting when the main future ran");
}

/// Tasks that wake themselves run once each between two polls of a main future that does the same, and
/// `POLLS_PER_TURN` is still the most.
#[test]
fn the_main_future_has_its_turn_after_one_poll_of_each_ready_task() {
    for tasks in [1, 2, 7, 63, 64, 65, 200] {
        let between = Runtime::new().block_on(async {
            let polls = Rc::new(Cell::new(0));
            let stop = Rc::new(Cell::new(false));
            for _ in 0..tasks {
                let (polls, stop) = (polls.clone(), stop.clone());
                drop(spawn(async move {
                    while !stop.get() {
                        polls.set(polls.get() + 1);
                        yield_now().await;
                    }
                }));
            }
            let mut between = Vec::new();
            for _ in 0..20 {
                let before = polls.get();
                yield_now().await;
                between.push(polls.get() - before);
            }
            stop.set(true);
            between
        });
        assert_eq!(between, [tasks.min(POLLS_PER_TURN); 20], "{tasks} tasks: polls of them between two of the main future");
    }
}

/// Two tasks that hand one message to and fro for ever, so each of them is only ever woken by the other. `polled` runs in
/// every poll that takes a message, which is every poll.
fn hand_to_and_fro(polled: impl Fn() + Clone + 'static) {
    let ((to_a, at_a), (to_b, at_b)) = (channel(1), channel(1));
    assert!(to_a.try_send(()).is_ok());
    for (mut at, to) in [(at_a, to_b), (at_b, to_a)] {
        let polled = polled.clone();
        drop(spawn(async move {
            while at.recv().await.is_some() {
                polled();
                assert!(to.try_send(()).is_ok());
            }
        }));
    }
}

/// A task that another one wakes runs in the same trip, so two that wake each other fill the trip beside a main future
/// that is always ready.
#[test]
fn tasks_that_wake_each_other_run_on_beside_a_ready_main_future() {
    let between = Runtime::new().block_on(async {
        let polls = Rc::new(Cell::new(0));
        let count = polls.clone();
        hand_to_and_fro(move || count.set(count.get() + 1));
        let mut between = Vec::new();
        for _ in 0..20 {
            let before = polls.get();
            yield_now().await;
            between.push(polls.get() - before);
        }
        between
    });
    assert_eq!(between, [POLLS_PER_TURN; 20], "polls of the two tasks between two of the main future");
}

/// The main future takes 512 messages in each of its polls. What one task sends to another meanwhile does not wait for them.
#[test]
fn a_message_to_a_waiting_task_arrives_before_the_main_future_reads_on() {
    let waited = Runtime::new().block_on(async {
        let ((go, mut started), (send, mut arrives)) = (channel(1), channel(1));
        let (read, waited) = (Rc::new(Cell::new(0_usize)), Rc::new(RefCell::new(Vec::new())));
        let at_send = read.clone();
        drop(spawn(async move {
            while started.recv().await.is_some() {
                assert!(send.try_send(at_send.get()).is_ok());
            }
        }));
        let (at_arrival, seen) = (read.clone(), waited.clone());
        drop(spawn(async move {
            while let Some(sent) = arrives.recv().await {
                seen.borrow_mut().push(at_arrival.get() - sent);
            }
        }));
        yield_now().await; // both wait now
        for _ in 0..20 {
            assert!(go.try_send(()).is_ok());
            read.set(read.get() + 512);
            yield_now().await;
        }
        waited.take()
    });
    assert_eq!(waited, [0; 20], "messages the main future took between the send and the arrival");
}

/// A task that wakes itself runs in the next trip, behind what was still queued when the trip before it ended: after at most
/// 63 polls of others and one of each task in front of it, however often those wake each other.
#[test]
fn a_task_that_wakes_itself_has_its_turn_beside_tasks_that_wake_each_other() {
    for pairs in [1, 100] {
        let gaps = Runtime::new().block_on(async {
            let polls = Rc::new(Cell::new(0));
            for _ in 0..pairs {
                let count = polls.clone();
                hand_to_and_fro(move || count.set(count.get() + 1));
            }
            let itself = spawn(async move {
                let mut gaps = Vec::new();
                for _ in 0..20 {
                    let before = polls.get();
                    yield_now().await;
                    gaps.push(polls.get() - before);
                }
                gaps
            });
            yield_now().await; // or it would start inside this poll
            itself.await
        });
        assert!(gaps.iter().all(|&n| n < POLLS_PER_TURN + pairs), "{pairs} pairs: {gaps:?} polls of them between two of the other task");
        if pairs == 1 {
            // The first gap begins in the trip that starts the pair.
            assert_eq!(gaps[1..], [POLLS_PER_TURN - 1; 19], "one pair");
        }
    }
}

/// A child that runs inside its spawner and wakes itself there is put off like any other task, and when it ends its
/// spawner goes on in the same trip and starts the next one.
#[test]
fn a_child_that_wakes_itself_inside_its_spawner_waits_for_the_next_trip() {
    let between = Runtime::new().block_on(async {
        let polls = Rc::new(Cell::new(0));
        let count = polls.clone();
        drop(spawn(async move {
            loop {
                let count = count.clone();
                spawn(async move {
                    count.set(count.get() + 1);
                    yield_now().await;
                    count.set(count.get() + 1);
                })
                .await;
            }
        }));
        yield_now().await;
        let mut between = Vec::new();
        for _ in 0..20 {
            let before = polls.get();
            yield_now().await;
            between.push(polls.get() - before);
        }
        between
    });
    assert_eq!(between, [2; 20], "polls of the children between two of the main future");
}

/// How often `polls` went up between two polls of the main future, 20 times. For the main future.
async fn between_two_turns(polls: &Cell<usize>) -> Vec<usize> {
    let mut between = Vec::new();
    for _ in 0..20 {
        let before = polls.get();
        yield_now().await;
        between.push(polls.get() - before);
    }
    between
}

/// A task whose child panics inside it is the running one again, so when it catches that panic and gives way, it waits for the
/// next trip like any other task that wakes itself.
#[test]
fn a_task_that_catches_the_panic_of_its_child_and_yields_runs_once_a_trip() {
    let between = Runtime::new().block_on(async {
        let polls = Rc::new(Cell::new(0));
        let count = polls.clone();
        drop(spawn(async move {
            loop {
                count.set(count.get() + 1);
                let mut child = spawn(async {
                    std::panic::resume_unwind(Box::new(())); // a panic without a message on stderr
                });
                let caught = poll_fn(|cx| Poll::Ready(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Pin::new(&mut child).poll(cx))).is_err())).await;
                assert!(caught, "the child ran inside this poll");
                yield_now().await;
            }
        }));
        between_two_turns(&polls).await
    });
    assert_eq!(between, [1; 20], "polls of the spawner between two of the main future");
}

/// A task that its own child wakes, from inside its poll, counts as woken by another task and runs again in the same trip.
#[test]
fn a_task_that_its_child_wakes_from_inside_runs_on_in_the_same_trip() {
    let between = Runtime::new().block_on(async {
        let polls = Rc::new(Cell::new(0));
        let count = polls.clone();
        drop(spawn(poll_fn(move |cx| {
            count.set(count.get() + 1);
            let spawner = cx.waker().clone();
            let mut child = spawn(async move { spawner.wake() });
            assert!(Pin::new(&mut child).poll(cx).is_ready(), "the child ran inside this poll");
            Poll::<()>::Pending
        })));
        between_two_turns(&polls).await
    });
    assert_eq!(between, [POLLS_PER_TURN; 20], "polls of the spawner between two of the main future");
}

/// A child runs inside its spawner only if nothing was queued since the spawn, and a spawner that wakes itself is queued too.
#[test]
fn a_child_whose_spawner_has_woken_itself_since_goes_through_the_queue() {
    let ran_inside = Runtime::new().block_on(async {
        let spawner = spawn(async {
            let mut child = spawn(async {});
            let ran_inside = poll_fn(|cx| {
                cx.waker().wake_by_ref();
                Poll::Ready(Pin::new(&mut child).poll(cx).is_ready())
            })
            .await;
            if !ran_inside {
                child.await;
            }
            ran_inside
        });
        yield_now().await; // or the spawner would run inside this poll
        spawner.await
    });
    assert!(!ran_inside);
}

/// A task that waits for the next trip is queued before the main future runs, so it goes ahead of what that one spawns.
#[test]
fn a_task_that_woke_itself_runs_before_those_the_main_future_spawns_after_it() {
    let order = Rc::new(RefCell::new(Vec::new()));
    Runtime::new().block_on(async {
        let log = order.clone();
        drop(spawn(async move {
            log.borrow_mut().push("woke itself");
            yield_now().await;
            log.borrow_mut().push("woke itself");
        }));
        yield_now().await;
        for name in ["spawned first", "spawned second"] {
            let log = order.clone();
            drop(spawn(async move { log.borrow_mut().push(name) }));
        }
        yield_now().await;
    });
    assert_eq!(order.take(), ["woke itself", "woke itself", "spawned first", "spawned second"]);
}

/// A child that runs inside the main future wakes itself outside the part of a trip that polls tasks. Nothing else is there
/// to bring the loop round again.
#[test]
fn a_child_that_wakes_itself_inside_the_main_future_is_not_forgotten() {
    // Miri has no timerfd, which the other two sleep with.
    let modes = if cfg!(miri) { &[Idle::NeverPark][..] } else { &[Idle::NeverPark, Idle::Park, Idle::Prewake] };
    for &idle in modes {
        in_time(Config { idle, ..Config::default() }, &format!("{idle:?}"), async || {
            let child = spawn(async {
                for _ in 0..3 {
                    yield_now().await;
                }
                7
            });
            assert_eq!(child.await, 7);
        });
    }
}

/// Spawns a task that wakes itself without end, and one that panics behind it. Returns the polls of the first after the
/// panic has left `block_on`, which is while that task waits for the next trip.
fn panic_behind_a_task_that_woke_itself(rt: &Runtime) -> Rc<Cell<usize>> {
    let polls = Rc::new(Cell::new(0));
    let count = polls.clone();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        rt.block_on(async {
            drop(spawn(async move {
                loop {
                    count.set(count.get() + 1);
                    yield_now().await;
                }
            }));
            drop(spawn(async {
                yield_now().await;
                panic!("on purpose");
            }));
            loop {
                yield_now().await;
            }
        });
    }));
    assert!(r.is_err());
    assert_eq!(polls.get(), 2, "one poll in each of the two trips");
    polls
}

/// The runtime can be used again after a panic: the task that waited for the next trip has kept its place, and tasks are
/// still told apart by who wakes them.
#[test]
fn a_panic_loses_no_task_that_waits_for_the_next_trip() {
    let rt = Runtime::new();
    let polls = panic_behind_a_task_that_woke_itself(&rt);
    rt.block_on(async {
        for round in 1..=5 {
            assert_eq!(polls.get(), 2 + round, "round {round}");
            yield_now().await;
        }
    });
    drop(rt);
    assert_eq!(Rc::strong_count(&polls), 1, "the task is dropped with the runtime");
}

/// The same task, when the runtime is dropped while it waits for the next trip.
#[test]
fn a_task_that_waits_for_the_next_trip_is_dropped_with_the_runtime() {
    let rt = Runtime::new();
    let polls = panic_behind_a_task_that_woke_itself(&rt);
    drop(rt);
    assert_eq!((polls.get(), Rc::strong_count(&polls)), (2, 1));
}

/// Runs `body` on a runtime of its own. A wake that is lost fails the test instead of leaving it to wait for ever.
fn in_time(cfg: Config, mode: &str, body: impl AsyncFnOnce() + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        Runtime::with_config(cfg).block_on(body());
        tx.send(()).unwrap();
    });
    match rx.recv_timeout(Duration::from_secs(30)) {
        Ok(()) => {}
        Err(RecvTimeoutError::Timeout) => panic!("{mode}: not over after 30 s"),
        Err(RecvTimeoutError::Disconnected) => panic!("{mode}: failed, see the panic above"),
    }
}

async fn from_std_peer() -> (std::net::TcpStream, TcpStream) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let far = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
    (far, l.accept().await.unwrap().0)
}

/// Streams with `n` bytes each in the runtime's buffer, and the far ends that keep them open. The caller starts with a
/// whole share.
async fn several_buffered(streams: usize, n: usize) -> Vec<(std::net::TcpStream, TcpStream)> {
    let mut all = Vec::new();
    for _ in 0..streams {
        let (mut far, near) = from_std_peer().await;
        std::io::Write::write_all(&mut far, &vec![7; n + 1]).unwrap();
        all.push((far, near));
    }
    sleep(Duration::from_millis(50)).await;
    for (_, near) in &mut all {
        near.read_exact(&mut [0]).await.unwrap();
        assert_eq!(near.buffered(), n, "one call takes all that waits");
    }
    yield_now().await;
    all
}

async fn with_buffered(n: usize) -> (std::net::TcpStream, TcpStream) {
    several_buffered(1, n).await.pop().unwrap()
}

/// More than the 512 reads that a share has for them, and less than one buffer.
const BUFFERED: usize = 8192;

#[test]
#[cfg_attr(miri, ignore)] // sockets
fn one_poll_takes_up_to_512_messages_out_of_the_buffer() {
    for (mode, cfg) in modes() {
        in_time(cfg, mode, async move || {
            for (messages, want) in [(129, 1), (200, 1), (512, 1), (513, 2)] {
                let (_far, mut near) = with_buffered(16 * messages).await;
                let mut all = Box::pin(async {
                    for _ in 0..messages {
                        near.read_exact(&mut [0; 16]).await.unwrap();
                    }
                });
                let mut polls = 0;
                std::future::poll_fn(|cx| {
                    polls += 1;
                    all.as_mut().poll(cx)
                })
                .await;
                assert_eq!(polls, want, "{mode}: polls for {messages} messages");
            }
        });
    }
}

#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_task_that_only_reads_from_its_buffer_lets_other_tasks_and_timers_run() {
    for (mode, cfg) in modes() {
        in_time(cfg, mode, async move || {
            let (_far, mut near) = with_buffered(BUFFERED).await;
            let read = Rc::new(Cell::new(0));
            let due = Instant::now() + Duration::from_millis(100);
            let seen = read.clone();
            let timer = spawn(async move {
                sleep_until(due).await;
                seen.get()
            });
            yield_now().await;
            let count = read.clone();
            let reader = spawn(async move {
                assert!(Instant::now() < due, "{mode}: 100 ms passed before the first read");
                while Instant::now() < due {}
                for _ in 0..BUFFERED {
                    near.read_exact(&mut [0]).await.unwrap();
                    count.set(count.get() + 1);
                }
            });
            let seen = read.clone();
            let other = spawn(async move {
                let (mut last, mut longest) = (seen.get(), 0);
                while last < BUFFERED {
                    yield_now().await;
                    longest = longest.max(seen.get() - last);
                    last = seen.get();
                }
                longest
            });
            reader.await;
            let (longest, at_timer) = (other.await, timer.await);
            assert!(longest <= 512, "{mode}: {longest} reads while another task was ready");
            // The reader has one poll in the trip in which the timer falls due, and the timer's task is queued behind its next one.
            assert!(at_timer <= 2 * 512, "{mode}: {at_timer} reads before the task of a due timer ran");
        });
    }
}

#[test]
#[cfg_attr(miri, ignore)] // sockets
fn select_comes_back_to_its_first_future_while_the_second_reads_from_its_buffer() {
    for (mode, cfg) in modes() {
        in_time(cfg, mode, async move || {
            let read = Cell::new(0);
            let (_far, mut near) = with_buffered(BUFFERED).await;
            let (mut last, mut longest, mut asked) = (0, 0, 0);
            let first = std::future::poll_fn(|_| {
                longest = longest.max(read.get() - last);
                last = read.get();
                asked += 1;
                if asked == 5 { Poll::Ready(()) } else { Poll::Pending }
            });
            let second = async {
                for _ in 0..BUFFERED {
                    near.read_exact(&mut [0]).await.unwrap();
                    read.set(read.get() + 1);
                }
            };
            let first_won = matches!(select(first, second).await, Either::Left(()));
            assert!(first_won, "{mode}: the first future was asked {asked} times in {BUFFERED} reads");
            assert!(longest <= 512, "{mode}: {longest} reads between two looks at the first future");

            // The deadline passes during the first read.
            let (_far, mut near) = with_buffered(BUFFERED).await;
            read.set(0);
            let due = Instant::now() + Duration::from_millis(20);
            let second = async {
                while Instant::now() < due {}
                for _ in 0..BUFFERED {
                    near.read_exact(&mut [0]).await.unwrap();
                    read.set(read.get() + 1);
                }
            };
            let slept = matches!(select(sleep_until(due), second).await, Either::Left(()));
            assert!(slept && read.get() <= 512, "{mode}: {} reads after the deadline", read.get());
        });
    }
}

/// It takes nothing out of the buffer, so a loop of them would never come to an end of its own.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_read_of_no_bytes_counts_as_a_whole_call() {
    for (mode, cfg) in modes() {
        in_time(cfg, mode, async move || {
            let (_far, mut near) = with_buffered(64).await;
            let reads = std::future::poll_fn(|cx| {
                let mut n = 0;
                while n < 1000 && near.poll_read(cx, &mut []).is_ready() {
                    n += 1;
                }
                Poll::Ready(n)
            });
            assert_eq!(reads.await, 128, "{mode}");
            assert_eq!(near.buffered(), 64, "{mode}");
        });
    }
}

#[test]
#[cfg_attr(miri, ignore)] // sockets
fn reads_from_the_buffer_and_from_the_kernel_share_the_128_calls() {
    in_time(Config { idle: Idle::Park, ..Config::default() }, "park", async || {
        for before in 0..=5 {
            // One more socket than a share has calls, with a byte in each.
            let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let mut others = Vec::new();
            for _ in 0..129 {
                let mut far = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
                std::io::Write::write_all(&mut far, &[7]).unwrap();
                others.push((far, l.accept().await.unwrap().0));
            }
            // Waits, so the bytes have arrived.
            let (_far, mut near) = with_buffered(BUFFERED).await;
            let made = || with_local_if_present(|l| l.io.kernel_calls.get()).unwrap();
            let calls_before = made();
            let (kernel, after) = std::future::poll_fn(|cx| {
                for _ in 0..before {
                    assert!(near.poll_read(cx, &mut [0]).is_ready());
                }
                let kernel = others.iter_mut().map(|(_, s)| s.poll_read(cx, &mut [0; 2]).is_ready()).take_while(|ready| *ready).count();
                let mut after = 0;
                while near.poll_read(cx, &mut [0]).is_ready() {
                    after += 1;
                }
                Poll::Ready((kernel, after))
            })
            .await;
            assert_eq!(made() - calls_before, u64::try_from(kernel).unwrap(), "a read that was refused made no call");
            assert_eq!(kernel, 128 - usize::div_ceil(before, 4), "whole calls after {before} reads from the buffer");
            assert_eq!(after, 0, "reads from the buffer after a whole call was refused, {before} reads from it first");
        }
    });
}

/// A sleep that is over, a value from a channel and a child that runs inside the poll are whole calls too.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn sleeps_values_and_children_share_the_128_calls_with_reads_from_the_buffer() {
    for (mode, cfg) in modes() {
        in_time(cfg, mode, async move || {
            for kind in ["sleep", "value", "child"] {
                for before in 0..=5 {
                    let (tx, mut rx) = channel::<u8>(200);
                    for _ in 0..200 {
                        assert!(tx.try_send(1).is_ok());
                    }
                    let (_far, mut near) = with_buffered(BUFFERED).await;
                    let (whole, after) = poll_fn(|cx| {
                        for _ in 0..before {
                            assert!(near.poll_read(cx, &mut [0]).is_ready());
                        }
                        let mut one = || match kind {
                            "sleep" => pin!(sleep(Duration::ZERO)).poll(cx).is_ready(),
                            "value" => rx.poll_recv(cx).is_ready(),
                            _ => pin!(spawn(async {})).poll(cx).is_ready(),
                        };
                        let whole = (0..200).take_while(|_| one()).count();
                        let mut after = 0;
                        while near.poll_read(cx, &mut [0]).is_ready() {
                            after += 1;
                        }
                        Poll::Ready((whole, after))
                    })
                    .await;
                    assert_eq!(whole, 128 - usize::div_ceil(before, 4), "{mode}, {kind}: whole calls after {before} reads from the buffer");
                    assert_eq!(after, 0, "{mode}, {kind}: reads from the buffer after one was refused, {before} reads from it first");
                }
            }
        });
    }
}

/// The caller starts with a whole share, 32,000 bytes in the buffer, and a peer that sends without end.
async fn flooded() -> TcpStream {
    let (mut far, near) = with_buffered(32_000).await;
    // Ends when the reader drops its stream.
    std::thread::spawn(move || while std::io::Write::write_all(&mut far, &[7; 65_536]).is_ok() {});
    near
}

/// A loop that reads some messages and then waits for something that is there already, asked first, or for the next
/// message. If the share ends just before the `select`, the first future is refused. The read must not go through then,
/// or the loop comes round to the same place and passes the first one over again and again.
fn first_place_in_a_flood(kind: &'static str) {
    for (mode, cfg) in modes() {
        for size in [1, 128] {
            for before in [507, 508, 509, 510, 511, 512, 1023] {
                in_time(cfg.clone(), mode, async move || {
                    let mut near = flooded().await;
                    let (tx, mut rx) = channel::<()>(1);
                    let polls = Cell::new(0_usize);
                    let mut work = pin!(async {
                        let mut message = vec![0; size];
                        for round in 1..=100 {
                            for _ in 0..before {
                                near.read_exact(&mut message).await.unwrap();
                            }
                            let first = async {
                                if kind == "sleep" {
                                    sleep(Duration::ZERO).await;
                                } else {
                                    assert_eq!(rx.recv().await, Some(()));
                                }
                            };
                            if kind == "value" {
                                assert!(tx.try_send(()).is_ok());
                            }
                            let asked = polls.get();
                            let first_won = matches!(select(first, near.read_exact(&mut message)).await, Either::Left(()));
                            assert!(first_won, "{mode}: the {kind} was passed over in round {round}, {before} messages of {size} bytes in each");
                            let later = polls.get() - asked;
                            assert!(later <= 1, "{mode}: the {kind} was served {later} polls later in round {round}, {before} messages of {size} bytes in each");
                        }
                    });
                    poll_fn(|cx| {
                        polls.set(polls.get() + 1);
                        work.as_mut().poll(cx)
                    })
                    .await;
                });
            }
        }
    }
}

#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_due_sleep_in_first_place_is_served_by_the_next_poll_in_a_flood() {
    first_place_in_a_flood("sleep");
}

#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_value_in_first_place_is_served_by_the_next_poll_in_a_flood() {
    first_place_in_a_flood("value");
}

/// Ready in its fifth poll. In each before that it takes messages from the buffer until `left` quarters of the share are
/// left. Then it asks for a whole call, which is refused, or it only gives way.
async fn leaves_quarters(near: &mut TcpStream, left: usize, asks: bool, polls: &Cell<usize>) {
    poll_fn(|cx| {
        polls.set(polls.get() + 1);
        if polls.get() == 5 {
            return Poll::Ready(());
        }
        for _ in 0..512 - left {
            let read = near.poll_read(cx, &mut [0]).is_ready();
            assert!(read || polls.get() > 1, "from the second poll on, the other future may have had a call");
        }
        if asks {
            assert!(pin!(sleep(Duration::ZERO)).poll(cx).is_pending());
        } else {
            cx.waker().wake_by_ref();
        }
        Poll::Pending
    })
    .await;
}

/// A first future that leaves less than a whole call in each poll has used up the share, for a second one that needs a
/// whole call: a time limit ends all the same, and `select`, `join` and `join_all` ask the second one first in the next poll.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn waits_come_to_their_second_future_when_the_first_leaves_less_than_a_call() {
    for (mode, cfg) in modes() {
        for left in 0..=3 {
            for asks in [true, false] {
                in_time(cfg.clone(), mode, async move || {
                    let what = format!("{mode}, {left} quarters left, asks for a whole call: {asks}");
                    let polls = Cell::new(0);

                    let (_far, mut near) = with_buffered(BUFFERED).await;
                    let ended = timeout(Duration::ZERO, leaves_quarters(&mut near, left, asks, &polls)).await;
                    assert_eq!((ended, polls.get()), (Err(Elapsed), 1), "timeout: {what}");

                    let (_far, mut near) = with_buffered(BUFFERED).await;
                    polls.set(0);
                    let won = select(leaves_quarters(&mut near, left, asks, &polls), sleep(Duration::ZERO)).await;
                    assert_eq!((won, polls.get()), (Either::Right(()), 1), "select: {what}");

                    // The polls of the first future when the sleep is over.
                    let slept = async {
                        sleep(Duration::ZERO).await;
                        polls.get()
                    };
                    let (_far, mut near) = with_buffered(BUFFERED).await;
                    polls.set(0);
                    let ((), at) = join(leaves_quarters(&mut near, left, asks, &polls), slept).await;
                    assert_eq!(at, 1, "join: {what}");

                    let (_far, mut near) = with_buffered(BUFFERED).await;
                    polls.set(0);
                    let first = async {
                        leaves_quarters(&mut near, left, asks, &polls).await;
                        0
                    };
                    let slept = async {
                        sleep(Duration::ZERO).await;
                        polls.get()
                    };
                    let both: [Pin<Box<dyn Future<Output = usize> + '_>>; 2] = [Box::pin(first), Box::pin(slept)];
                    assert_eq!(join_all(both).await, [0, 1], "join_all: {what}");
                });
            }
        }
    }
}

/// docs/rt2.md, "Sockets": the messages that the second future of a `select` reads from its buffer between a byte on the
/// socket that the first one waits for and the end of the `select`.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn select_serves_a_first_future_that_waits_for_a_socket_after_at_most_1024_reads_of_the_second() {
    for (mode, cfg) in modes() {
        in_time(cfg, mode, async move || {
            let mut seen = Vec::new();
            // The byte is sent at the start of this poll of the second future.
            for at in 1..=4 {
                let (mut far_quiet, mut quiet) = from_std_peer().await;
                let (_far, mut near) = with_buffered(BUFFERED).await;
                let (read, sent) = (Cell::new(0), Cell::new(0));
                let mut reading = pin!(async {
                    for _ in 0..BUFFERED {
                        near.read_exact(&mut [0]).await.unwrap();
                        read.set(read.get() + 1);
                    }
                });
                let mut polls = 0;
                let second = poll_fn(|cx| {
                    polls += 1;
                    if polls == at {
                        std::io::Write::write_all(&mut far_quiet, &[1]).unwrap();
                        // On loopback the byte is there long before this ends.
                        let end = Instant::now() + Duration::from_millis(2);
                        while Instant::now() < end {}
                        sent.set(read.get());
                    }
                    reading.as_mut().poll(cx)
                });
                let first_won = matches!(select(quiet.read_exact(&mut [0]), second).await, Either::Left(Ok(())));
                assert!(first_won, "{mode}: the first future was not served in {BUFFERED} reads");
                seen.push(read.get() - sent.get());
            }
            assert_eq!(seen.iter().max(), Some(&1024), "{mode}: reads after a byte sent in poll 1 to 4: {seen:?}");
        });
    }
}

#[derive(Clone, Copy, Debug)]
enum WaitsFor {
    /// A deadline that passes at the start of the first reader's first poll.
    Timer,
    /// A byte on a quiet socket, sent at the start of this poll of the first reader.
    Socket(usize),
}

/// Messages that all tasks read between the event a task waits for and the poll of that task. `readers` tasks read
/// from buffers that are full, and so does the main future if `main_reads`.
async fn read_before_the_waiter_runs(what: WaitsFor, readers: usize, main_reads: bool) -> usize {
    let mut streams = several_buffered(readers + 1, BUFFERED).await;
    let (_far_main, mut near_main) = streams.pop().unwrap();
    let (far_quiet, mut quiet) = from_std_peer().await;
    let read = Rc::new(Cell::new(0));
    let at_event = Rc::new(Cell::new(None));
    let due = Instant::now() + Duration::from_millis(100);
    let seen = read.clone();
    let waiter = spawn(async move {
        match what {
            WaitsFor::Timer => sleep_until(due).await,
            WaitsFor::Socket(_) => quiet.read_exact(&mut [0]).await.unwrap(),
        }
        seen.get()
    });
    yield_now().await;
    let mut far_quiet = Some(far_quiet);
    let mut tasks = Vec::new();
    for (far, mut near) in streams {
        let (count, at_event, far_quiet) = (read.clone(), at_event.clone(), far_quiet.take());
        tasks.push(spawn(async move {
            let _open = far;
            let mut reading = pin!(async {
                for _ in 0..BUFFERED {
                    near.read_exact(&mut [0]).await.unwrap();
                    count.set(count.get() + 1);
                }
            });
            let mut polls = 0;
            poll_fn(|cx| {
                polls += 1;
                if let Some(mut far) = far_quiet.as_ref() {
                    match what {
                        WaitsFor::Timer if polls == 1 => {
                            assert!(Instant::now() < due, "100 ms passed before the first read");
                            while Instant::now() < due {}
                            at_event.set(Some(count.get()));
                        }
                        WaitsFor::Socket(poll) if polls == poll => {
                            std::io::Write::write_all(&mut far, &[1]).unwrap();
                            // On loopback the byte is there long before this ends.
                            let end = Instant::now() + Duration::from_millis(2);
                            while Instant::now() < end {}
                            at_event.set(Some(count.get()));
                        }
                        _ => {}
                    }
                }
                reading.as_mut().poll(cx)
            })
            .await;
        }));
    }
    yield_now().await;
    if main_reads {
        for _ in 0..BUFFERED {
            near_main.read_exact(&mut [0]).await.unwrap();
            read.set(read.get() + 1);
        }
    }
    let at_waiter = waiter.await;
    for t in tasks {
        t.await;
    }
    at_waiter - at_event.get().expect("the event came")
}

/// The table in docs/rt2.md, "Sockets". A trip of the loop runs two full polls of the readers, or one if there is only
/// one reader, and one of the main future. It looks at timers and sockets only then, at the sockets after every second
/// trip if one full poll is all there is. The task that is woken goes behind all readers.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn how_many_messages_others_read_before_a_task_that_waited_runs() {
    for (mode, cfg) in modes() {
        for (readers, main_reads, want_timer, want) in [
            (1, false, 1024, 1536),
            (2, false, 2048, 2048),
            (3, false, 2560, 2560),
            (4, false, 3072, 3072),
            (1, true, 1536, 1536),
            (2, true, 3072, 3072),
            (3, true, 3584, 3584),
            (4, true, 4608, 4608),
        ] {
            in_time(cfg.clone(), mode, async move || {
                let timer = read_before_the_waiter_runs(WaitsFor::Timer, readers, main_reads).await;
                let mut socket = Vec::new();
                for poll in 1..=4 {
                    socket.push(read_before_the_waiter_runs(WaitsFor::Socket(poll), readers, main_reads).await);
                }
                println!("{mode}, {readers} reading tasks, main future reads: {main_reads}: {timer} before the timer's task, {socket:?} before the socket's");
                assert_eq!(timer, want_timer, "{mode}: before the task of a due timer, {readers} readers, main future reads: {main_reads}");
                assert_eq!(socket.iter().max(), Some(&want), "{mode}: before the task of a readable socket, {readers} readers, main future reads: {main_reads}");
            });
        }
    }
}
