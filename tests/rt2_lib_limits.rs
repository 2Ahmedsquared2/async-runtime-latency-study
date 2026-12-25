//! What a broken or hostile server can do to the ordinary libraries on `rt2` sockets (`--features rt2-hyper`): heads
//! that never end, frames and answers that make no sense, silence inside a TLS handshake, a wait given up in the
//! middle of a frame. Each has to end in an error or a time limit, with a bounded amount of memory.
#![cfg(feature = "rt2-hyper")]

#[path = "common/lib_servers.rs"]
mod servers;

use async_runtime_latency::rt2::{self, hyper_io::HyperIo, timeout, TcpStream};
use async_tungstenite::tungstenite::{Error as WsError, Message};
use async_tungstenite::{client_async, WebSocketStream};
use futures_util::StreamExt;
use http_body_util::{BodyExt, Empty};
use hyper::body::Bytes;
use hyper::Request;
use rustls::pki_types::ServerName;
use servers::{client_tls, frame, in_every_mode, request_head, ws_handshake, ws_sends, Conn, Server, PING, TEXT};
use std::error::Error;
use std::io::{ErrorKind, Read, Write};
use std::time::Duration;

const MS: Duration = Duration::from_millis(1);

/// A server that never stops: far more than the kernel holds between the two ends.
const FLOOD: usize = 64 << 20;
/// What the kernel may hold (some megabytes) and what a library may take before it gives up. A client that has no limit
/// takes all of [`FLOOD`].
const BOUNDED: usize = 16 << 20;

/// Writes `unit` again and again until the client is gone. Returns how much went out: the client cannot hold more.
fn flood(c: &mut Conn, unit: &[u8]) -> usize {
    let many = unit.repeat(16_384_usize.div_ceil(unit.len()));
    let mut sent = 0;
    while sent < FLOOD && c.write_all(&many).is_ok() {
        sent += many.len();
    }
    sent
}

/// Reads until the client is gone. A client that keeps the connection fails this, because no read waits for ever.
fn until_gone(c: &mut Conn) {
    loop {
        match c.read(&mut [0; 4096]) {
            Ok(0) => return,
            Ok(_) => {}
            Err(e) => {
                // Under TLS the end of a client that says no goodbye is `UnexpectedEof`.
                assert!(matches!(e.kind(), ErrorKind::ConnectionReset | ErrorKind::UnexpectedEof), "the client did not close: {e}");
                return;
            }
        }
    }
}

/// One GET, with the whole answer. The connection and its task are gone when this returns.
async fn get(stream: TcpStream) -> Result<Bytes, hyper::Error> {
    let (mut sender, connection) = hyper::client::conn::http1::handshake(HyperIo::new(stream)).await?;
    let connection = rt2::spawn(connection);
    let request = Request::get("/").header(hyper::header::HOST, "localhost").body(Empty::<Bytes>::new()).unwrap();
    let out = match sender.send_request(request).await {
        Ok(response) => response.into_body().collect().await.map(|b| b.to_bytes()),
        Err(e) => Err(e),
    };
    drop(sender);
    let _ = connection.await;
    out
}

/// Answers a request with `head`, and then with `unit` without end.
fn http_flood(head: &'static str, unit: &'static str) -> Server<usize> {
    Server::start(false, move |mut c| {
        request_head(&mut c).unwrap().expect("a request");
        c.write_all(head.as_bytes()).unwrap();
        flood(&mut c, unit.as_bytes())
    })
}

#[test]
fn an_http_answer_whose_head_never_ends_is_an_error() {
    in_every_mode(20, || async {
        for (what, unit) in [("many headers", "x-one-more: yes\r\n"), ("one long header", "aaaaaaaaaaaaaaaa")] {
            let server = http_flood("HTTP/1.1 200 OK\r\nx: ", unit);
            let e = get(server.connect().await).await.unwrap_err();
            assert_eq!(e.to_string(), "message head is too large", "{what}");
            let sent = server.join();
            println!("{what}: {sent} bytes went out, {e:?}");
            assert!(sent < BOUNDED, "{what}: the client took up to {sent} bytes");
        }
    });
}

#[test]
fn a_chunked_body_whose_framing_never_ends_is_an_error() {
    in_every_mode(20, || async {
        const CHUNKED: &str = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
        for (what, start, unit) in [("chunk extension", "5;", "aaaaaaaaaaaaaaaa"), ("trailers", "0\r\n", "x-one-more: yes\r\n"), ("one long trailer", "0\r\nx: ", "aaaaaaaaaaaaaaaa")] {
            let head: &'static str = Box::leak(format!("{CHUNKED}{start}").into_boxed_str());
            let server = http_flood(head, unit);
            let e = get(server.connect().await).await.unwrap_err();
            let sent = server.join();
            println!("{what}: {sent} bytes went out, {e:?}");
            assert!(sent < BOUNDED, "{what}: the client took up to {sent} bytes, {e:?}");
        }
    });
}

#[test]
fn an_http_answer_that_makes_no_sense_is_an_error() {
    in_every_mode(20, || async {
        for answer in [
            "SSH-2.0-server\r\n\r\n",
            "HTTP/1.1 abc OK\r\n\r\n",
            "HTTP/1.1 200 OK\r\nno colon\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 6\r\n\r\nhellos",
            "HTTP/1.1 200 OK\r\nContent-Length: -5\r\n\r\nhello",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\nhello\r\n0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n11111111111111111\r\nhello",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhelloXX0\r\n\r\n",
        ] {
            let server = Server::start(false, move |mut c| {
                request_head(&mut c).unwrap().expect("a request");
                c.write_all(answer.as_bytes()).unwrap();
                until_gone(&mut c);
            });
            let out = get(server.connect().await).await;
            assert!(out.is_err(), "{answer:?} gave {out:?}");
            server.join();
        }
    });
}

#[test]
fn a_websocket_handshake_answer_whose_head_never_ends_is_an_error() {
    in_every_mode(20, || async {
        for (what, unit) in [("many headers", "x-one-more: yes\r\n"), ("one long header", "aaaaaaaaaaaaaaaa")] {
            let server = http_flood("HTTP/1.1 101 Switching Protocols\r\nx: ", unit);
            let e = client_async("ws://localhost/", server.connect().await).await.err().expect("no end of the head");
            assert!(!matches!(e, WsError::Io(_)), "{what}: {e:?}");
            let sent = server.join();
            println!("{what}: {sent} bytes went out, {e:?}");
            assert!(sent < BOUNDED, "{what}: the client took up to {sent} bytes, {e:?}");
        }
    });
}

async fn websocket(stream: TcpStream) -> WebSocketStream<TcpStream> {
    client_async("ws://localhost/", stream).await.unwrap().0
}

#[test]
fn a_websocket_frame_that_makes_no_sense_ends_the_connection() {
    in_every_mode(20, || async {
        let long_ping = frame(true, PING, &[0; 126]);
        let broken: [(&str, &[u8]); 10] = [
            ("an opcode that does not exist", &[0x83, 0]),
            ("a reserved bit", &[0xc1, 1, b'a']),
            ("a mask from the server", &[0x81, 0x81, 1, 2, 3, 4, b'a']),
            ("a ping that is too long", &long_ping),
            ("a ping in pieces", &[0x09, 0]),
            ("a continuation of nothing", &[0x80, 1, b'a']),
            ("a new message inside another", &[0x01, 1, b'a', 0x81, 1, b'b']),
            ("text that is not UTF-8", &[0x81, 1, 0xff]),
            ("half a close code", &[0x88, 1, 3]),
            ("a length above 2^63", &[0x82, 127, 0x80, 0, 0, 0, 0, 0, 0, 0]),
        ];
        for (what, bytes) in broken {
            let server = ws_sends(bytes.to_vec());
            let mut ws = websocket(server.connect().await).await;
            match timeout(5_000 * MS, ws.next()).await.expect(what) {
                Some(Err(e)) => assert!(!matches!(e, WsError::Io(_) | WsError::ConnectionClosed), "{what}: {e:?}"),
                other => panic!("{what}: {other:?}"),
            }
            drop(ws);
            server.join();
        }
    });
}

/// `next` in a time limit that passes again and again while a frame comes in byte by byte.
#[test]
fn a_read_given_up_in_the_middle_of_a_frame_loses_nothing() {
    in_every_mode(20, || async {
        for over_tls in [false, true] {
            let wanted = [Message::text("first ".repeat(5)), Message::text("second"), Message::text("third")];
            let server = Server::start(over_tls, |mut c| {
                ws_handshake(&mut c);
                let second = [frame(false, TEXT, b"sec"), frame(true, 0, b"ond")].concat();
                for b in [frame(true, TEXT, "first ".repeat(5).as_bytes()), second, frame(true, TEXT, b"third")].concat() {
                    c.write_all(&[b]).unwrap();
                    std::thread::sleep(2 * MS);
                }
                until_gone(&mut c);
            });
            let (mut got, mut given_up) = (Vec::new(), 0);
            macro_rules! read_all {
                ($stream:expr) => {{
                    let (mut ws, _) = client_async("ws://localhost/", $stream).await.unwrap();
                    while got.len() < wanted.len() {
                        match timeout(MS, ws.next()).await {
                            Ok(m) => got.push(m.expect("the end").unwrap()),
                            Err(_) => given_up += 1,
                        }
                    }
                }};
            }
            if over_tls {
                read_all!(server.connect_tls().await);
            } else {
                read_all!(server.connect().await);
            }
            assert_eq!(got, wanted);
            assert!(given_up > 10, "the limit passed {given_up} times only");
            server.join();
        }
    });
}

async fn tls_error(server: &Server<usize>) -> std::io::Error {
    let name = ServerName::try_from("localhost").unwrap();
    client_tls().connect(name, server.connect().await).await.err().expect("a TLS connection with no TLS server")
}

#[test]
fn a_peer_that_goes_silent_in_the_tls_handshake_is_given_up() {
    in_every_mode(20, || async {
        // Nothing at all, and the start of a record.
        for start in [&[][..], &[0x16, 3, 3, 0x40, 0, 2]] {
            let server = Server::start(false, move |mut c| {
                assert!(c.read(&mut [0; 4096]).unwrap() > 0);
                c.write_all(start).unwrap();
                until_gone(&mut c);
            });
            let name = ServerName::try_from("localhost").unwrap();
            assert!(timeout(50 * MS, client_tls().connect(name, server.connect().await)).await.is_err());
            // The connection went with the wait: the server sees its end.
            server.join();
        }
    });
}

#[test]
fn a_tls_handshake_that_makes_no_sense_or_is_cut_is_an_error() {
    in_every_mode(20, || async {
        // A handshake message of 16 MB announced, in one record after another.
        let too_long = Server::start(false, |mut c| {
            c.write_all(&[&[0x16, 3, 3, 0x10, 0, 2, 0xff, 0xff, 0xff][..], &[0; 4092]].concat()).unwrap();
            flood(&mut c, &[&[0x16, 3, 3, 0x10, 0][..], &[0; 4096]].concat())
        });
        let e = tls_error(&too_long).await;
        assert_eq!(e.kind(), ErrorKind::InvalidData, "{e}");
        let sent = too_long.join();
        assert!(sent < BOUNDED, "the client took up to {sent} bytes");

        let not_tls = Server::start(false, |mut c| {
            c.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").unwrap();
            until_gone(&mut c);
            0
        });
        let e = tls_error(&not_tls).await;
        assert!(e.kind() == ErrorKind::InvalidData && e.get_ref().is_some_and(|e| <dyn Error>::is::<rustls::Error>(e)), "{e:?}");
        not_tls.join();

        let ended = Server::start(false, |mut c| {
            assert!(c.read(&mut [0; 4096]).unwrap() > 0);
            0
        });
        assert_eq!(tls_error(&ended).await.kind(), ErrorKind::UnexpectedEof);
        ended.join();

        // Closed with the client's bytes unread, which resets the connection.
        let reset = Server::start(false, |c| c.tcp().peek(&mut [0; 1]).unwrap());
        assert_eq!(tls_error(&reset).await.kind(), ErrorKind::ConnectionReset);
        reset.join();
    });
}
