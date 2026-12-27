//! Socket tests for the `rt2` runtime (`--features rt2`).
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, Config, Idle, Runtime, TcpListener, TcpStream};
use futures_util::stream::{FuturesUnordered, StreamExt};
use std::cell::Cell;
use std::future::Future;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(secs)).expect("rt2 net test timed out")
}

/// Every way a runtime reaches its sockets: direct calls, epoll while spinning, epoll while parked, and both.
fn modes() -> Vec<(&'static str, Config)> {
    let spin = Config { idle: Idle::NeverPark, ..Config::default() };
    vec![
        ("spin, direct", Config { direct_sockets: 1024, ..spin.clone() }),
        ("spin, epoll", Config { direct_sockets: 0, ..spin.clone() }),
        ("spin, changes to epoll on the way", Config { direct_sockets: 2, ..spin }),
        ("park", Config { idle: Idle::Park, ..Config::default() }),
        ("spin, not reading ahead", Config { read_ahead: false, ..Config::default() }),
        ("park, not reading ahead", Config { idle: Idle::Park, read_ahead: false, ..Config::default() }),
        ("prewake", Config { idle: Idle::Prewake, ..Config::default() }),
    ]
}

/// Run `f` once in every mode, each on a fresh runtime with a time limit.
fn in_every_mode<Fut: Future<Output = ()> + 'static>(secs: u64, f: impl Fn() -> Fut + Copy + Send + 'static) {
    for (name, cfg) in modes() {
        println!("mode: {name}");
        with_timeout(secs, move || Runtime::with_config(cfg).block_on(f()));
    }
}

async fn pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = rt2::spawn(async move { listener.accept().await.unwrap().0 });
    let client = TcpStream::connect(addr).await.unwrap();
    (client, server.await)
}

#[test]
fn echo_round_trip() {
    in_every_mode(5, || async {
        let (mut client, mut server) = pair().await;
        client.set_nodelay(true).unwrap();
        rt2::spawn(async move {
            let mut buf = [0u8; 64];
            while server.read_exact(&mut buf).await.is_ok() {
                server.write_all(&buf).await.unwrap();
            }
        });
        for i in 0..100u8 {
            client.write_all(&[i; 64]).await.unwrap();
            let mut back = [0u8; 64];
            client.read_exact(&mut back).await.unwrap();
            assert_eq!(back, [i; 64]);
        }
    });
}

#[test]
fn a_transfer_larger_than_the_socket_buffers_arrives_whole() {
    in_every_mode(20, || async {
        const N: usize = 16 << 20;
        let (mut client, mut server) = pair().await;
        let echo = rt2::spawn(async move {
            let mut buf = vec![0u8; N];
            server.read_exact(&mut buf).await.unwrap();
            server.write_all(&buf).await.unwrap();
        });
        let out: Vec<u8> = (0..N).map(|i| u8::try_from(i % 251).unwrap()).collect();
        client.write_all(&out).await.unwrap();
        let mut back = vec![0u8; N];
        client.read_exact(&mut back).await.unwrap();
        assert!(back == out);
        echo.await;
    });
}

#[test]
fn a_hundred_connections_at_once() {
    in_every_mode(20, || async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        rt2::spawn(async move {
            loop {
                let (mut s, _) = listener.accept().await.unwrap();
                rt2::spawn(async move {
                    let mut b = [0u8; 8];
                    while s.read_exact(&mut b).await.is_ok() {
                        s.write_all(&b).await.unwrap();
                    }
                });
            }
        });
        let clients: Vec<_> = (0..100u64)
            .map(|i| {
                rt2::spawn(async move {
                    let mut c = TcpStream::connect(addr).await.unwrap();
                    for k in 0..20 {
                        let msg = (i * 1000 + k).to_le_bytes();
                        c.write_all(&msg).await.unwrap();
                        let mut b = [0u8; 8];
                        c.read_exact(&mut b).await.unwrap();
                        assert_eq!(b, msg);
                    }
                })
            })
            .collect();
        for c in clients {
            c.await;
        }
    });
}

#[test]
fn the_end_of_the_stream_is_seen_when_it_comes_with_the_last_bytes() {
    // The kernel reports data and close as one event; the short read must not make the reader forget the close.
    in_every_mode(10, || async {
        // A second waiting socket keeps the runtime looking at epoll, so the event is taken before the read.
        let idle = TcpListener::bind("127.0.0.1:0").await.unwrap();
        drop(rt2::spawn(async move { idle.accept().await.map(drop) }));
        for _ in 0..200 {
            let (mut client, mut server) = pair().await;
            client.write_all(b"last").await.unwrap();
            client.shutdown(Shutdown::Write).unwrap();
            rt2::sleep(Duration::from_micros(50)).await;
            let mut b = [0u8; 64];
            let mut got = Vec::new();
            loop {
                match server.read(&mut b).await.unwrap() {
                    0 => break,
                    n => got.extend_from_slice(&b[..n]),
                }
            }
            assert_eq!(got, b"last");
            // The other direction still works.
            server.write_all(b"bye").await.unwrap();
            let mut r = [0u8; 3];
            client.read_exact(&mut r).await.unwrap();
            assert_eq!(&r, b"bye");
        }
    });
}

#[test]
fn a_waiting_reader_sees_the_peer_close() {
    in_every_mode(5, || async {
        let (client, mut server) = pair().await;
        let reader = rt2::spawn(async move { server.read_exact(&mut [0u8; 16]).await });
        rt2::sleep(Duration::from_millis(1)).await;
        drop(client);
        assert_eq!(reader.await.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    });
}

#[test]
fn a_refused_connection_is_an_error() {
    in_every_mode(5, || async {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        drop(l);
        let e = TcpStream::connect(addr).await.err().expect("nobody listens there");
        assert_eq!(e.kind(), io::ErrorKind::ConnectionRefused);
    });
}

#[test]
fn a_host_name_is_refused_by_bind() {
    with_timeout(5, || {
        Runtime::new().block_on(async {
            let e = TcpListener::bind("localhost:0").await.err().expect("a name needs a blocking lookup");
            assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        });
    });
}

#[test]
fn sockets_are_served_while_prewake_spins_for_a_near_deadline() {
    with_timeout(5, || {
        // The guard covers the whole sleep, so the runtime spins from the start and never parks.
        let r = Runtime::with_config(Config { idle: Idle::Prewake, prewake_us: 100_000, ..Config::default() });
        r.block_on(async {
            let t = Instant::now();
            let sleeper = rt2::spawn(rt2::sleep(Duration::from_millis(90)));
            let (mut client, mut server) = pair().await;
            client.write_all(b"x").await.unwrap();
            server.read_exact(&mut [0u8; 1]).await.unwrap();
            let took = t.elapsed();
            assert!(took < Duration::from_millis(60), "the socket waited for the timer: {took:?}");
            sleeper.await;
        });
    });
}

#[test]
fn a_task_that_never_stops_yielding_does_not_shut_out_timers_and_sockets() {
    in_every_mode(5, || async {
        let stop = Rc::new(Cell::new(false));
        let s = stop.clone();
        let busy = rt2::spawn(async move {
            while !s.get() {
                rt2::yield_now().await;
            }
        });
        rt2::sleep(Duration::from_millis(2)).await;
        let (mut client, mut server) = pair().await;
        let reader = rt2::spawn(async move { server.read_exact(&mut [0u8; 1]).await });
        rt2::sleep(Duration::from_millis(1)).await; // the reader is waiting by now
        client.write_all(b"x").await.unwrap();
        reader.await.unwrap();
        stop.set(true);
        busy.await;
    });
}

#[test]
fn a_socket_on_another_runtime_is_an_error_and_may_outlive_its_own() {
    for (_, cfg) in modes() {
        with_timeout(5, move || {
            let a = Runtime::with_config(cfg.clone());
            let (mut client, server) = a.block_on(pair());
            let b = Runtime::with_config(cfg);
            let e = b.block_on(client.read(&mut [0u8; 1])).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::Other);
            drop(server); // between two `block_on` calls
            assert_eq!(a.block_on(client.read(&mut [0u8; 1])).unwrap(), 0, "back on its own runtime it works");
            drop(a);
            assert!(b.block_on(client.read(&mut [0u8; 1])).is_err());
            drop(client);
        });
    }
}

#[test]
fn a_dropped_read_leaves_the_socket_usable() {
    in_every_mode(5, || async {
        let (mut client, mut server) = pair().await;
        for _ in 0..50 {
            // Poll the read once, then drop it.
            let mut b = [0u8; 4];
            {
                let mut read = std::pin::pin!(server.read(&mut b));
                std::future::poll_fn(|cx| {
                    assert!(read.as_mut().poll(cx).is_pending());
                    std::task::Poll::Ready(())
                })
                .await;
            }
            client.write_all(b"ping").await.unwrap();
            server.read_exact(&mut b).await.unwrap();
            assert_eq!(&b, b"ping");
        }
    });
}

#[test]
fn a_parked_runtime_uses_almost_no_cpu() {
    if !cfg!(target_os = "linux") {
        return;
    }
    with_timeout(10, || {
        let r = Runtime::with_config(Config { idle: Idle::Park, ..Config::default() });
        r.block_on(async {
            let (_client, mut server) = pair().await;
            let reader = rt2::spawn(async move { server.read(&mut [0u8; 1]).await });
            for _ in 0..20 {
                rt2::sleep(Duration::from_millis(10)).await;
            }
            drop(reader);
        });
        // One park for each sleep and a few for the connection. A lost edge or a stale timer would spin here.
        assert!((20..80).contains(&r.parks()), "parks = {}", r.parks());
    });
}

/// Requests that arrive together, in every mode: each answered once, in order.
#[test]
fn requests_that_arrive_together_are_all_answered_in_order() {
    in_every_mode(20, || async {
        let (mut client, mut server) = pair().await;
        rt2::spawn(async move {
            let mut b = [0u8; 8];
            while server.read_exact(&mut b).await.is_ok() {
                server.write_all(&b).await.unwrap();
            }
        });
        // 7 bytes more than a whole number of messages at a time, so that messages are cut at every place.
        let out: Vec<u8> = (0..50_000u64).flat_map(u64::to_le_bytes).collect();
        let expect = out.clone();
        let writer = rt2::spawn(async move {
            for part in out.chunks(807) {
                client.write_all(part).await.unwrap();
            }
            client
        });
        let mut client = writer.await;
        let mut back = vec![0u8; expect.len()];
        client.read_exact(&mut back).await.unwrap();
        assert!(back == expect);
    });
}

#[test]
fn a_task_with_endless_input_lets_the_others_run() {
    in_every_mode(10, || async {
        let (mut client, mut server) = pair().await;
        client.write_all(&[1u8; 30_000]).await.unwrap();
        rt2::sleep(Duration::from_millis(2)).await;
        let turns = Rc::new(Cell::new(0u32));
        let t = turns.clone();
        let other = rt2::spawn(async move {
            loop {
                t.set(t.get() + 1);
                rt2::yield_now().await;
            }
        });
        let before = turns.get();
        for _ in 0..30_000 {
            server.read_exact(&mut [0u8; 1]).await.unwrap();
        }
        let ran = turns.get() - before;
        assert!(ran >= 100, "the other task ran {ran} times during 30,000 reads");
        drop(other);
    });
}

/// Reads of every size against writes of every size, some of them larger than the read-ahead, with cancelled reads
/// in between: the bytes come out once each and in order.
#[test]
fn reads_of_any_size_see_every_byte_in_order() {
    in_every_mode(30, || async {
        let (mut client, mut server) = pair().await;
        const TOTAL: usize = 3_000_000;
        let byte = |i: usize| u8::try_from(i % 251).unwrap();
        let writer = rt2::spawn(async move {
            let (mut at, mut k) = (0, 1usize);
            while at < TOTAL {
                k = (k * 7919 + 13) % 70_001;
                let part: Vec<u8> = (at..(at + k + 1).min(TOTAL)).map(byte).collect();
                client.write_all(&part).await.unwrap();
                at += part.len();
                if k % 3 == 0 {
                    rt2::yield_now().await;
                }
            }
            client.shutdown(Shutdown::Write).unwrap();
            client
        });
        let mut b = vec![0u8; 80_000];
        let (mut at, mut k) = (0, 1usize);
        loop {
            k = (k * 6101 + 7) % if at % 2 == 0 { 97 } else { 80_000 };
            // Poll once and give up: what a timeout does.
            let mut tried = None;
            std::future::poll_fn(|cx| {
                if let std::task::Poll::Ready(r) = server.poll_read(cx, &mut b[..=k]) {
                    tried = Some(r);
                }
                std::task::Poll::Ready(())
            })
            .await;
            let n = match tried {
                Some(r) => r.unwrap(),
                None => server.read(&mut b[..=k]).await.unwrap(),
            };
            if n == 0 {
                break;
            }
            assert!(b[..n].iter().enumerate().all(|(i, x)| *x == byte(at + i)), "wrong bytes after {at}");
            at += n;
        }
        assert_eq!(at, TOTAL);
        drop(writer.await);
    });
}

/// A client with one request under way sends nothing until it has the reply, so a socket event that the runtime loses
/// stops its connection for good. Many connections, and messages of a size that arrives in one or in several pieces.
#[test]
fn no_event_is_lost_with_many_connections_that_each_wait_for_their_reply() {
    const CONNECTIONS: usize = 64;
    for size in [64usize, 4096, 40_000] {
        let rounds = if size > 4096 { 40 } else { 300 };
        in_every_mode(120, move || async move {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let clients: Vec<_> = (0..CONNECTIONS)
                .map(|c| {
                    std::thread::spawn(move || {
                        let mut s = std::net::TcpStream::connect(addr).unwrap();
                        s.set_nodelay(true).unwrap();
                        s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
                        let (mut out, mut back) = (vec![0u8; size], vec![0u8; size]);
                        for r in 0..rounds {
                            out.fill(u8::try_from((c * 31 + r) % 251).unwrap());
                            s.write_all(&out).unwrap();
                            s.read_exact(&mut back).unwrap_or_else(|e| panic!("connection {c}, round {r} of {size} bytes: {e}"));
                            assert!(back == out, "connection {c}, round {r}: other bytes came back");
                        }
                    })
                })
                .collect();
            let mut servers = Vec::new();
            for _ in 0..CONNECTIONS {
                let (mut s, _) = listener.accept().await.unwrap();
                servers.push(rt2::spawn(async move {
                    s.set_nodelay(true).unwrap();
                    let mut b = vec![0u8; size];
                    let mut served = 0;
                    while s.read_exact(&mut b).await.is_ok() {
                        s.write_all(&b).await.unwrap();
                        served += 1;
                    }
                    served
                }));
            }
            for s in servers {
                assert_eq!(s.await, rounds, "replies on one connection of {size} bytes");
            }
            for c in clients {
                c.join().unwrap();
            }
        });
    }
}

/// The byte is there before the reader waits for it to come, so the number of polls says how long the loop left it.
#[test]
fn a_task_of_very_short_sleeps_does_not_shut_out_the_sockets() {
    in_every_mode(20, || async {
        let polls = Rc::new(Cell::new(0u64));
        let (p, stop) = (polls.clone(), Rc::new(Cell::new(false)));
        let s = stop.clone();
        let busy = rt2::spawn(async move {
            while !s.get() {
                rt2::sleep(Duration::from_nanos(50)).await;
                p.set(p.get() + 1);
            }
        });
        let (mut client, mut server) = pair().await;
        for _ in 0..200 {
            let now = polls.clone();
            let reader = rt2::spawn(async move {
                server.read_exact(&mut [0u8; 1]).await.unwrap();
                (server, now.get())
            });
            for _ in 0..3 {
                rt2::yield_now().await; // the reader is waiting by now
            }
            let sent = polls.get();
            client.write_all(b"x").await.unwrap();
            let (back, read) = reader.await;
            server = back;
            assert!(read - sent < 1000, "{} sleeps ended between the byte and its reader", read - sent);
        }
        stop.set(true);
        busy.await;
    });
}

struct PanicWake;
impl std::task::Wake for PanicWake {
    fn wake(self: std::sync::Arc<Self>) {
        panic!("a waker that panics");
    }
}

#[test]
fn a_waker_that_panics_does_not_take_the_other_wakes_with_it() {
    for (name, cfg) in modes() {
        println!("mode: {name}");
        with_timeout(20, move || {
            let r = Runtime::with_config(cfg);
            let done = Rc::new(Cell::new(0));
            let d = done.clone();
            let mut keep = Vec::new();
            let e = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                r.block_on(async {
                    let mut clients = Vec::new();
                    for i in 0..6 {
                        let (client, mut server) = pair().await;
                        clients.push(client);
                        if i % 3 == 0 {
                            let w = std::task::Waker::from(std::sync::Arc::new(PanicWake));
                            {
                                let mut b = [0u8; 4];
                                let mut read = std::pin::pin!(server.read(&mut b));
                                assert!(read.as_mut().poll(&mut std::task::Context::from_waker(&w)).is_pending());
                            }
                            keep.push(server);
                        } else {
                            let d = d.clone();
                            drop(rt2::spawn(async move {
                                server.read_exact(&mut [0u8; 4]).await.unwrap();
                                d.set(d.get() + 1);
                            }));
                            rt2::yield_now().await;
                        }
                    }
                    for c in &mut clients {
                        c.write_all(b"1234").await.unwrap();
                    }
                    keep.append(&mut clients);
                    rt2::sleep(Duration::from_secs(9)).await;
                });
            }));
            assert!(e.is_err(), "the panic reaches the caller of block_on");
            // The second panicking waker may still be waiting, and may stop this one too.
            for _ in 0..3 {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    r.block_on(async {
                        while done.get() < 4 {
                            rt2::sleep(Duration::from_millis(1)).await;
                        }
                    });
                }));
            }
            assert_eq!(done.get(), 4);
        });
    }
}

/// Only what a call completes counts against a poll's share. If waiting counted too, a task that waits for more
/// sockets than a share has calls would never get to the last of them.
#[test]
fn a_task_that_waits_for_many_quiet_sockets_sees_the_one_with_data() {
    in_every_mode(20, || async {
        const QUIET: usize = 200;
        let mut streams = Vec::new();
        for _ in 0..=QUIET {
            streams.push(pair().await);
        }
        let mut polls = 0;
        for round in 0..20 {
            let mut sent = false;
            let n = std::future::poll_fn(|cx| {
                polls += 1;
                assert!(polls < 5_000, "round {round}: the task runs and never comes to its data");
                for (_, server) in &mut streams {
                    if let std::task::Poll::Ready(r) = server.poll_read(cx, &mut [0u8; 8]) {
                        return std::task::Poll::Ready(r.unwrap());
                    }
                }
                if !sent {
                    sent = true;
                    let mut write = std::pin::pin!(streams[QUIET].0.write_all(b"data"));
                    assert!(write.as_mut().poll(cx).is_ready());
                }
                std::task::Poll::Pending
            })
            .await;
            assert_eq!(n, 4);
        }
    });
}

/// tokio wakes every task that waits in `accept` on one listener. `rt2` has room for one, and says so to the second.
#[test]
fn a_second_task_in_accept_is_refused_and_the_first_gets_its_connection() {
    in_every_mode(10, || async {
        let listener = Rc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let addr = listener.local_addr().unwrap();
        let l = listener.clone();
        let first = rt2::spawn(async move { l.accept().await.map(drop) });
        rt2::yield_now().await;
        let second = rt2::timeout(Duration::from_secs(1), listener.accept()).await.expect("the second accept hangs");
        assert_eq!(second.err().expect("no client has connected").kind(), io::ErrorKind::ResourceBusy);
        let _client = std::net::TcpStream::connect(addr).unwrap();
        rt2::timeout(Duration::from_secs(1), first).await.expect("the first accept hangs").unwrap();
    });
}

/// The task that is refused tries again at once. That must not keep the other one, or a sleep, from its turn, and when
/// the other one has its connection the listener is free for this one.
#[test]
fn two_tasks_that_retry_accept_at_once_do_not_stop_the_runtime() {
    in_every_mode(10, || async {
        let listener = Rc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let addr = listener.local_addr().unwrap();
        let served = Rc::new(Cell::new(0));
        for _ in 0..2 {
            let (l, served) = (listener.clone(), served.clone());
            drop(rt2::spawn(async move {
                loop {
                    let Ok(_stream) = l.accept().await else { continue };
                    served.set(served.get() + 1);
                    break;
                }
            }));
        }
        rt2::sleep(Duration::from_millis(20)).await;
        for n in 1..=2 {
            assert_eq!(served.get(), n - 1);
            let _client = std::net::TcpStream::connect(addr).unwrap();
            let one = async {
                while served.get() < n {
                    rt2::sleep(Duration::from_millis(1)).await;
                }
            };
            rt2::timeout(Duration::from_secs(2), one).await.unwrap_or_else(|_| panic!("client {n} is not served"));
        }
    });
}

/// Connects again and again to a multicast address and counts the errors. TCP cannot reach one, so the kernel refuses
/// in the call that starts the connection.
async fn retry_connect(failed: Rc<Cell<u64>>) {
    loop {
        assert!(TcpStream::connect("224.0.0.1:1".parse().unwrap()).await.is_err());
        failed.set(failed.get() + 1);
    }
}

/// Binds again and again to an address that no host has (RFC 5737) and counts the errors.
async fn retry_bind(failed: Rc<Cell<u64>>) {
    loop {
        let e = TcpListener::bind("192.0.2.1:0").await.err().expect("an address for documentation");
        assert_eq!(e.kind(), io::ErrorKind::AddrNotAvailable);
        failed.set(failed.get() + 1);
    }
}

/// Opens a listener and drops it, again and again, as a program does whose next step fails without a wait.
async fn bind_and_drop(done: Rc<Cell<u64>>) {
    loop {
        drop(TcpListener::bind("127.0.0.1:0").await.unwrap());
        done.set(done.get() + 1);
    }
}

/// `tasks` tasks that run `retry`, beside one that waits for a connection and a main future that sleeps.
fn tasks_that_retry<Fut: Future<Output = ()> + 'static>(tasks: usize, retry: fn(Rc<Cell<u64>>) -> Fut) {
    in_every_mode(10, move || async move {
        let failed: Vec<Rc<Cell<u64>>> = (0..tasks).map(|_| Rc::default()).collect();
        for f in &failed {
            drop(rt2::spawn(retry(f.clone())));
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let waits = rt2::spawn(async move { listener.accept().await.map(drop) });
        rt2::sleep(Duration::from_millis(20)).await;
        let before: Vec<u64> = failed.iter().map(|f| f.get()).collect();
        let _client = std::net::TcpStream::connect(addr).unwrap();
        rt2::timeout(Duration::from_secs(2), waits).await.expect("the client is not served").unwrap();
        rt2::sleep(Duration::from_millis(5)).await;
        for (f, before) in failed.iter().zip(before) {
            assert!(f.get() > before, "a task that retries had no other turn after {before} errors");
        }
    });
}

#[test]
fn a_task_that_retries_connect_at_once_does_not_stop_the_runtime() {
    tasks_that_retry(1, retry_connect);
}

#[test]
fn two_tasks_that_retry_connect_at_once_do_not_stop_the_runtime() {
    tasks_that_retry(2, retry_connect);
}

#[test]
fn a_task_that_retries_bind_at_once_does_not_stop_the_runtime() {
    tasks_that_retry(1, retry_bind);
}

#[test]
fn two_tasks_that_retry_bind_at_once_do_not_stop_the_runtime() {
    tasks_that_retry(2, retry_bind);
}

#[test]
fn a_task_that_binds_and_drops_does_not_stop_the_runtime() {
    tasks_that_retry(1, bind_and_drop);
}

fn a_timeout_ends<Fut: Future<Output = ()> + 'static>(retry: fn(Rc<Cell<u64>>) -> Fut) {
    in_every_mode(10, move || async move {
        let t = Instant::now();
        assert!(rt2::timeout(Duration::from_millis(20), retry(Rc::default())).await.is_err());
        assert!(t.elapsed() < Duration::from_secs(2), "ended after {:?}", t.elapsed());
    });
}

#[test]
fn a_timeout_ends_a_loop_that_retries_connect_at_once() {
    a_timeout_ends(retry_connect);
}

#[test]
fn a_timeout_ends_a_loop_that_retries_bind_at_once() {
    a_timeout_ends(retry_bind);
}

/// Nothing gives a new share of calls there, so the error must not wait for one.
#[test]
fn outside_a_runtime_a_connect_that_fails_at_once_says_so_every_time() {
    for n in 0..300 {
        let call = std::pin::pin!(TcpStream::connect("224.0.0.1:1".parse().unwrap()));
        let first = call.poll(&mut std::task::Context::from_waker(std::task::Waker::noop()));
        assert!(matches!(first, std::task::Poll::Ready(Err(_))), "call {n}");
    }
}

#[test]
fn outside_a_runtime_a_bind_that_fails_at_once_says_so_every_time() {
    for n in 0..300 {
        let call = std::pin::pin!(TcpListener::bind("192.0.2.1:0"));
        let first = call.poll(&mut std::task::Context::from_waker(std::task::Waker::noop()));
        assert!(matches!(first, std::task::Poll::Ready(Err(_))), "call {n}");
    }
}

/// How many calls a single poll completes before one of them waits for the next share.
async fn calls_in_one_poll<T>(mut call: impl FnMut(&mut Context<'_>) -> Poll<T>) -> u32 {
    // The poll after this one starts with a whole share.
    rt2::yield_now().await;
    std::future::poll_fn(|cx| {
        let mut n = 0;
        while call(cx).is_ready() {
            n += 1;
            assert!(n < 1_000, "no call waits");
        }
        Poll::Ready(n)
    })
    .await
}

#[test]
fn one_poll_completes_128_calls_that_fail_at_once() {
    in_every_mode(10, || async {
        let connect = calls_in_one_poll(|cx| {
            let call = pin!(TcpStream::connect("224.0.0.1:1".parse().unwrap()));
            call.poll(cx).map(|r| assert!(r.is_err()))
        });
        assert_eq!(connect.await, 128, "connect");
        let bind = calls_in_one_poll(|cx| pin!(TcpListener::bind("192.0.2.1:0")).poll(cx).map(|r| assert!(r.is_err())));
        assert_eq!(bind.await, 128, "bind");
        let listener = Rc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let l = listener.clone();
        drop(rt2::spawn(async move { l.accept().await.map(drop) }));
        let accept = calls_in_one_poll(|cx| pin!(listener.accept()).poll(cx).map(|r| assert!(r.is_err())));
        assert_eq!(accept.await, 128, "accept while another task waits");
    });
}

#[test]
fn one_poll_completes_128_binds_that_work() {
    in_every_mode(10, || async {
        let bind = calls_in_one_poll(|cx| pin!(TcpListener::bind("127.0.0.1:0")).poll(cx).map(|r| drop(r.unwrap())));
        assert_eq!(bind.await, 128);
    });
}

/// Runs the test `name` once more, in a process of its own, with the environment variable `var` set to `value`.
#[cfg(target_os = "linux")]
fn in_its_own_process(name: &str, var: &str, value: &str) {
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    let out = child.args(["--exact", name, "--nocapture"]).env(var, value).output().unwrap();
    let (text, err) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "{var}={value}: {text}{err}");
}

/// Lowers the limit of this process to 64 descriptors and opens files until only `free` are left.
#[cfg(target_os = "linux")]
fn leave_descriptors(free: usize) -> Vec<std::fs::File> {
    let limit = libc::rlimit { rlim_cur: 64, rlim_max: 64 };
    // SAFETY: `limit` lives through the call, which only reads it.
    assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const limit) }, 0);
    let mut files = Vec::new();
    let full = loop {
        match std::fs::File::open("/dev/null") {
            Ok(f) => files.push(f),
            Err(e) => break e,
        }
    };
    assert_eq!(full.raw_os_error(), Some(libc::EMFILE));
    files.truncate(files.len() - free);
    files
}

/// In a process of its own, because the other tests open and close descriptors all the time.
#[cfg(target_os = "linux")]
#[test]
fn a_connect_or_bind_that_fails_keeps_no_descriptor() {
    const ALONE: &str = "RT2_TEST_COUNT_DESCRIPTORS";
    fn open() -> usize {
        std::fs::read_dir("/proc/self/fd").unwrap().count()
    }
    if std::env::var(ALONE).is_err() {
        return in_its_own_process("a_connect_or_bind_that_fails_keeps_no_descriptor", ALONE, "1");
    }
    in_every_mode(20, || async {
        // Nobody listens on port 1, and the kernel gives it to no client.
        let (multicast, refused) = ("224.0.0.1:1".parse().unwrap(), "127.0.0.1:1".parse().unwrap());
        let mut before = 0;
        for n in 0..=300 {
            assert!(TcpStream::connect(multicast).await.is_err());
            assert!(TcpStream::connect(refused).await.is_err());
            assert!(TcpListener::bind("192.0.2.1:0").await.is_err());
            // The first round may open what the runtime keeps, such as its epoll.
            if n == 0 {
                before = open();
            }
        }
        assert_eq!(open(), before, "descriptors after 300 failed calls of each kind");
    });
    // The other way to fail: the socket is there and the runtime cannot take it in, as it has no descriptor for the
    // epoll that it needs from its second socket on.
    let cfg = Config { idle: Idle::NeverPark, direct_sockets: 1, ..Config::default() };
    let run = || async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let before = open();
        let files = leave_descriptors(1);
        for _ in 0..3 {
            assert_eq!(TcpStream::connect(addr).await.err().unwrap().raw_os_error(), Some(libc::EMFILE));
            assert_eq!(TcpListener::bind("127.0.0.1:0").await.err().unwrap().raw_os_error(), Some(libc::EMFILE));
        }
        drop(files);
        assert_eq!(open(), before, "descriptors after sockets that the runtime could not take in");
    };
    with_timeout(10, move || Runtime::with_config(cfg).block_on(run()));
}

/// With no descriptor left there is none for the socket. With one left the socket gets it, and there is none for the
/// epoll that this runtime needs from its second socket on. This runs in a process of its own: the other tests need
/// descriptors too.
#[cfg(target_os = "linux")]
#[test]
fn a_task_that_retries_connect_without_a_free_descriptor_does_not_stop_the_runtime() {
    const NAME: &str = "a_task_that_retries_connect_without_a_free_descriptor_does_not_stop_the_runtime";
    const FREE: &str = "RT2_TEST_FREE_DESCRIPTORS";
    let Ok(free) = std::env::var(FREE) else {
        for free in ["0", "1"] {
            in_its_own_process(NAME, FREE, free);
        }
        return;
    };
    let free: usize = free.parse().unwrap();
    let cfg = Config { idle: Idle::NeverPark, direct_sockets: 1, ..Config::default() };
    let run = move || async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let files = leave_descriptors(free);

        let (failed, to) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(addr)));
        let (f, t) = (failed.clone(), to.clone());
        let task = rt2::spawn(async move {
            loop {
                match TcpStream::connect(t.get()).await {
                    Ok(stream) => return stream,
                    Err(e) => assert_eq!(e.raw_os_error(), Some(libc::EMFILE)),
                }
                f.set(f.get() + 1);
            }
        });
        rt2::sleep(Duration::from_millis(20)).await;
        let before = failed.get();
        assert!(before > 0, "the connection did not fail");
        rt2::sleep(Duration::from_millis(5)).await;
        assert!(failed.get() > before, "the task had no other turn after {before} errors");
        drop(files);
        // A new listener: with one descriptor free each try got as far as the old one, and its queue is full of them.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        to.set(listener.local_addr().unwrap());
        rt2::timeout(Duration::from_secs(2), task).await.expect("no connection, though there are descriptors again");
    };
    with_timeout(10, move || Runtime::with_config(cfg).block_on(run()));
}

/// Also while another task waits, the error for the wrong runtime is the one that says so.
#[test]
fn an_accept_on_another_runtime_is_not_reported_as_busy() {
    in_every_mode(10, || async {
        let listener = Rc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let l = listener.clone();
        drop(rt2::spawn(async move { l.accept().await.map(drop) }));
        rt2::yield_now().await;
        let e = Runtime::new().block_on(listener.accept()).err().unwrap();
        assert!(e.to_string().contains("outside the runtime"), "{e}");
        assert_eq!(listener.accept().await.err().unwrap().kind(), io::ErrorKind::ResourceBusy);
    });
}

/// Sockets that a runtime opened which is not the one that runs now.
struct Foreign {
    listener: TcpListener,
    /// A task of its own runtime waits in `accept` on this one.
    taken: Rc<TcpListener>,
    /// Has bytes that were read ahead.
    ahead: TcpStream,
    plain: TcpStream,
}

type ForeignCall = fn(&mut Foreign, &mut Context<'_>) -> Poll<io::Error>;

/// Every way to the error for a socket of another runtime.
const FOREIGN_CALLS: [(&str, ForeignCall); 5] = [
    ("accept", |s, cx| pin!(s.listener.accept()).poll(cx).map(|r| r.err().unwrap())),
    ("accept while a task waits", |s, cx| pin!(s.taken.accept()).poll(cx).map(|r| r.err().unwrap())),
    ("read", |s, cx| s.plain.poll_read(cx, &mut [0]).map(Result::unwrap_err)),
    ("read of bytes read ahead", |s, cx| s.ahead.poll_read(cx, &mut [0]).map(Result::unwrap_err)),
    ("write", |s, cx| s.plain.poll_write(cx, &[0]).map(Result::unwrap_err)),
];

/// Hands `f` the sockets of a runtime that is alive and not running.
fn with_foreign_sockets(f: impl FnOnce(Foreign)) {
    let owner = Runtime::new();
    let sockets = owner.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let taken = Rc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let l = taken.clone();
        drop(rt2::spawn(async move { l.accept().await.map(drop) }));
        rt2::yield_now().await;
        assert_eq!(taken.accept().await.err().unwrap().kind(), io::ErrorKind::ResourceBusy);
        let (mut plain, mut ahead) = pair().await;
        plain.write_all(b"four").await.unwrap();
        ahead.read_exact(&mut [0]).await.unwrap();
        assert_eq!(ahead.buffered(), 3);
        Foreign { listener, taken, ahead, plain }
    });
    f(sockets);
}

/// Run `f` for every such call in every mode, with sockets of its own.
fn on_another_runtime<Fut: Future<Output = ()> + 'static>(f: fn(&'static str, Foreign, ForeignCall) -> Fut) {
    for (name, call) in FOREIGN_CALLS {
        for (mode, cfg) in modes() {
            println!("{name}, mode: {mode}");
            with_timeout(10, move || with_foreign_sockets(|s| Runtime::with_config(cfg).block_on(f(name, s, call))));
        }
    }
}

#[test]
fn a_task_that_retries_on_a_socket_of_another_runtime_does_not_stop_this_one() {
    on_another_runtime(|name, mut s, call| async move {
        let failed = Rc::new(Cell::new(0_u64));
        let f = failed.clone();
        drop(rt2::spawn(async move {
            loop {
                let e = std::future::poll_fn(|cx| call(&mut s, cx)).await;
                assert!(e.to_string().contains("outside the runtime"), "{name}: {e}");
                f.set(f.get() + 1);
            }
        }));
        rt2::sleep(Duration::from_millis(5)).await;
        let before = failed.get();
        rt2::sleep(Duration::from_millis(5)).await;
        assert!(failed.get() > before, "{name}: the task had no other turn after {before} errors");
    });
}

#[test]
fn one_poll_completes_128_calls_on_sockets_of_another_runtime() {
    on_another_runtime(|name, mut s, call| async move {
        assert_eq!(calls_in_one_poll(|cx| call(&mut s, cx)).await, 128, "{name}");
    });
}

/// No runtime runs here, so nothing gives a new share and the error must not wait for one.
#[test]
fn outside_a_runtime_a_call_on_a_socket_says_so_every_time() {
    with_timeout(10, || {
        with_foreign_sockets(|mut s| {
            for (name, call) in FOREIGN_CALLS {
                for n in 0..300 {
                    let first = call(&mut s, &mut Context::from_waker(Waker::noop()));
                    let said = matches!(&first, Poll::Ready(e) if e.to_string().contains("outside the runtime"));
                    assert!(said, "{name}, call {n}: {first:?}");
                }
            }
        });
    });
}

/// `FuturesUnordered` gives each of its futures a waker of its own, so its second call counts as another task's.
#[test]
fn a_second_accept_with_a_waker_of_its_own_is_refused() {
    in_every_mode(10, || async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let mut calls = FuturesUnordered::new();
        calls.push(listener.accept());
        calls.push(listener.accept());
        let refused = rt2::timeout(Duration::from_secs(1), calls.next()).await.expect("the second accept hangs").unwrap();
        assert_eq!(refused.err().unwrap().kind(), io::ErrorKind::ResourceBusy);
        let _client = std::net::TcpStream::connect(addr).unwrap();
        rt2::timeout(Duration::from_secs(1), calls.next()).await.expect("the first accept hangs").unwrap().unwrap();
    });
}

/// One waker is enough for two calls of one task.
#[test]
fn two_accepts_in_one_task_both_get_a_connection() {
    in_every_mode(10, || async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        for _ in 0..3 {
            let clients = rt2::spawn(async move {
                let mut clients = Vec::new();
                for _ in 0..2 {
                    // Both calls wait by now, and later the one that is left waits again.
                    rt2::sleep(Duration::from_millis(5)).await;
                    clients.push(std::net::TcpStream::connect(addr).unwrap());
                }
                clients
            });
            let both = rt2::join(listener.accept(), listener.accept());
            let (a, b) = rt2::timeout(Duration::from_secs(1), both).await.expect("an accept hangs");
            assert_ne!(a.unwrap().1, b.unwrap().1);
            clients.await;
        }
    });
}

/// The first task keeps its place while it is woken but has not run yet, and while one of its two calls is over.
#[test]
fn a_task_with_two_accepts_keeps_its_place_until_both_are_over() {
    in_every_mode(10, || async {
        let listener = Rc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let addr = listener.local_addr().unwrap();
        let (l, one) = (listener.clone(), Rc::new(Cell::new(false)));
        let seen = one.clone();
        let first = rt2::spawn(async move {
            let mark = async {
                l.accept().await.unwrap();
                seen.set(true);
            };
            rt2::join(mark, async { l.accept().await.map(drop) }).await.1
        });
        rt2::yield_now().await;
        let refused = |r: io::Result<(TcpStream, std::net::SocketAddr)>| assert_eq!(r.err().unwrap().kind(), io::ErrorKind::ResourceBusy);
        refused(listener.accept().await);
        let _a = std::net::TcpStream::connect(addr).unwrap();
        while !one.get() {
            rt2::yield_now().await;
            if !one.get() {
                refused(listener.accept().await);
            }
        }
        refused(listener.accept().await);
        let _b = std::net::TcpStream::connect(addr).unwrap();
        rt2::timeout(Duration::from_secs(1), first).await.expect("the second accept hangs").unwrap();
        // Now the listener is free for this task.
        let _c = std::net::TcpStream::connect(addr).unwrap();
        listener.accept().await.unwrap();
    });
}

/// An `accept` that moves to another task takes its place along.
#[test]
fn an_accept_may_go_on_in_another_task() {
    in_every_mode(10, || async {
        let listener = Rc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let addr = listener.local_addr().unwrap();
        let l = listener.clone();
        let mut call = Box::pin(async move { l.accept().await.map(drop) });
        assert!(rt2::timeout(Duration::from_millis(1), &mut call).await.is_err());
        let moved = rt2::spawn(call);
        rt2::yield_now().await;
        assert_eq!(listener.accept().await.err().unwrap().kind(), io::ErrorKind::ResourceBusy);
        let _client = std::net::TcpStream::connect(addr).unwrap();
        rt2::timeout(Duration::from_secs(1), moved).await.expect("the accept hangs").unwrap();
    });
}

/// A known limit: of two that move together, the one polled first finds the other still under the old task's waker.
#[test]
fn of_two_accepts_that_move_to_another_task_the_first_is_refused() {
    in_every_mode(10, || async {
        let listener = Rc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let addr = listener.local_addr().unwrap();
        let l = listener.clone();
        let mut both = Box::pin(async move { rt2::join(l.accept(), l.accept()).await });
        assert!(rt2::timeout(Duration::from_millis(1), &mut both).await.is_err());
        let moved = rt2::spawn(both);
        rt2::yield_now().await;
        let _client = std::net::TcpStream::connect(addr).unwrap();
        let (a, b) = rt2::timeout(Duration::from_secs(1), moved).await.expect("the other accept hangs");
        assert_eq!(a.err().unwrap().kind(), io::ErrorKind::ResourceBusy);
        b.unwrap();
    });
}

/// A task that panicked keeps its future until its handle is dropped, and an `accept` in that future keeps the listener.
/// The future here is the `Join` itself: an `async` block around it would drop it in the unwind.
#[test]
fn an_accept_in_a_task_that_panicked_ends_with_its_handle() {
    for (name, cfg) in modes() {
        println!("mode: {name}");
        with_timeout(10, move || {
            let rt = Runtime::with_config(cfg);
            let listener = Rc::new(rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap());
            let l = listener.clone();
            let mut handle = None;
            let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                rt.block_on(async {
                    let accept = async move { l.accept().await.map(drop) };
                    handle = Some(rt2::spawn(rt2::join(accept, async { panic!("planted") })));
                    rt2::sleep(Duration::from_secs(5)).await;
                });
            }));
            assert!(end.is_err());
            rt.block_on(async {
                assert_eq!(listener.accept().await.err().unwrap().kind(), io::ErrorKind::ResourceBusy);
                drop(handle.take());
                rt2::yield_now().await;
                let _client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
                rt2::timeout(Duration::from_secs(1), listener.accept()).await.expect("the accept hangs").unwrap();
            });
        });
    }
}

#[test]
fn an_accept_that_was_given_up_or_is_done_leaves_the_listener_free() {
    in_every_mode(10, || async {
        let listener = Rc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let addr = listener.local_addr().unwrap();
        for _ in 0..3 {
            assert!(rt2::timeout(Duration::from_millis(1), listener.accept()).await.is_err());
            let _client = std::net::TcpStream::connect(addr).unwrap();
            let l = listener.clone();
            rt2::spawn(async move { l.accept().await.map(drop) }).await.unwrap();
        }
    });
}

/// Linux ends a read at the urgent mark, so a short read does not always mean that the socket is empty.
#[test]
fn bytes_behind_urgent_data_are_read() {
    in_every_mode(10, || async {
        // Another task waits for a socket all the time: a spinning runtime looks at its sockets only then.
        let (_quiet, mut waits) = pair().await;
        drop(rt2::spawn(async move { waits.read(&mut [0u8; 1]).await.map(drop) }));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut peer = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        peer.set_nodelay(true).unwrap();
        let (mut stream, _) = listener.accept().await.unwrap();
        peer.write_all(b"abc").unwrap();
        // SAFETY: sends one byte from a live buffer on a live socket.
        let sent = unsafe { libc::send(std::os::fd::AsRawFd::as_raw_fd(&peer), b"!".as_ptr().cast(), 1, libc::MSG_OOB) };
        assert_eq!(sent, 1);
        peer.write_all(b"def").unwrap();
        // By then everything is here and the runtime has taken the events for it: no other one will come.
        rt2::sleep(Duration::from_millis(50)).await;
        let mut got = [0u8; 6];
        let read = rt2::timeout(Duration::from_secs(1), stream.read_exact(&mut got)).await;
        read.expect("the bytes behind the urgent one are never read").unwrap();
        assert_eq!(&got, b"abcdef");
    });
}

/// What a thread at the far end of a joined stream got back.
type Far = std::thread::JoinHandle<Vec<u8>>;

/// A stream that joins its replies, with a send buffer as small as the kernel allows, so that it is full early. The
/// thread at its far end sends `requests`, ends its side and reads to the end, slowly at first.
async fn joined_with_a_slow_peer(requests: Vec<u8>) -> (TcpStream, Far) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let far = std::thread::spawn(move || {
        let s = std::net::TcpStream::connect(addr).unwrap();
        let mut w = s.try_clone().unwrap();
        let writer = std::thread::spawn(move || {
            w.write_all(&requests).unwrap();
            w.shutdown(Shutdown::Write).unwrap();
        });
        std::thread::sleep(Duration::from_millis(200));
        let (mut s, mut back, mut part) = (s, Vec::new(), [0u8; 997]);
        loop {
            match s.read(&mut part).unwrap() {
                0 => break,
                n => back.extend_from_slice(&part[..n]),
            }
            if back.len() < 100_000 {
                std::thread::sleep(Duration::from_micros(200));
            }
        }
        writer.join().unwrap();
        back
    });
    let (mut near, _) = listener.accept().await.unwrap();
    near.set_join_replies(true);
    let small: libc::c_int = 1;
    // SAFETY: a live socket, and an option value of the size that is given.
    let rc = unsafe {
        let fd = std::os::fd::AsRawFd::as_raw_fd(&std::os::fd::AsFd::as_fd(&near));
        libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_SNDBUF, std::ptr::from_ref(&small).cast(), 4)
    };
    assert_eq!(rc, 0);
    (near, far)
}

/// The far end's thread, without stopping the runtime while it runs.
async fn joined(far: Far) -> Vec<u8> {
    while !far.is_finished() {
        rt2::sleep(Duration::from_millis(2)).await;
    }
    far.join().unwrap()
}

fn requests_of(bytes: usize, n: usize) -> Vec<u8> {
    (0..n).flat_map(|i| (0..bytes).map(move |j| u8::try_from((i * 31 + j) % 251).unwrap())).collect()
}

/// Joined replies through a socket that is full most of the time: every byte arrives once and in order, whether the
/// program flushes at the end or just drops the stream.
#[test]
fn joined_replies_arrive_whole_and_in_order_through_a_full_socket() {
    for flush in [true, false] {
        in_every_mode(30, move || async move {
            let sent = requests_of(64, 20_000);
            let (mut near, far) = joined_with_a_slow_peer(sent.clone()).await;
            let mut b = [0u8; 64];
            while near.read_exact(&mut b).await.is_ok() {
                near.write_all(&b).await.unwrap();
            }
            if flush {
                near.flush().await.unwrap();
                assert_eq!(near.kept(), 0);
            }
            drop(near);
            let back = joined(far).await;
            assert_eq!(back.len(), sent.len(), "flush {flush}");
            assert!(back == sent, "flush {flush}");
        });
    }
}

/// The same with replies of 4 KB, of which eight fill what a stream may keep.
#[test]
fn large_joined_replies_arrive_whole_and_in_order_through_a_full_socket() {
    in_every_mode(30, || async {
        let sent = requests_of(4096, 500);
        let (mut near, far) = joined_with_a_slow_peer(sent.clone()).await;
        let mut b = vec![0u8; 4096];
        while near.read_exact(&mut b).await.is_ok() {
            near.write_all(&b).await.unwrap();
        }
        drop(near);
        assert!(joined(far).await == sent);
    });
}

/// A joined stream and requests that all wait in it. `None` where the runtime does not read ahead: nothing is kept there.
async fn joined_with_requests_read_ahead(n: usize) -> Option<(TcpStream, std::net::TcpStream, Vec<u8>)> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut far = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    far.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let (mut near, _) = listener.accept().await.unwrap();
    near.set_join_replies(true);
    let sent = requests_of(64, n);
    far.write_all(&sent).unwrap();
    rt2::sleep(Duration::from_millis(50)).await;
    let mut b = [0u8; 64];
    near.read_exact(&mut b).await.unwrap();
    near.write_all(&b).await.unwrap();
    (near.buffered() == (n - 1) * 64).then_some((near, far, sent))
}

/// A stream that is dropped with replies it kept sends them first, and the peer sees a clean end behind them.
#[test]
fn a_stream_dropped_with_kept_replies_sends_them_first() {
    in_every_mode(10, || async {
        let Some((mut near, mut far, sent)) = joined_with_requests_read_ahead(8).await else { return };
        let mut b = [0u8; 64];
        for _ in 0..2 {
            near.read_exact(&mut b).await.unwrap();
            near.write_all(&b).await.unwrap();
        }
        assert_eq!(near.kept(), 3 * 64);
        drop(near);
        let mut back = Vec::new();
        far.read_to_end(&mut back).unwrap();
        assert!(back == sent[..3 * 64]);
    });
}

/// Ending the write side sends the kept replies first.
#[test]
fn a_shutdown_sends_the_kept_replies_first() {
    in_every_mode(10, || async {
        let Some((near, mut far, sent)) = joined_with_requests_read_ahead(8).await else { return };
        assert_eq!(near.kept(), 64);
        near.shutdown(Shutdown::Write).unwrap();
        let mut back = Vec::new();
        far.read_to_end(&mut back).unwrap();
        assert!(back == sent[..64]);
        drop(near);
    });
}

/// A send that the runtime makes after the write returned can fail. The next write or flush says so, once.
#[test]
fn an_error_of_a_later_send_shows_at_the_next_call() {
    in_every_mode(10, || async {
        let Some((mut near, far, _)) = joined_with_requests_read_ahead(8).await else { return };
        assert_eq!(near.kept(), 64);
        // The far end goes away with a reply in its socket that it never read, which resets the connection.
        near.flush().await.unwrap();
        drop(far);
        rt2::sleep(Duration::from_millis(20)).await; // the reset is here
        let mut b = [0u8; 64];
        let mut failed = None;
        for _ in 0..3 {
            near.read_exact(&mut b).await.unwrap();
            // Kept: the requests behind it are read ahead. The send at the end of the poll is refused.
            if let Err(e) = near.write_all(&b).await {
                failed = Some(e);
                break;
            }
            rt2::yield_now().await;
        }
        let e = match failed {
            Some(e) => e,
            None => near.flush().await.expect_err("the send failed and nothing said so"),
        };
        assert!(matches!(e.kind(), io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe), "{e}");
        assert_eq!(near.kept(), 0, "bytes for a connection that is gone are not kept");
    });
}
