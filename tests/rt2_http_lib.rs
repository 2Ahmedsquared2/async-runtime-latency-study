//! HTTP/1.1 through `hyper`, unchanged, on `rt2` sockets (`--features rt2-hyper`), plain and through `futures-rustls`.
//! The only glue is `rt2::hyper_io::HyperIo`. The servers are blocking ones on `std` threads (`common/lib_servers.rs`).
#![cfg(feature = "rt2-hyper")]

#[path = "common/lib_servers.rs"]
mod servers;
#[allow(dead_code)]
#[path = "../examples/rt2_http_price.rs"]
mod http_price;

use async_runtime_latency::rt2::{self, hyper_io::HyperIo, JoinHandle};
use futures_util::io::{AsyncRead, AsyncWrite};
use http_body_util::{BodyExt, Empty};
use hyper::body::{Bytes, Incoming};
use hyper::client::conn::http1::{self, SendRequest};
use hyper::{Request, Response};
use servers::{in_every_mode, pattern};
use std::error::Error;
use std::io::{self, ErrorKind};

type Sender = SendRequest<Empty<Bytes>>;

/// hyper's handshake, with the connection in a task of its own.
async fn open<S: AsyncRead + AsyncWrite + Unpin + 'static>(stream: S) -> (Sender, JoinHandle<hyper::Result<()>>) {
    let (sender, connection) = http1::handshake(HyperIo::new(stream)).await.unwrap();
    (sender, rt2::spawn(connection))
}

async fn get(sender: &mut Sender, path: &str) -> hyper::Result<Response<Incoming>> {
    let request = Request::get(path).header(hyper::header::HOST, "localhost").body(Empty::new()).unwrap();
    sender.ready().await?;
    sender.send_request(request).await
}

async fn get_body(sender: &mut Sender, path: &str) -> Bytes {
    let response = get(sender, path).await.unwrap();
    assert_eq!(response.status(), 200);
    response.into_body().collect().await.unwrap().to_bytes()
}

/// Bodies of sizes around the 16 KB that `HyperIo` reads at once, and well above.
const SIZES: [usize; 7] = [0, 1, 5_000, 16_383, 16_384, 16_385, 1_000_000];

async fn bodies(sender: &mut Sender) {
    for kind in ["length", "chunked"] {
        for n in SIZES {
            let body = get_body(sender, &format!("/{kind}/{n}")).await;
            assert!(body == pattern(n), "{kind}: {} bytes for {n}, or not the same ones", body.len());
        }
    }
}

#[test]
fn a_body_with_a_length_and_a_chunked_one_arrive_whole() {
    in_every_mode(20, || async {
        let server = servers::http(false);
        let (mut sender, connection) = open(server.connect().await).await;
        bodies(&mut sender).await;
        drop(sender);
        connection.await.unwrap();
        let end = server.join();
        end.stream.unwrap();
        assert_eq!(end.paths.len(), 2 * SIZES.len());
    });
}

#[test]
fn a_hundred_requests_use_one_connection() {
    in_every_mode(20, || async {
        let server = servers::http(false);
        let (mut sender, connection) = open(server.connect().await).await;
        for i in 0..100 {
            assert!(get_body(&mut sender, &format!("/length/{i}")).await == pattern(i));
        }
        drop(sender);
        connection.await.unwrap();
        // The server takes one connection and no second one.
        let end = server.join();
        end.stream.unwrap();
        assert_eq!(end.paths, (0..100).map(|i| format!("/length/{i}")).collect::<Vec<_>>());
    });
}

#[test]
fn a_body_that_is_cut_is_an_error() {
    in_every_mode(10, || async {
        let server = servers::http(false);
        let (mut sender, connection) = open(server.connect().await).await;
        let response = get(&mut sender, "/cut").await.unwrap();
        assert_eq!(response.headers()["content-length"], "100");
        let e = response.into_body().collect().await.unwrap_err();
        let cause = e.source().and_then(|s| s.downcast_ref::<io::Error>()).map(io::Error::kind);
        assert_eq!(cause, Some(ErrorKind::UnexpectedEof), "{e:?}");
        drop(sender);
        // hyper gives the error to the reader of the body. Here it only matters that the connection ends.
        let _ = connection.await;
        server.join();
    });
}

#[test]
fn a_connection_that_closes_before_the_answer_is_an_error() {
    in_every_mode(10, || async {
        let server = servers::http(false);
        let (mut sender, connection) = open(server.connect().await).await;
        let e = get(&mut sender, "/none").await.unwrap_err();
        assert!(e.is_incomplete_message(), "{e:?}");
        drop(sender);
        let _ = connection.await;
        server.join();
    });
}

/// The connection future is done but not dropped, so the socket is open: the end that the server sees can only come
/// from hyper's own shutdown through `HyperIo`.
async fn hypers_shutdown_reaches_the_server<S: AsyncRead + AsyncWrite + Unpin>(stream: S, server: servers::Server<servers::HttpEnd>) {
    let (mut sender, connection) = http1::handshake(HyperIo::new(stream)).await.unwrap();
    let mut connection = std::pin::pin!(connection);
    let work = async {
        let body = get_body(&mut sender, "/length/10").await;
        drop(sender);
        body
    };
    let (done, body) = futures_util::future::join(connection.as_mut(), work).await;
    done.unwrap();
    assert!(body == pattern(10));
    server.join().stream.unwrap();
}

#[test]
fn hyper_ends_the_stream_when_no_more_requests_can_come() {
    in_every_mode(20, || async {
        let server = servers::http(false);
        hypers_shutdown_reaches_the_server(server.connect().await, server).await;
    });
}

#[test]
fn bodies_and_the_shutdown_over_tls() {
    in_every_mode(20, || async {
        let server = servers::http(true);
        let (mut sender, connection) = open(server.connect_tls().await).await;
        bodies(&mut sender).await;
        drop(sender);
        connection.await.unwrap();
        server.join().stream.unwrap();

        let server = servers::http(true);
        hypers_shutdown_reaches_the_server(server.connect_tls().await, server).await;
    });
}

#[test]
fn the_price_example_gives_up_on_a_body_without_end() {
    use http_body_util::Full;
    let read = |len| rt2::Runtime::new().block_on(http_price::read_body(Full::new(Bytes::from(vec![b'x'; len]))));
    assert_eq!(read(1 << 20).unwrap().len(), 1 << 20);
    assert!(read((1 << 20) + 1).unwrap_err().is::<http_body_util::LengthLimitError>());
}
