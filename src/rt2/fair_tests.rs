//! How long the loop may go without looking at the sockets, counted in task polls and timer wakes, so that a slow
//! machine cannot change the answer.

use super::{sleep, sleep_until, spawn, with_local_if_present, yield_now, Config, Idle, Runtime, TcpListener, TcpStream, POLLS_PER_TURN};
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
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

/// A connection with the choice to join replies set to `join`, and `requests` messages of 64 bytes that wait on it.
/// Returns what was sent too.
async fn with_requests_waiting(requests: usize, join: bool) -> (TcpStream, std::net::TcpStream, Vec<u8>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut far = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
    far.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let (mut near, _) = l.accept().await.unwrap();
    near.set_join_replies(join);
    let sent: Vec<u8> = (0..requests).flat_map(|i| [u8::try_from(i % 251).unwrap(); 64]).collect();
    std::io::Write::write_all(&mut far, &sent).unwrap();
    sleep(Duration::from_millis(50)).await;
    (near, far, sent)
}

fn kernel_calls() -> u64 {
    with_local_if_present(|l| l.io.kernel_calls.get()).unwrap()
}

/// Read `n` requests and answer each with a write of its own.
async fn answer(s: &mut TcpStream, n: usize) {
    let mut b = [0; 64];
    for _ in 0..n {
        s.read_exact(&mut b).await.unwrap();
        s.write_all(&b).await.unwrap();
    }
}

/// What the far end can read now, without the runtime doing anything more.
fn arrived(far: &mut std::net::TcpStream, n: usize) -> Vec<u8> {
    let mut back = vec![0; n];
    std::io::Read::read_exact(far, &mut back).expect("the bytes are in the kernel");
    back
}

/// Eight requests that came together are answered with one call when the stream joins its replies: one read, one write.
/// Without the choice every reply is a call, as it was.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn replies_to_requests_that_came_together_leave_with_one_call() {
    for (join, want) in [(true, 2), (false, 9)] {
        Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async move {
            let (mut near, mut far, sent) = with_requests_waiting(8, join).await;
            assert_eq!(near.join_replies(), join);
            let before = kernel_calls();
            answer(&mut near, 8).await;
            assert_eq!(near.kept(), 0, "the last reply finds nothing read ahead and takes the kept ones with it");
            assert_eq!(kernel_calls() - before, want, "join {join}");
            assert!(arrived(&mut far, sent.len()) == sent, "join {join}");
        });
    }
}

/// The setting turns the choice on for every new stream, and it is off by default.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn the_setting_turns_the_choice_on_for_new_streams() {
    assert!(!Config::default().join_replies);
    let knobs = serde_json::json!({"join_replies": true});
    let cfg = super::config_from_knobs(knobs.as_object().unwrap()).unwrap();
    assert!(cfg.join_replies);
    assert!(super::config_from_knobs(serde_json::json!({"join_replies": 1}).as_object().unwrap()).is_err());
    Runtime::with_config(cfg).block_on(async {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let connected = TcpStream::connect(l.local_addr().unwrap()).await.unwrap();
        let (accepted, _) = l.accept().await.unwrap();
        assert!(connected.join_replies() && accepted.join_replies());
    });
}

/// Replies that are kept leave when the poll of their task ends, and not later.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn kept_replies_leave_when_the_poll_ends() {
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async {
        let (mut near, mut far, sent) = with_requests_waiting(8, true).await;
        let before = kernel_calls();
        answer(&mut near, 3).await;
        assert_eq!((near.kept(), kernel_calls() - before), (3 * 64, 1), "three replies wait for the five requests behind them");
        yield_now().await;
        assert_eq!((near.kept(), kernel_calls() - before), (0, 2), "one call at the end of the poll");
        assert!(arrived(&mut far, 3 * 64) == sent[..3 * 64]);
    });
}

/// The order: a write to a stream that has nothing read ahead goes to the kernel in the call, whatever its task holds
/// back on another stream. Both streams have the choice on.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_write_to_another_stream_does_not_wait_for_kept_replies() {
    Runtime::with_config(Config { idle: Idle::Park, join_replies: true, ..Config::default() }).block_on(async {
        let (mut feed, _far_feed, _) = with_requests_waiting(8, true).await;
        let (mut orders, mut far_orders, _) = with_requests_waiting(0, true).await;
        let before = kernel_calls();
        answer(&mut feed, 2).await;
        orders.write_all(b"order").await.unwrap();
        assert_eq!((feed.kept(), orders.kept(), kernel_calls() - before), (2 * 64, 0, 2), "a read and the order");
        assert_eq!(arrived(&mut far_orders, 5), b"order", "before the poll ends");
    });
}

/// The urgent message on a joined stream: a flush sends it at once, behind what was kept before it.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_flush_sends_what_is_kept_at_once() {
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async {
        let (mut near, mut far, sent) = with_requests_waiting(8, true).await;
        let before = kernel_calls();
        answer(&mut near, 3).await;
        near.flush().await.unwrap();
        assert_eq!((near.kept(), kernel_calls() - before), (0, 2));
        assert!(arrived(&mut far, 3 * 64) == sent[..3 * 64], "before the poll ends");
        near.flush().await.unwrap();
        assert_eq!(kernel_calls() - before, 2, "a flush with nothing kept asks nothing");
    });
}

/// A kept write is one of the 128 calls of a poll, so a long burst is cut as before and each share leaves at its end.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_long_burst_of_joined_replies_is_cut_by_the_share_of_a_poll() {
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async {
        let (mut near, mut far, sent) = with_requests_waiting(300, true).await;
        let before = kernel_calls();
        let others = Rc::new(Cell::new(0));
        let ran = others.clone();
        let other = spawn(async move {
            loop {
                ran.set(ran.get() + 1);
                yield_now().await;
            }
        });
        answer(&mut near, 300).await;
        let made = kernel_calls() - before;
        // One read. 300 writes at 128 calls a poll at most are three polls or more, and each ends with one send.
        assert!((4..=12).contains(&made), "{made} calls for 300 replies");
        assert!(others.get() >= 3, "the other task ran {} times", others.get());
        assert!(arrived(&mut far, sent.len()) == sent);
        drop(other);
    });
}

/// A write too large to keep goes to the kernel behind the kept bytes, each in a call of its own.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_large_write_goes_behind_the_kept_bytes() {
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async {
        let (mut near, mut far, sent) = with_requests_waiting(8, true).await;
        let before = kernel_calls();
        answer(&mut near, 2).await;
        let large = vec![9u8; 40_000];
        let took = std::future::poll_fn(|cx| near.poll_write(cx, &large)).await.unwrap();
        assert!(took > 0, "a write of a full buffer never reports nothing");
        assert_eq!((near.kept(), kernel_calls() - before), (0, 3), "the read, the kept bytes, the large write");
        let back = arrived(&mut far, 2 * 64 + took);
        assert!(back[..128] == sent[..128] && back[128..] == large[..took]);
    });
}

/// One call of `poll_write`, whatever it returns.
async fn write_once(s: &mut TcpStream, b: &[u8]) -> Poll<std::io::Result<usize>> {
    std::future::poll_fn(|cx| Poll::Ready(s.poll_write(cx, b))).await
}

/// As `with_requests_waiting` with the choice on, but the socket is full first: its far end has read none of the bytes
/// whose number is returned, and the kernel has refused a write.
async fn with_a_full_socket(requests: usize) -> (TcpStream, std::net::TcpStream, usize) {
    let (mut near, far, _) = with_requests_waiting(requests, false).await;
    let chunk = vec![1u8; 1 << 20];
    let mut filled = 0;
    // A short write is not enough: the kernel still moves bytes to the far end and makes room again.
    while let Poll::Ready(n) = write_once(&mut near, &chunk).await {
        filled += n.unwrap();
        sleep(Duration::from_millis(2)).await;
    }
    // A runtime without events takes the waker of the refused call back on its next idle turn.
    sleep(Duration::from_millis(5)).await;
    near.set_join_replies(true);
    (near, far, filled)
}

fn stuck() -> usize {
    with_local_if_present(|l| l.io.stuck()).unwrap()
}

/// A runtime that reaches its sockets directly has no event that says "room again". A socket that was full once must
/// still get the send at the end of the poll when it has room.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_socket_that_was_full_once_is_sent_to_at_the_end_of_the_poll_again() {
    for (name, cfg) in [("direct", Config { direct_sockets: 1024, ..Config::default() }), ("epoll", Config { direct_sockets: 0, ..Config::default() })] {
        Runtime::with_config(cfg).block_on(async move {
            let (mut near, mut far, filled) = with_a_full_socket(8).await;
            answer(&mut near, 1).await;
            yield_now().await;
            assert_eq!((near.kept(), stuck()), (64, 1), "{name}: the socket is full");
            arrived(&mut far, filled);
            sleep(Duration::from_millis(20)).await;
            assert_eq!((near.kept(), stuck()), (0, 0), "{name}: the runtime sent it when there was room");
            arrived(&mut far, 64);
            answer(&mut near, 1).await;
            yield_now().await;
            assert_eq!(near.kept(), 0, "{name}: sent when the poll ended");
        });
    }
}

/// The kernel may take a part of what is kept; over loopback it takes all or nothing, so the test says so in its place.
/// The rest stays in order, and the memory does not grow with what has gone.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn kept_bytes_that_go_in_parts_stay_in_order_and_bounded() {
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async {
        let (mut near, mut far, sent) = with_requests_waiting(100, true).await;
        // A fresh share: all of this is one poll, or the runtime would send at its end.
        yield_now().await;
        answer(&mut near, 3).await;
        for _ in 0..55 {
            answer(&mut near, 1).await;
            near.kernel_took(64);
            assert_eq!(near.kept(), 3 * 64);
        }
        assert!(near.kept_capacity() <= 1024, "{} bytes of memory for 256 kept at most", near.kept_capacity());
        near.flush().await.unwrap();
        assert!(arrived(&mut far, 3 * 64) == sent[55 * 64..58 * 64], "the last three replies");
    });
}

/// A stream that is dropped while its socket is full leaves the rest to the runtime. That takes no socket of the eight
/// a runtime may read directly, and it ends: a peer that never reads does not hold the socket for good.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_stream_dropped_on_a_full_socket_is_given_up_after_a_while_and_changes_nothing_else() {
    Runtime::with_config(Config { direct_sockets: 2, ..Config::default() }).block_on(async {
        let (mut near, far, _) = with_a_full_socket(8).await;
        // The second of two sockets: one more and the runtime would change to epoll.
        let _second = TcpListener::bind("127.0.0.1:0").await.unwrap();
        answer(&mut near, 1).await;
        drop(near);
        let epoll = with_local_if_present(|l| l.io.uses_epoll()).unwrap();
        assert_eq!((stuck(), epoll), (1, false));
        sleep(Duration::from_millis(1500)).await;
        assert_eq!(stuck(), 0, "the peer read nothing: given up");
        drop(far);
    });
}

/// After the end of the write side a write is an error in the call, also where it would have been kept.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_write_after_the_end_of_the_write_side_is_not_kept() {
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async {
        let (mut near, _far, _) = with_requests_waiting(8, true).await;
        answer(&mut near, 1).await;
        near.shutdown(std::net::Shutdown::Write).unwrap();
        near.read_exact(&mut [0; 64]).await.unwrap();
        let r = write_once(&mut near, &[0; 64]).await;
        assert!(matches!(&r, Poll::Ready(Err(e)) if e.kind() == std::io::ErrorKind::BrokenPipe), "{r:?}");
        assert_eq!(near.kept(), 0);
    });
}

/// `shutdown` sends the kept bytes itself, so it is the call that reports their error.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_shutdown_reports_the_error_of_its_send() {
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async {
        let (mut near, far, _) = with_requests_waiting(8, true).await;
        answer(&mut near, 1).await;
        near.flush().await.unwrap();
        // The far end goes away with a reply that it never read, which resets the connection.
        drop(far);
        sleep(Duration::from_millis(20)).await;
        answer(&mut near, 1).await;
        let e = near.shutdown(std::net::Shutdown::Write).expect_err("the kept reply was refused");
        assert!(matches!(e.kind(), std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::BrokenPipe), "{e}");
        assert_eq!(near.kept(), 0);
    });
}

/// With the setting on, the connection for orders joins too, and it can have acknowledgements read ahead. A program
/// turns the choice off on that stream, and then its order goes to the kernel in the call.
#[test]
#[cfg_attr(miri, ignore)] // sockets
fn a_stream_with_the_choice_turned_off_sends_in_the_call_whatever_is_read_ahead() {
    Runtime::with_config(Config { idle: Idle::Park, join_replies: true, ..Config::default() }).block_on(async {
        let (mut orders, mut far, _) = with_requests_waiting(2, true).await;
        orders.set_join_replies(false);
        orders.read_exact(&mut [0; 64]).await.unwrap();
        assert_eq!(orders.buffered(), 64, "an acknowledgement is read ahead");
        let before = kernel_calls();
        orders.write_all(b"order").await.unwrap();
        assert_eq!((orders.kept(), kernel_calls() - before), (0, 1));
        assert_eq!(arrived(&mut far, 5), b"order");
    });
}
