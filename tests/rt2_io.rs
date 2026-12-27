//! The standard read and write traits on `rt2` sockets (`--features rt2-io`).
//!
//! The peer is always a plain `std` socket on a thread of its own. The `rt2` side is used through the traits only:
//! [`traits_only`] hides the stream's own methods of the same names, which would otherwise be called instead.
#![cfg(feature = "rt2-io")]

use async_runtime_latency::rt2::{self, Config, Idle, ReadHalf, Runtime, TcpStream, WriteHalf};
use futures_util::io::{copy, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use std::cell::{Cell, RefCell};
use std::future::{poll_fn, Future};
use std::io::{ErrorKind, IoSlice, Read, Write};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::JoinHandle;
use std::time::Duration;

fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(secs)).expect("rt2 io test failed or timed out")
}

/// Every way a runtime reaches its sockets, as in `rt2_net.rs`.
fn modes() -> Vec<(&'static str, Config)> {
    let spin = Config { idle: Idle::NeverPark, ..Config::default() };
    vec![
        ("spin, direct", Config { direct_sockets: 1024, ..spin.clone() }),
        ("spin, epoll", Config { direct_sockets: 0, ..spin }),
        ("park", Config { idle: Idle::Park, ..Config::default() }),
        ("spin, not reading ahead", Config { read_ahead: false, ..Config::default() }),
        ("park, not reading ahead", Config { idle: Idle::Park, read_ahead: false, ..Config::default() }),
        ("prewake", Config { idle: Idle::Prewake, ..Config::default() }),
    ]
}

fn in_every_mode<Fut: Future<Output = ()> + 'static>(secs: u64, f: impl Fn() -> Fut + Copy + Send + 'static) {
    for (name, cfg) in modes() {
        println!("mode: {name}");
        with_timeout(secs, move || Runtime::with_config(cfg).block_on(f()));
    }
}

/// A connection to a thread that runs `peer` on the other end.
async fn connect<T: Send + 'static>(peer: impl FnOnce(std::net::TcpStream) -> T + Send + 'static) -> (TcpStream, JoinHandle<T>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let peer = std::thread::spawn(move || peer(listener.accept().unwrap().0));
    (TcpStream::connect(addr).await.unwrap(), peer)
}

fn traits_only(s: TcpStream) -> impl AsyncRead + AsyncWrite + Unpin + 'static {
    s
}

/// One call of a poll function, whatever it returns.
async fn once<T>(mut f: impl FnMut(&mut Context<'_>) -> Poll<T>) -> Poll<T> {
    poll_fn(|cx| Poll::Ready(f(cx))).await
}

/// Write until the socket takes no more. Returns how much it took. The last call returned `Pending`.
async fn fill(s: &mut (impl AsyncWrite + Unpin)) -> usize {
    let chunk = vec![7u8; 256 * 1024];
    let mut n = 0;
    loop {
        // A fresh share for every call, so that `Pending` can only mean a full socket.
        rt2::yield_now().await;
        match once(|cx| Pin::new(&mut *s).poll_write(cx, &chunk)).await {
            Poll::Ready(r) => n += r.unwrap(),
            Poll::Pending => return n,
        }
    }
}

/// `data` as slices, none of them as long as what a socket takes at once.
fn slices(data: &[u8]) -> Vec<IoSlice<'_>> {
    data.chunks(100_003).map(IoSlice::new).collect()
}

fn pattern(n: usize, seed: usize) -> Vec<u8> {
    (0..n).map(|i| u8::try_from((i + seed) % 251).unwrap()).collect()
}

fn read_all(mut s: &std::net::TcpStream) -> Vec<u8> {
    let mut got = Vec::new();
    s.read_to_end(&mut got).unwrap();
    got
}

const _: fn() = || {
    fn unpin<T: Unpin>() {}
    unpin::<TcpStream>();
    unpin::<ReadHalf>();
    unpin::<WriteHalf>();
};

/// Does not compile if `$t` is `Send`: then both impls apply and `_` has two answers.
macro_rules! assert_not_send {
    ($($t:ty),*) => {$(
        const _: fn() = || {
            trait Ambiguous<A> {
                fn f() {}
            }
            struct IsSend;
            impl<T: ?Sized> Ambiguous<()> for T {}
            impl<T: ?Sized + Send> Ambiguous<IsSend> for T {}
            <$t as Ambiguous<_>>::f();
        };
    )*};
}
assert_not_send!(TcpStream, ReadHalf, WriteHalf);

#[test]
fn read_exact_and_write_all_round_trip() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|mut p| {
            let mut b = [0u8; 64];
            for _ in 0..50 {
                p.read_exact(&mut b).unwrap();
                p.write_all(&b).unwrap();
            }
        })
        .await;
        let mut s = traits_only(s);
        for i in 0..50u8 {
            s.write_all(&[i; 64]).await.unwrap();
            let mut back = [0u8; 64];
            s.read_exact(&mut back).await.unwrap();
            assert_eq!(back, [i; 64]);
        }
        peer.join().unwrap();
    });
}

#[test]
fn a_read_waits_for_data_and_does_not_report_the_end() {
    in_every_mode(5, || async {
        let (go, wait) = mpsc::channel();
        let (s, peer) = connect(move |mut p| {
            wait.recv().unwrap();
            p.write_all(b"late").unwrap();
        })
        .await;
        let mut s = traits_only(s);
        let mut b = [0u8; 16];
        assert!(once(|cx| Pin::new(&mut s).poll_read(cx, &mut b)).await.is_pending());
        go.send(()).unwrap();
        s.read_exact(&mut b[..4]).await.unwrap();
        assert_eq!(&b[..4], b"late");
        assert_eq!(s.read(&mut b).await.unwrap(), 0, "the peer has closed");
        peer.join().unwrap();
    });
}

#[test]
fn read_to_end_takes_everything_up_to_the_close() {
    in_every_mode(10, || async {
        let (s, peer) = connect(|mut p| p.write_all(&pattern(300_000, 0)).unwrap()).await;
        let mut got = Vec::new();
        assert_eq!(traits_only(s).read_to_end(&mut got).await.unwrap(), 300_000);
        assert!(got == pattern(300_000, 0));
        peer.join().unwrap();
    });
}

#[test]
fn copy_moves_one_stream_into_another() {
    in_every_mode(10, || async {
        let (from, source) = connect(|mut p| p.write_all(&pattern(300_000, 3)).unwrap()).await;
        let (to, sink) = connect(|p| read_all(&p)).await;
        let mut to = traits_only(to);
        assert_eq!(copy(traits_only(from), &mut to).await.unwrap(), 300_000);
        to.close().await.unwrap();
        source.join().unwrap();
        assert!(sink.join().unwrap() == pattern(300_000, 3));
    });
}

#[test]
fn a_read_into_an_empty_buffer_is_ready_when_nothing_waits() {
    in_every_mode(5, || async {
        let (go, wait) = mpsc::channel::<()>();
        let (s, peer) = connect(move |_p| wait.recv()).await;
        let mut s = traits_only(s);
        // After this the runtime knows the socket to be empty, and a call that went to it would wait.
        assert!(once(|cx| Pin::new(&mut s).poll_read(cx, &mut [0u8; 8])).await.is_pending());
        let r = once(|cx| Pin::new(&mut s).poll_read(cx, &mut [])).await;
        assert!(matches!(r, Poll::Ready(Ok(0))), "{r:?}");
        go.send(()).unwrap();
        peer.join().unwrap().unwrap();
    });
}

#[test]
fn an_empty_read_through_the_read_half_is_ready_when_nothing_waits() {
    in_every_mode(5, || async {
        let (go, wait) = mpsc::channel::<()>();
        let (s, peer) = connect(move |_p| wait.recv()).await;
        let (mut r, _w) = s.split();
        assert!(once(|cx| Pin::new(&mut r).poll_read(cx, &mut [0u8; 8])).await.is_pending());
        let n = once(|cx| Pin::new(&mut r).poll_read(cx, &mut [])).await;
        assert!(matches!(n, Poll::Ready(Ok(0))), "{n:?}");
        go.send(()).unwrap();
        peer.join().unwrap().unwrap();
    });
}

#[test]
fn close_ends_the_stream_for_the_peer_and_leaves_reading_open() {
    in_every_mode(10, || async {
        let (s, peer) = connect(|mut p| {
            let got = read_all(&p);
            p.write_all(b"after your close").unwrap();
            got
        })
        .await;
        let mut s = traits_only(s);
        s.write_all(&pattern(500_000, 1)).await.unwrap();
        s.close().await.unwrap();
        let mut got = Vec::new();
        s.read_to_end(&mut got).await.unwrap();
        assert_eq!(got, b"after your close");
        assert!(peer.join().unwrap() == pattern(500_000, 1));
    });
}

#[test]
fn a_second_close_is_ok() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|p| read_all(&p)).await;
        let mut s = traits_only(s);
        s.close().await.unwrap();
        s.close().await.unwrap();
        assert!(peer.join().unwrap().is_empty());
        s.close().await.unwrap();
    });
}

#[test]
fn close_is_ok_when_the_peer_has_reset_the_connection() {
    in_every_mode(5, || async {
        // A socket that is closed with unread bytes in it resets the connection.
        let (s, peer) = connect(|p| assert_eq!(p.peek(&mut [0u8; 1]).unwrap(), 1)).await;
        let mut s = traits_only(s);
        s.write_all(b"never read").await.unwrap();
        peer.join().unwrap();
        assert_eq!(s.read(&mut [0u8; 1]).await.unwrap_err().kind(), ErrorKind::ConnectionReset);
        s.close().await.unwrap();
        s.close().await.unwrap();
        assert_eq!(s.write(b"x").await.unwrap_err().kind(), ErrorKind::BrokenPipe);
    });
}

/// The peer reads only after everything here has happened. What `rt2` wrote before the close is more than fits into the
/// peer's side, so some of it is still on this one.
#[test]
fn everything_written_before_a_close_arrives_unless_the_stream_is_dropped_with_unread_input() {
    for (read_first, dropped) in [(true, true), (false, false), (false, true)] {
        in_every_mode(5, move || async move {
            let (sent, unread_is_here) = tokio::sync::oneshot::channel();
            let (done, all_done) = mpsc::channel();
            let (s, peer) = connect(move |mut p| {
                p.write_all(b"unread").unwrap();
                sent.send(()).unwrap();
                all_done.recv().unwrap();
                let mut got = Vec::new();
                let end = p.read_to_end(&mut got).map_err(|e| e.kind());
                (got.len(), end.map(drop))
            })
            .await;
            unread_is_here.await.unwrap();
            let mut s = traits_only(s);
            let written = fill(&mut s).await;
            s.close().await.unwrap();
            if read_first {
                s.read_exact(&mut [0u8; 6]).await.unwrap();
            }
            let kept = (!dropped).then_some(s);
            done.send(()).unwrap();
            let (got, end) = peer.join().unwrap();
            drop(kept);
            if read_first || !dropped {
                assert_eq!((got, end), (written, Ok(())), "read first: {read_first}, dropped: {dropped}");
            } else {
                assert!(got < written, "{got} bytes of {written}");
                assert_eq!(end, Err(ErrorKind::ConnectionReset));
            }
        });
    }
}

#[test]
fn a_close_after_an_unnoticed_reset_is_remembered() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|p| assert_eq!(p.peek(&mut [0u8; 1]).unwrap(), 1)).await;
        let mut s = traits_only(s);
        s.write_all(b"never read").await.unwrap();
        peer.join().unwrap();
        rt2::sleep(Duration::from_millis(20)).await; // the reset is here by now, and no call has reported it
        s.close().await.unwrap();
        // A write that reached the kernel would be told of the reset, and not of the close.
        assert_writes_are_refused(&mut s).await;
        assert_eq!(s.read(&mut [0u8; 1]).await.unwrap_err().kind(), ErrorKind::ConnectionReset, "still to be reported");
    });
}

/// A stream whose peer went away with unread bytes. The reset is here, and no call has reported it.
async fn reset_by_the_peer() -> TcpStream {
    let (mut s, peer) = connect(|p| assert_eq!(p.peek(&mut [0u8; 1]).unwrap(), 1)).await;
    AsyncWriteExt::write_all(&mut s, b"never read").await.unwrap();
    peer.join().unwrap();
    // The kernel forgets the peer when the reset arrives. Asking for the address leaves the error where it is.
    while s.peer_addr().is_ok() {
        rt2::sleep(Duration::from_millis(1)).await;
    }
    s
}

/// The first write is told of the reset, the second finds the connection gone. Neither may report bytes as written.
async fn assert_writes_fail(s: &mut (impl AsyncWrite + Unpin), vectored: bool) {
    for call in ["first", "second"] {
        let r = once(|cx| {
            let s = Pin::new(&mut *s);
            if vectored { s.poll_write_vectored(cx, &[IoSlice::new(b"x"), IoSlice::new(b"y")]) } else { s.poll_write(cx, b"xy") }
        })
        .await;
        let failed = matches!(&r, Poll::Ready(Err(e)) if matches!(e.kind(), ErrorKind::ConnectionReset | ErrorKind::BrokenPipe));
        assert!(failed, "{call} write, vectored: {vectored}: {r:?}");
    }
}

#[test]
fn a_write_that_fails_on_an_open_stream_is_an_error() {
    // One kind of write at a time, so that each is the one that is told of the reset.
    for vectored in [false, true] {
        in_every_mode(5, move || async move {
            assert_writes_fail(&mut traits_only(reset_by_the_peer().await), vectored).await;
        });
    }
}

#[test]
fn a_write_that_fails_on_an_open_write_half_is_an_error() {
    for vectored in [false, true] {
        in_every_mode(5, move || async move {
            let (_r, mut w) = reset_by_the_peer().await.split();
            assert_writes_fail(&mut w, vectored).await;
        });
    }
}

/// Both kinds of write must fail at once: not wait, and not report bytes as written.
async fn assert_writes_are_refused(s: &mut (impl AsyncWrite + Unpin)) {
    let r = once(|cx| Pin::new(&mut *s).poll_write(cx, b"x")).await;
    assert!(matches!(&r, Poll::Ready(Err(e)) if e.kind() == ErrorKind::BrokenPipe), "write: {r:?}");
    let r = once(|cx| Pin::new(&mut *s).poll_write_vectored(cx, &[IoSlice::new(b"x"), IoSlice::new(b"y")])).await;
    assert!(matches!(&r, Poll::Ready(Err(e)) if e.kind() == ErrorKind::BrokenPipe), "write_vectored: {r:?}");
}

#[test]
fn a_write_after_close_is_a_broken_pipe() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|p| read_all(&p)).await;
        let mut s = traits_only(s);
        s.write_all(b"before").await.unwrap();
        s.close().await.unwrap();
        assert_writes_are_refused(&mut s).await;
        assert_eq!(peer.join().unwrap(), b"before");
    });
}

#[test]
fn a_write_after_the_close_of_a_full_socket_is_a_broken_pipe() {
    in_every_mode(10, || async {
        let (go, wait) = mpsc::channel();
        let (s, peer) = connect(move |p| {
            wait.recv().unwrap();
            read_all(&p).len()
        })
        .await;
        let mut s = traits_only(s);
        let n = fill(&mut s).await;
        s.close().await.unwrap();
        assert_writes_are_refused(&mut s).await;
        go.send(()).unwrap();
        assert_eq!(peer.join().unwrap(), n, "what was accepted before the close arrives");
    });
}

#[test]
fn a_write_through_the_half_after_the_close_of_a_full_socket_is_a_broken_pipe() {
    in_every_mode(10, || async {
        let (go, wait) = mpsc::channel();
        let (s, peer) = connect(move |p| {
            wait.recv().unwrap();
            read_all(&p).len()
        })
        .await;
        let (_r, mut w) = s.split();
        let n = fill(&mut w).await;
        w.close().await.unwrap();
        assert_writes_are_refused(&mut w).await;
        go.send(()).unwrap();
        assert_eq!(peer.join().unwrap(), n, "what was accepted before the close arrives");
    });
}

#[test]
fn a_reunited_stream_remembers_the_close_of_a_full_socket() {
    in_every_mode(10, || async {
        let (go, wait) = mpsc::channel();
        let (s, peer) = connect(move |p| {
            wait.recv().unwrap();
            read_all(&p).len()
        })
        .await;
        let (r, mut w) = s.split();
        let n = fill(&mut w).await;
        w.close().await.unwrap();
        let mut s = traits_only(r.reunite(w).unwrap());
        assert_writes_are_refused(&mut s).await;
        go.send(()).unwrap();
        assert_eq!(peer.join().unwrap(), n, "what was accepted before the close arrives");
    });
}

#[test]
fn one_vectored_write_takes_more_than_the_first_slice() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|p| read_all(&p)).await;
        let mut s = traits_only(s);
        let n = s.write_vectored(&[IoSlice::new(b"head "), IoSlice::new(b"and body")]).await.unwrap();
        assert_eq!(n, 13);
        s.close().await.unwrap();
        assert_eq!(peer.join().unwrap(), b"head and body");
    });
}

#[test]
fn the_write_half_hands_on_every_slice_of_a_vectored_write() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|p| read_all(&p)).await;
        let (_r, mut w) = s.split();
        let n = w.write_vectored(&[IoSlice::new(b"head "), IoSlice::new(b"and body")]).await.unwrap();
        assert_eq!(n, 13);
        w.close().await.unwrap();
        assert_eq!(peer.join().unwrap(), b"head and body");
    });
}

#[test]
fn a_partial_vectored_write_reports_what_the_socket_took() {
    in_every_mode(20, || async {
        const N: usize = 16 << 20;
        let (go, wait) = mpsc::channel();
        let (s, peer) = connect(move |p| {
            wait.recv().unwrap();
            read_all(&p)
        })
        .await;
        let mut s = traits_only(s);
        let data = pattern(N, 13);
        let (mut n, mut first) = (0, None);
        while n < N {
            rt2::yield_now().await; // a fresh share, as in `fill`
            match once(|cx| Pin::new(&mut s).poll_write_vectored(cx, &slices(&data[n..]))).await {
                Poll::Ready(r) => n += r.unwrap(),
                Poll::Pending => break,
            }
            first.get_or_insert(n);
        }
        s.close().await.unwrap();
        go.send(()).unwrap();
        let got = peer.join().unwrap();
        assert_eq!(got.len(), n, "the counts add up to what the peer received");
        assert!(got == data[..n], "in order");
        let first = first.unwrap();
        assert!((100_004..N).contains(&first), "a part of the slices, and more than one: {first}");
    });
}

#[test]
fn flush_is_ready_at_once_even_when_the_socket_is_full() {
    in_every_mode(10, || async {
        let (go, wait) = mpsc::channel::<()>();
        let (s, peer) = connect(move |_p| wait.recv()).await;
        let mut s = traits_only(s);
        fill(&mut s).await;
        assert!(matches!(once(|cx| Pin::new(&mut s).poll_flush(cx)).await, Poll::Ready(Ok(()))));
        go.send(()).unwrap();
        peer.join().unwrap().unwrap();
    });
}

#[test]
fn an_empty_write_waits_on_a_full_socket() {
    in_every_mode(10, || async {
        let (go, wait) = mpsc::channel::<()>();
        let (s, peer) = connect(move |_p| wait.recv()).await;
        let mut s = traits_only(s);
        fill(&mut s).await;
        // Unlike the empty read, the empty write goes the way of every write: the socket is known to be full.
        assert!(once(|cx| Pin::new(&mut s).poll_write(cx, &[])).await.is_pending());
        assert!(once(|cx| Pin::new(&mut s).poll_write_vectored(cx, &[])).await.is_pending());
        go.send(()).unwrap();
        peer.join().unwrap().unwrap();
    });
}

#[test]
fn flush_after_close_is_ok() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|p| read_all(&p)).await;
        let (r, mut w) = s.split();
        w.close().await.unwrap();
        assert!(matches!(once(|cx| Pin::new(&mut w).poll_flush(cx)).await, Poll::Ready(Ok(()))));
        let mut s = traits_only(r.reunite(w).unwrap());
        assert!(matches!(once(|cx| Pin::new(&mut s).poll_flush(cx)).await, Poll::Ready(Ok(()))));
        assert!(peer.join().unwrap().is_empty());
    });
}

#[test]
fn a_writer_is_woken_when_the_peer_reads_again() {
    in_every_mode(20, || async {
        const N: usize = 16 << 20;
        let (go, wait) = mpsc::channel();
        let (s, peer) = connect(move |mut p| {
            wait.recv().unwrap();
            let mut got = vec![0u8; N];
            p.read_exact(&mut got).unwrap();
            // Keep the socket open and silent: only room for writing may wake the writer.
            wait.recv().unwrap();
            got
        })
        .await;
        let mut s = traits_only(s);
        let waited = Rc::new(Cell::new(false));
        let w = waited.clone();
        let writer = rt2::spawn(async move {
            let data = pattern(N, 5);
            let mut n = 0;
            while n < N {
                n += poll_fn(|cx| {
                    let r = Pin::new(&mut s).poll_write(cx, &data[n..]);
                    w.set(w.get() || r.is_pending());
                    r
                })
                .await
                .unwrap();
            }
            s
        });
        rt2::sleep(Duration::from_millis(20)).await;
        assert!(waited.get(), "16 MB do not fit into a socket that nobody reads");
        go.send(()).unwrap();
        let s = writer.await;
        go.send(()).unwrap();
        assert!(peer.join().unwrap() == pattern(N, 5));
        drop(s);
    });
}

#[test]
fn a_stream_that_always_has_data_lets_other_tasks_run() {
    in_every_mode(10, || async {
        const N: usize = 64 * 1024;
        let (go, wait) = mpsc::channel::<()>();
        let (s, peer) = connect(move |mut p| {
            p.write_all(&[1; N]).unwrap();
            wait.recv()
        })
        .await;
        rt2::sleep(Duration::from_millis(50)).await; // all of it is in the socket by now
        let mut s = traits_only(s);
        let (turns, done) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
        let (t, d) = (turns.clone(), done.clone());
        let other = rt2::spawn(async move {
            while !d.get() {
                t.set(t.get() + 1);
                rt2::yield_now().await;
            }
        });
        for _ in 0..N / 16 {
            s.read_exact(&mut [0u8; 16]).await.unwrap();
        }
        // 4096 reads are 32 shares of 128.
        let during = turns.get();
        done.set(true);
        other.await;
        assert!(during >= 30, "the other task ran {during} times during 4096 reads");
        go.send(()).unwrap();
        peer.join().unwrap().unwrap();
    });
}

#[test]
fn a_socket_that_always_has_room_lets_other_tasks_run() {
    // One kind of write at a time, so that each is seen to count.
    for vectored in [false, true] {
        in_every_mode(10, move || async move {
            let (s, peer) = connect(|p| read_all(&p)).await;
            let mut s = traits_only(s);
            let (turns, done) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
            let (t, d) = (turns.clone(), done.clone());
            let other = rt2::spawn(async move {
                while !d.get() {
                    t.set(t.get() + 1);
                    rt2::yield_now().await;
                }
            });
            for _ in 0..4096 {
                let n = if vectored { s.write_vectored(&[IoSlice::new(b"x")]).await } else { s.write(b"x").await };
                assert_eq!(n.unwrap(), 1);
            }
            // 4096 writes are 32 shares of 128.
            let during = turns.get();
            done.set(true);
            other.await;
            s.close().await.unwrap();
            assert!(during >= 30, "the other task ran {during} times during 4096 writes");
            assert_eq!(peer.join().unwrap(), [b'x'; 4096]);
        });
    }
}

#[test]
fn one_poll_completes_128_writes_and_the_next_poll_128_more() {
    for vectored in [false, true] {
        in_every_mode(5, move || async move {
            let (s, peer) = connect(|p| read_all(&p)).await;
            let mut s = traits_only(s);
            rt2::yield_now().await; // connecting used a part of this poll's share
            let mut shares = Vec::new();
            // Returns `Pending` only after a write did, so it is the write that has the task polled again.
            poll_fn(|cx| {
                let mut n = 0;
                loop {
                    let s = Pin::new(&mut s);
                    let r = if vectored { s.poll_write_vectored(cx, &[IoSlice::new(b"x")]) } else { s.poll_write(cx, b"x") };
                    match r {
                        Poll::Ready(r) => assert_eq!(r.unwrap(), 1),
                        Poll::Pending => break,
                    }
                    n += 1;
                }
                shares.push(n);
                if shares.len() < 3 { Poll::Pending } else { Poll::Ready(()) }
            })
            .await;
            assert_eq!(shares, [128; 3], "writes in each poll, vectored: {vectored}");
            s.close().await.unwrap();
            assert_eq!(peer.join().unwrap(), [b'x'; 3 * 128]);
        });
    }
}

#[test]
fn the_halves_carry_a_megabyte_each_way_at_the_same_time() {
    in_every_mode(20, || async {
        const N: usize = 1 << 20;
        let (s, peer) = connect(|p| {
            let mut out = p.try_clone().unwrap();
            let sender = std::thread::spawn(move || out.write_all(&pattern(N, 11)).unwrap());
            let got = read_all(&p);
            sender.join().unwrap();
            got
        })
        .await;
        let (mut r, mut w) = s.split();
        let reader = rt2::spawn(async move {
            let mut got = Vec::new();
            r.read_to_end(&mut got).await.unwrap();
            got
        });
        let writer = rt2::spawn(async move {
            w.write_all(&pattern(N, 22)).await.unwrap();
            w.close().await.unwrap();
        });
        writer.await;
        assert!(reader.await == pattern(N, 11));
        assert!(peer.join().unwrap() == pattern(N, 22));
    });
}

#[test]
fn a_waiting_reader_and_a_waiting_writer_are_both_woken() {
    in_every_mode(10, || async {
        const N: usize = 16 << 20;
        let (go, wait) = mpsc::channel();
        let (s, peer) = connect(move |mut p| {
            wait.recv().unwrap();
            p.read_exact(&mut vec![0u8; N]).unwrap();
            wait.recv().unwrap(); // the writer has finished, and the reader still waits
            p.write_all(b"now you").unwrap();
        })
        .await;
        let (mut r, mut w) = s.split();
        let reader = rt2::spawn(async move {
            let mut b = [0u8; 7];
            r.read_exact(&mut b).await.unwrap();
            b
        });
        let waited = Rc::new(Cell::new(false));
        let seen = waited.clone();
        let writer = rt2::spawn(async move {
            let data = vec![9u8; N];
            let mut all = w.write_all(&data);
            poll_fn(|cx| {
                let r = Pin::new(&mut all).poll(cx);
                seen.set(seen.get() || r.is_pending());
                r
            })
            .await
            .unwrap();
            w
        });
        rt2::sleep(Duration::from_millis(20)).await; // both wait by now
        assert!(waited.get(), "16 MB do not fit into a socket that nobody reads");
        go.send(()).unwrap();
        let w = writer.await;
        go.send(()).unwrap();
        assert_eq!(&reader.await, b"now you");
        peer.join().unwrap();
        drop(w);
    });
}

#[test]
fn a_vectored_write_that_waits_is_woken_and_leaves_the_reader_waiting() {
    in_every_mode(20, || async {
        const N: usize = 4 << 20;
        let (go, wait) = mpsc::channel();
        let (s, peer) = connect(move |mut p| {
            let filled = wait.recv().unwrap();
            p.read_exact(&mut vec![0u8; filled]).unwrap();
            let mut got = vec![0u8; N];
            p.read_exact(&mut got).unwrap();
            wait.recv().unwrap(); // the writer has finished, and the reader still waits
            p.write_all(b"now you").unwrap();
            got
        })
        .await;
        let (mut r, mut w) = s.split();
        let filled = fill(&mut w).await;
        let read = Rc::new(Cell::new(false));
        let done = read.clone();
        let reader = rt2::spawn(async move {
            let mut b = [0u8; 7];
            r.read_exact(&mut b).await.unwrap();
            done.set(true);
            b
        });
        rt2::sleep(Duration::from_millis(5)).await; // the reader waits first, so its waker is there to be displaced
        let waited = Rc::new(Cell::new(false));
        let seen = waited.clone();
        let writer = rt2::spawn(async move {
            let data = pattern(N, 17);
            let mut n = 0;
            while n < N {
                n += poll_fn(|cx| {
                    let r = Pin::new(&mut w).poll_write_vectored(cx, &slices(&data[n..]));
                    seen.set(seen.get() || r.is_pending());
                    r
                })
                .await
                .unwrap();
            }
            w
        });
        rt2::sleep(Duration::from_millis(20)).await;
        assert!(waited.get(), "the socket was full");
        go.send(filled).unwrap();
        let w = writer.await;
        rt2::sleep(Duration::from_millis(5)).await;
        assert!(!read.get(), "nothing has been sent to the reader");
        go.send(0).unwrap();
        assert_eq!(&reader.await, b"now you");
        assert!(peer.join().unwrap() == pattern(N, 17));
        drop(w);
    });
}

#[test]
fn dropping_the_write_half_ends_the_stream_and_the_read_half_goes_on() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|mut p| {
            let got = read_all(&p);
            p.write_all(b"still here").unwrap();
            got
        })
        .await;
        let (mut r, mut w) = s.split();
        w.write_all(b"bye").await.unwrap();
        drop(w);
        let mut got = Vec::new();
        r.read_to_end(&mut got).await.unwrap();
        assert_eq!(got, b"still here");
        assert_eq!(peer.join().unwrap(), b"bye");
    });
}

#[test]
fn bytes_read_ahead_survive_the_split_and_the_end_of_the_write_half() {
    for close in [true, false] {
        in_every_mode(5, move || async move {
            let (mut s, peer) = connect(|mut p| {
                p.write_all(b"hello").unwrap();
                read_all(&p)
            })
            .await;
            // Through the trait. Where the runtime reads ahead, it holds the other four bytes from here on.
            AsyncReadExt::read_exact(&mut s, &mut [0u8; 1]).await.unwrap();
            let (mut r, mut w) = s.split();
            let closed = if close {
                w.close().await.unwrap();
                Some(w)
            } else {
                drop(w);
                None
            };
            let mut rest = [0u8; 4];
            r.read_exact(&mut rest).await.unwrap();
            assert_eq!(&rest, b"ello");
            // The read half is still here, so it is the write half that ended the stream.
            assert!(peer.join().unwrap().is_empty());
            drop((r, closed));
        });
    }
}

#[test]
fn the_write_half_works_after_the_read_half_is_gone() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|p| read_all(&p)).await;
        let (r, mut w) = s.split();
        drop(r);
        rt2::sleep(Duration::from_millis(1)).await;
        w.write_all(b"one ").await.unwrap();
        w.flush().await.unwrap();
        w.write_all(b"two").await.unwrap();
        w.close().await.unwrap();
        assert_writes_are_refused(&mut w).await;
        assert_eq!(peer.join().unwrap(), b"one two");
    });
}

#[test]
fn the_socket_closes_when_both_halves_are_gone() {
    for read_half_first in [true, false] {
        in_every_mode(10, move || async move {
            let (s, peer) = connect(|mut p| {
                assert!(read_all(&p).is_empty());
                // Only a closed socket answers bytes with a reset. One that is shut down for writing takes them.
                loop {
                    if let Err(e) = p.write_all(b"anybody?") {
                        break e.kind();
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
            })
            .await;
            let (r, w) = s.split();
            if read_half_first {
                drop(r);
                drop(w);
            } else {
                drop(w);
                drop(r);
            }
            let e = peer.join().unwrap();
            assert!(matches!(e, ErrorKind::BrokenPipe | ErrorKind::ConnectionReset), "{e:?}");
        });
    }
}

#[test]
fn reunite_gives_back_a_stream_that_is_still_open() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|p| {
            let mut out = &p;
            out.write_all(b"hello").unwrap();
            read_all(&p)
        })
        .await;
        let (mut r, mut w) = s.split();
        w.write_all(b"split ").await.unwrap();
        // The rest of "hello" may be read ahead already, and must not be lost.
        r.read_exact(&mut [0u8; 2]).await.unwrap();
        let mut s = traits_only(r.reunite(w).unwrap());
        let mut b = [0u8; 3];
        s.read_exact(&mut b).await.unwrap();
        assert_eq!(&b, b"llo");
        s.write_all(b"whole").await.unwrap();
        s.close().await.unwrap();
        assert_eq!(peer.join().unwrap(), b"split whole");
    });
}

#[test]
fn a_reunited_stream_remembers_its_close() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|p| read_all(&p)).await;
        let (r, mut w) = s.split();
        w.close().await.unwrap();
        let mut s = traits_only(r.reunite(w).unwrap());
        assert_writes_are_refused(&mut s).await;
        assert!(peer.join().unwrap().is_empty());
    });
}

#[test]
fn halves_of_two_streams_do_not_reunite_and_come_back() {
    in_every_mode(5, || async {
        let echo = |mut p: std::net::TcpStream| {
            let mut b = [0u8; 1];
            p.read_exact(&mut b).unwrap();
            p.write_all(&b).unwrap();
        };
        let (a, peer_a) = connect(echo).await;
        let (b, peer_b) = connect(echo).await;
        let (ra, wa) = a.split();
        let (rb, wb) = b.split();
        let e = ra.reunite(wb).err().expect("they belong to two streams");
        assert!(!e.to_string().is_empty());
        let rt2::ReuniteError(ra, wb) = e;
        for (r, w, byte) in [(ra, wa, 1u8), (rb, wb, 2)] {
            let mut s = traits_only(r.reunite(w).unwrap());
            s.write_all(&[byte]).await.unwrap();
            let mut back = [0u8; 1];
            s.read_exact(&mut back).await.unwrap();
            assert_eq!(back, [byte]);
        }
        peer_a.join().unwrap();
        peer_b.join().unwrap();
    });
}

#[test]
fn write_halves_end_their_streams_after_a_reunite_that_failed() {
    in_every_mode(5, || async {
        let (a, peer_a) = connect(|p| read_all(&p)).await;
        let (b, peer_b) = connect(|p| read_all(&p)).await;
        let (ra, wa) = a.split();
        let (rb, wb) = b.split();
        let rt2::ReuniteError(ra, wb) = ra.reunite(wb).err().expect("they belong to two streams");
        drop(wa);
        drop(wb);
        // Both read halves are still here, so only the write halves can have ended the streams.
        assert!(peer_a.join().unwrap().is_empty());
        assert!(peer_b.join().unwrap().is_empty());
        drop((ra, rb));
    });
}

thread_local! {
    /// The write half that [`DropsTheWriteHalf`] owns. A waker must be `Send`, and a half is not.
    static OWNED: RefCell<Option<WriteHalf>> = const { RefCell::new(None) };
}

struct DropsTheWriteHalf;

impl Wake for DropsTheWriteHalf {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        drop(OWNED.take());
    }
}

#[test]
fn a_waker_may_drop_the_write_half_during_a_read() {
    in_every_mode(5, || async {
        let (s, peer) = connect(|mut p| {
            p.write_all(&[1; 200]).unwrap();
            read_all(&p)
        })
        .await;
        let (mut r, w) = s.split();
        rt2::sleep(Duration::from_millis(20)).await; // all 200 bytes are in the socket by now
        OWNED.set(Some(w));
        let waker = Waker::from(Arc::new(DropsTheWriteHalf));
        // The share ends after 128 reads of one poll. The next one wakes its waker while the stream is borrowed.
        let reads = poll_fn(|_| {
            let mut cx = Context::from_waker(&waker);
            let mut n = 0;
            while let Poll::Ready(r) = Pin::new(&mut r).poll_read(&mut cx, &mut [0u8; 1]) {
                assert_eq!(r.unwrap(), 1);
                n += 1;
            }
            Poll::Ready(n)
        })
        .await;
        assert!(reads <= 128, "{reads} reads in one poll");
        assert!(OWNED.with_borrow(Option::is_none), "the waker ran");
        let mut rest = Vec::new();
        rt2::yield_now().await;
        while rest.len() < 200 - reads {
            let mut b = [0u8; 64];
            let n = r.read(&mut b).await.unwrap();
            assert!(n > 0, "the stream is still open");
            rest.extend_from_slice(&b[..n]);
        }
        drop(r);
        assert!(peer.join().unwrap().is_empty(), "the socket closes with the last half");
    });
}

#[test]
fn the_halves_know_their_addresses() {
    with_timeout(5, || {
        Runtime::new().block_on(async {
            let (s, peer) = connect(|p| (p.peer_addr().unwrap(), p.local_addr().unwrap())).await;
            let (r, w) = s.split();
            w.set_nodelay(true).unwrap();
            let (local, remote) = peer.join().unwrap();
            assert_eq!((r.local_addr().unwrap(), r.peer_addr().unwrap()), (local, remote));
            assert_eq!((w.local_addr().unwrap(), w.peer_addr().unwrap()), (local, remote));
        });
    });
}

#[test]
fn set_nodelay_through_the_write_half_reaches_the_socket() {
    in_every_mode(5, || async {
        let (go, wait) = mpsc::channel::<()>();
        let (s, peer) = connect(move |_p| wait.recv()).await;
        let (r, w) = s.split();
        // `nodelay` asks the kernel, so it sees what `set_nodelay` did to the socket and not what it was told.
        for on in [true, false, true] {
            w.set_nodelay(on).unwrap();
            assert_eq!(w.nodelay().unwrap(), on);
        }
        let s = r.reunite(w).unwrap();
        s.set_nodelay(false).unwrap();
        let (r, w) = s.split();
        assert!(!w.nodelay().unwrap(), "the whole stream and the half set the same socket");
        go.send(()).unwrap();
        peer.join().unwrap().unwrap();
        drop((r, w));
    });
}

/// A joined stream as two halves in two tasks: the replies arrive in order, and dropping the write half ends the stream
/// behind the last of them.
#[test]
fn the_halves_of_a_joined_stream_answer_in_order_and_end_behind_the_last_reply() {
    in_every_mode(20, || async {
        const N: usize = 64 * 3000;
        let (mut s, peer) = connect(|mut p| {
            p.write_all(&pattern(N, 5)).unwrap();
            p.shutdown(std::net::Shutdown::Write).unwrap();
            read_all(&p)
        })
        .await;
        s.set_join_replies(true);
        let (mut r, mut w) = s.split();
        let (tx, mut rx) = rt2::channel::<[u8; 64]>(8);
        let writer = rt2::spawn(async move {
            while let Some(b) = rx.recv().await {
                w.write_all(&b).await.unwrap();
            }
        });
        let mut b = [0u8; 64];
        while r.read_exact(&mut b).await.is_ok() {
            let mut next = b;
            while let Err(rt2::TrySendError::Full(back)) = tx.try_send(next) {
                next = back;
                rt2::yield_now().await;
            }
        }
        drop(tx);
        writer.await;
        assert!(peer.join().unwrap() == pattern(N, 5));
    });
}

/// `close` through the trait sends what a joined stream kept, then ends the write side.
#[test]
fn close_sends_the_kept_replies_of_a_joined_stream_first() {
    in_every_mode(10, || async {
        let (mut s, peer) = connect(|mut p| {
            p.write_all(&pattern(8 * 64, 3)).unwrap();
            read_all(&p)
        })
        .await;
        s.set_join_replies(true);
        rt2::sleep(Duration::from_millis(50)).await;
        let mut s = traits_only(s);
        let mut b = [0u8; 64];
        for _ in 0..3 {
            s.read_exact(&mut b).await.unwrap();
            s.write_all(&b).await.unwrap();
        }
        s.close().await.unwrap();
        assert!(peer.join().unwrap() == pattern(3 * 64, 3));
    });
}
