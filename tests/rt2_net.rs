//! Socket tests for the `rt2` runtime (`--features rt2`).
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, Config, Idle, Runtime, TcpListener, TcpStream};
use std::time::Duration;

fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(secs)).expect("rt2 net test timed out")
}

fn rt(idle: Idle) -> Runtime {
    Runtime::with_config(Config { idle, pin_core: None, prewake_us: 300 })
}

async fn echo_round_trip() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    rt2::spawn(async move {
        let (mut server, _) = listener.accept().await.unwrap();
        server.set_nodelay(true).unwrap();
        let mut buf = [0u8; 64];
        server.read_exact(&mut buf).await.unwrap();
        server.write_all(&buf).await.unwrap();
    });
    let mut client = TcpStream::connect(addr).await.unwrap();
    client.set_nodelay(true).unwrap();
    let out = [7u8; 64];
    client.write_all(&out).await.unwrap();
    let mut inn = [0u8; 64];
    client.read_exact(&mut inn).await.unwrap();
    assert_eq!(inn, out);
}

#[test]
fn echo_round_trip_never_park() {
    with_timeout(5, || rt(Idle::NeverPark).block_on(echo_round_trip()));
}

#[test]
fn echo_round_trip_park() {
    with_timeout(5, || rt(Idle::Park).block_on(echo_round_trip()));
}

#[test]
fn partial_reads_and_writes_one_megabyte() {
    with_timeout(10, || {
        rt(Idle::NeverPark).block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            rt2::spawn(async move {
                let (mut server, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 1_048_576];
                server.read_exact(&mut buf).await.unwrap();
                server.write_all(&buf).await.unwrap();
            });
            let mut client = TcpStream::connect(addr).await.unwrap();
            let out = vec![9u8; 1_048_576];
            client.write_all(&out).await.unwrap();
            let mut inn = vec![0u8; 1_048_576];
            client.read_exact(&mut inn).await.unwrap();
            assert_eq!(inn, out);
        });
    });
}

#[test]
fn read_exact_reports_eof() {
    with_timeout(5, || {
        rt(Idle::Park).block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            rt2::spawn(async move {
                let (server, _) = listener.accept().await.unwrap();
                drop(server);
            });
            let mut client = TcpStream::connect(addr).await.unwrap();
            let mut buf = [0u8; 8];
            let err = client.read_exact(&mut buf).await.expect_err("EOF must be an error");
            assert_eq!(err.kind(), std::io::ErrorKind::UnexpectedEof);
        });
    });
}

#[test]
fn peer_close_gives_an_error_not_a_hang() {
    with_timeout(5, || {
        rt(Idle::NeverPark).block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let server = rt2::spawn(async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 16];
                stream.read_exact(&mut buf).await
            });
            let client = TcpStream::connect(addr).await.unwrap();
            drop(client);
            let result = server.await;
            assert!(result.is_err(), "peer close must surface as an error, got {result:?}");
        });
    });
}
