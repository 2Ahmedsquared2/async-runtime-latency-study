//! What the guide says about a deadline and the share of 128 calls (`--features rt2`): a sleep that is due still
//! answers `Pending` once its task has used the share of this poll. So a `select` that polls a busy stream first
//! never sees the deadline, and one that polls the sleep first does.
#![cfg(feature = "rt2")]

#[path = "common/lib_servers.rs"]
mod servers;

use async_runtime_latency::rt2::{self, TcpStream};
use futures_util::future::{select, Either};
use servers::in_every_mode;
use std::cell::Cell;
use std::io::Write;
use std::pin::pin;
use std::sync::mpsc;
use std::time::Duration;
use tokio::sync::oneshot;

/// 32 shares when it is read a byte at a time: four reads from the runtime's buffer count as one of the 128 calls.
const N: usize = 32 * 512;

/// A stream with `N` bytes waiting in it, and what ends the thread that holds the other end open.
async fn full_stream() -> (TcpStream, impl FnOnce()) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (go, wait) = mpsc::channel::<()>();
    let (written, all_there) = oneshot::channel();
    let peer = std::thread::spawn(move || {
        let mut p = listener.accept().unwrap().0;
        p.write_all(&[1; N]).unwrap();
        written.send(()).unwrap();
        let _ = wait.recv();
    });
    let s = TcpStream::connect(addr).await.unwrap();
    all_there.await.unwrap();
    rt2::yield_now().await; // the reading starts with a whole share
    (s, move || {
        go.send(()).unwrap();
        peer.join().unwrap();
    })
}

/// Reads the `N` bytes one at a time and counts them. `pause` blocks the thread after each byte, as slow work would.
async fn read_all(s: &mut TcpStream, read: &Cell<usize>, pause: Duration) {
    while read.get() < N {
        assert_eq!(s.read(&mut [0u8; 1]).await.unwrap(), 1);
        read.set(read.get() + 1);
        if !pause.is_zero() {
            std::thread::sleep(pause);
        }
    }
}

#[test]
fn a_deadline_polled_after_a_busy_stream_does_not_end_the_reading() {
    in_every_mode(10, || async {
        let (mut s, done) = full_stream().await;
        let read = Cell::new(0);
        // The sleep is due from the first poll on, and it is the second of the two.
        let reading = pin!(read_all(&mut s, &read, Duration::ZERO));
        let deadline = pin!(rt2::sleep(Duration::ZERO));
        let reading_ended = matches!(select(reading, deadline).await, Either::Left(_));
        assert!(reading_ended, "the sleep ended first, after {} of {N} reads", read.get());
        assert_eq!(read.get(), N);
        done();
    });
}

#[test]
fn a_deadline_polled_first_ends_the_reading_of_a_busy_stream() {
    in_every_mode(10, || async {
        let (mut s, done) = full_stream().await;
        let read = Cell::new(0);
        // Reading everything takes 32 polls of 25 ms and more. The deadline comes during the first few.
        let deadline = pin!(rt2::sleep(Duration::from_millis(20)));
        let reading = pin!(read_all(&mut s, &read, Duration::from_micros(50)));
        let deadline_ended = matches!(select(deadline, reading).await, Either::Left(_));
        assert!(deadline_ended, "the reading ended first");
        // The first poll takes a whole share.
        assert!((128..N).contains(&read.get()), "{} reads", read.get());
        done();
    });
}
