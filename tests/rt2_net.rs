//! Socket tests for the `rt2` runtime (`--features rt2`).
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, Config, Idle, Runtime, TcpListener, TcpStream};
use std::cell::Cell;
use std::future::Future;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::rc::Rc;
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
        ("spin, direct, batching", Config { direct_sockets: 1024, batch_io: true, ..Config::default() }),
        ("spin, epoll, batching", Config { direct_sockets: 0, batch_io: true, ..Config::default() }),
        ("park, batching", Config { idle: Idle::Park, batch_io: true, ..Config::default() }),
        ("prewake", Config { idle: Idle::Prewake, ..Config::default() }),
    ]
}

fn batching_modes() -> Vec<(&'static str, Config)> {
    let v: Vec<_> = modes().into_iter().filter(|(_, c)| c.batch_io).collect();
    assert_eq!(v.len(), 3);
    v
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

/// Write without reading until the kernel takes no more; returns how many bytes the stream accepted.
/// The byte that stays unread in the stream's read-ahead is what makes it hold writes back.
async fn fill(server: &mut TcpStream) -> usize {
    server.read_exact(&mut [0u8; 1]).await.unwrap();
    assert_eq!(server.buffered(), 1);
    let chunk = [7u8; 1000];
    let mut accepted = 0;
    std::future::poll_fn(|cx| loop {
        match server.poll_write(cx, &chunk) {
            std::task::Poll::Ready(n) => accepted += n.unwrap(),
            std::task::Poll::Pending => return std::task::Poll::Ready(()),
        }
    })
    .await;
    accepted
}

async fn read_to_end(client: &mut TcpStream) -> usize {
    let mut b = vec![0u8; 100_000];
    let mut n = 0;
    loop {
        match client.read(&mut b).await.unwrap() {
            0 => return n,
            k => n += k,
        }
    }
}

#[test]
fn bytes_a_stream_accepted_arrive_after_it_is_dropped() {
    for (_, cfg) in batching_modes() {
        with_timeout(10, move || {
            Runtime::with_config(cfg).block_on(async {
                let (mut client, mut server) = pair().await;
                client.write_all(b"xy").await.unwrap();
                rt2::sleep(Duration::from_millis(1)).await;
                let accepted = fill(&mut server).await;
                drop(server);
                assert_eq!(read_to_end(&mut client).await, accepted);
            });
        });
    }
}

#[test]
fn shutdown_waits_for_the_bytes_that_are_held() {
    for (_, cfg) in batching_modes() {
        with_timeout(10, move || {
            Runtime::with_config(cfg).block_on(async {
                let (mut client, mut server) = pair().await;
                client.write_all(b"xy").await.unwrap();
                rt2::sleep(Duration::from_millis(1)).await;
                let accepted = fill(&mut server).await;
                server.shutdown(Shutdown::Write).unwrap();
                assert_eq!(read_to_end(&mut client).await, accepted);
                server.flush().await.unwrap();
            });
        });
    }
}

#[test]
fn a_held_write_leaves_when_the_poll_ends() {
    // The task holds an answer because input is left, then waits for something else than the socket.
    in_every_mode(5, || async {
        let (mut client, mut server) = pair().await;
        client.write_all(b"xy").await.unwrap();
        rt2::sleep(Duration::from_millis(1)).await;
        let t = rt2::spawn(async move {
            server.read_exact(&mut [0u8; 1]).await.unwrap();
            server.write_all(b"X").await.unwrap();
            rt2::sleep(Duration::from_secs(60)).await;
        });
        client.read_exact(&mut [0u8; 1]).await.unwrap();
        drop(t);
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

/// While it has unread input in hand a batching stream only copies its writes, so nothing in them makes the task wait.
#[test]
fn a_task_that_holds_all_its_writes_back_lets_the_others_run() {
    for (name, cfg) in batching_modes() {
        println!("mode: {name}");
        with_timeout(20, move || {
            Runtime::with_config(cfg).block_on(async {
                let (mut client, mut server) = pair().await;
                client.write_all(b"ab").await.unwrap();
                rt2::sleep(Duration::from_millis(2)).await;
                server.read_exact(&mut [0u8; 1]).await.unwrap();
                assert_eq!(server.buffered(), 1);
                let turns = Rc::new(Cell::new(0u32));
                let t = turns.clone();
                let other = rt2::spawn(async move {
                    loop {
                        t.set(t.get() + 1);
                        rt2::yield_now().await;
                    }
                });
                for _ in 0..60_000 {
                    server.write_all(b"x").await.unwrap();
                }
                assert!(turns.get() >= 100, "the other task ran {} times during 60,000 writes", turns.get());
                drop(other);
            });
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
