//! How long the loop may go without looking at the sockets, counted in task polls and timer wakes, so that a slow
//! machine cannot change the answer.

use super::{sleep, sleep_until, spawn, with_local_if_present, yield_now, Config, Idle, Runtime, TcpListener, TcpStream, POLLS_PER_TURN};
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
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
        for kind in ["very short sleeps", "sleeps that are over at once", "children awaited at once", "many ready tasks", "a busy connection", "40 busy connections", "wakes from another thread", "all of them"] {
            longest_gap(cfg.clone(), format!("{mode}, {kind}"), async move || {
                let stop = Arc::new(AtomicBool::new(false));
                load(kind, &stop).await;
                while total() < if kind.contains("busy connection") { UNITS / 10 } else { UNITS } {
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
