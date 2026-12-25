//! What a broken or hostile server can do to the ordinary libraries on `rt2` sockets (`--features rt2-hyper`): heads
//! that never end, frames and answers that make no sense or are cut, bad certificates, silence inside a TLS handshake, a
//! wait given up in the middle of a frame. Each has to end in an error or a time limit, with a bounded amount of memory.
//! Where a library accepts what a strict client would refuse, the test holds what it does with it.
#![cfg(feature = "rt2-hyper")]

#[path = "common/lib_servers.rs"]
mod servers;

use async_runtime_latency::rt2::{self, hyper_io::HyperIo, timeout, TcpStream};
use async_tungstenite::tungstenite::error::ProtocolError;
use async_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use async_tungstenite::tungstenite::protocol::CloseFrame;
use async_tungstenite::tungstenite::{Error as WsError, Message};
use async_tungstenite::{client_async, WebSocketStream};
use futures_util::io::{AsyncRead, AsyncWrite};
use futures_util::StreamExt;
use http_body_util::{BodyExt, Empty};
use hyper::body::Bytes;
use hyper::{Request, Response};
use rustls::pki_types::ServerName;
use servers::{client_frame, client_tls, frame, in_every_mode, request_head, ws_answer, ws_handshake, Bad, Conn, Server, CLOSE, PING, TEXT};
use std::error::Error;
use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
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

/// Reads until the client is gone, and returns how many bytes still came. A client that keeps the connection fails this,
/// because no read waits for ever.
fn until_gone(c: &mut Conn) -> usize {
    let mut more = 0;
    loop {
        match c.read(&mut [0; 4096]) {
            Ok(0) => return more,
            Ok(n) => more += n,
            Err(e) => {
                // Under TLS the end of a client that says no goodbye is `UnexpectedEof`.
                assert!(matches!(e.kind(), ErrorKind::ConnectionReset | ErrorKind::UnexpectedEof), "the client did not close: {e}");
                return more;
            }
        }
    }
}

/// One GET, with the whole answer. The connection and its task are gone when this returns.
async fn get<S: AsyncRead + AsyncWrite + Unpin + 'static>(stream: S) -> Result<Response<Bytes>, hyper::Error> {
    let (mut sender, connection) = hyper::client::conn::http1::handshake(HyperIo::new(stream)).await?;
    let connection = rt2::spawn(connection);
    let request = Request::get("/").header(hyper::header::HOST, "localhost").body(Empty::<Bytes>::new()).unwrap();
    let out = match sender.send_request(request).await {
        Ok(response) => {
            let (head, body) = response.into_parts();
            body.collect().await.map(|b| Response::from_parts(head, b.to_bytes()))
        }
        Err(e) => Err(e),
    };
    drop(sender);
    let _ = connection.await;
    out
}

/// The kind of the read error behind an error of `hyper`, if there is one.
fn cause(e: &hyper::Error) -> Option<ErrorKind> {
    e.source().and_then(|s| s.downcast_ref::<io::Error>()).map(io::Error::kind)
}

/// Answers one request with these bytes, in one piece or byte by byte. With `ends` the server's side ends after them.
/// The connection stays open until the client has gone.
fn http_answers(answer: &'static [u8], slowly: bool, ends: bool) -> Server<usize> {
    Server::start(false, move |mut c| {
        request_head(&mut c).unwrap().expect("a request");
        for piece in answer.chunks(if slowly { 1 } else { answer.len() }) {
            c.write_all(piece).unwrap();
            if slowly {
                std::thread::sleep(MS / 20);
            }
        }
        if ends {
            c.end();
        }
        until_gone(&mut c)
    })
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
            // A limit, and not a connection that ended because the server gave up on a client that reads no more.
            assert_eq!(cause(&e), Some(ErrorKind::InvalidData), "{what}: {e:?}");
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
            let server = http_answers(answer.as_bytes(), false, false);
            let out = get(server.connect().await).await;
            assert!(out.is_err(), "{answer:?} gave {out:?}");
            server.join();
        }
    });
}

#[test]
fn an_http_answer_that_is_cut_is_an_error() {
    in_every_mode(20, || async {
        let server = http_answers(b"HTTP/1.1 200 OK\r\nContent-Le", false, true);
        let e = get(server.connect().await).await.unwrap_err();
        assert!(e.is_incomplete_message(), "in the head: {e:?}");
        server.join();
        for (what, answer) in [
            ("between chunks", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n"),
            ("inside a chunk", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nab"),
        ] {
            let server = http_answers(answer.as_bytes(), false, true);
            let e = get(server.connect().await).await.unwrap_err();
            assert_eq!(cause(&e), Some(ErrorKind::UnexpectedEof), "{what}: {e:?}");
            server.join();
        }
    });
}

/// `hyper` accepts all three. What it does with them is in the guide.
#[test]
fn a_length_beside_chunks_is_dropped_and_another_coding_is_not_undone() {
    in_every_mode(20, || async {
        for (answer, codings, body, ends) in [
            ("HTTP/1.1 200 OK\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n", "chunked", "hello", false),
            ("HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip, chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n", "gzip, chunked", "hello", false),
            // `chunked` is not the last coding: the body is all that comes until the connection ends.
            ("HTTP/1.1 200 OK\r\nContent-Length: 1\r\nTransfer-Encoding: chunked, gzip\r\n\r\n5\r\nhello\r\n0\r\n\r\n", "chunked, gzip", "5\r\nhello\r\n0\r\n\r\n", true),
        ] {
            let server = http_answers(answer.as_bytes(), false, ends);
            let r = get(server.connect().await).await.unwrap();
            // Not the one byte of the length. And "hello" is not gzip, so nobody tried to unpack it.
            assert_eq!(r.body(), body, "{answer:?}");
            assert_eq!(r.headers().get("content-length"), None, "{answer:?}");
            assert_eq!(r.headers()["transfer-encoding"], codings);
            server.join();
        }
    });
}

/// `hyper` goes by the last `Transfer-Encoding` line, `get` gives the first. Only `get_all` shows that there are two.
#[test]
fn a_transfer_encoding_on_two_lines_looks_chunked_to_a_program_that_asks_for_one() {
    in_every_mode(20, || async {
        let server = http_answers(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nTransfer-Encoding: gzip\r\n\r\n5\r\nhello\r\n0\r\n\r\n", false, true);
        let r = get(server.connect().await).await.unwrap();
        // Read until the connection ended, chunk sizes included.
        assert_eq!(r.body(), "5\r\nhello\r\n0\r\n\r\n");
        assert_eq!(r.headers()["transfer-encoding"], "chunked");
        assert!(r.headers().get_all("transfer-encoding").iter().eq(["chunked", "gzip"]), "{:?}", r.headers());
        server.join();
    });
}

#[test]
fn http_bodies_of_every_kind_arrive_whole_also_byte_by_byte() {
    in_every_mode(20, || async {
        for slowly in [false, true] {
            for (what, answer, status, body) in [
                ("no bytes", "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n", 200, ""),
                ("until the end", "HTTP/1.0 200 OK\r\n\r\nhello", 200, "hello"),
                ("chunks, an extension and a trailer", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nhel\r\nA;x=y\r\nlo there, \r\n1\r\n!\r\n0\r\nT: 1\r\n\r\n", 200, "hello there, !"),
                ("no content", "HTTP/1.1 204 No Content\r\n\r\n", 204, ""),
                ("an error page", "HTTP/1.1 418 No\r\nContent-Length: 3\r\n\r\ntea", 418, "tea"),
                ("an interim answer first", "HTTP/1.1 103 Early Hints\r\nLink: x\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok", 200, "ok"),
            ] {
                let server = http_answers(answer.as_bytes(), slowly, what == "until the end");
                let r = get(server.connect().await).await.unwrap_or_else(|e| panic!("{what}: {e:?}"));
                assert_eq!((r.status().as_u16(), &r.body()[..]), (status, body.as_bytes()), "{what}, slowly: {slowly}");
                server.join();
            }
        }
    });
}

/// A body with no length ends with the connection. Only TLS can tell its end from a cut.
#[test]
fn a_body_until_the_end_that_is_cut_under_tls_is_an_error() {
    in_every_mode(20, || async {
        for whole in [true, false] {
            let server = Server::start(true, move |mut c| {
                request_head(&mut c).unwrap().expect("a request");
                c.write_all(b"HTTP/1.1 200 OK\r\n\r\nhalf of a snapshot").unwrap();
                c.flush().unwrap();
                if whole {
                    c.end();
                } else {
                    // No `close_notify`.
                    c.tcp().shutdown(Shutdown::Write).unwrap();
                }
                until_gone(&mut c);
            });
            let out = get(server.connect_tls().await).await;
            if whole {
                assert_eq!(out.unwrap().body(), "half of a snapshot");
            } else {
                let e = out.expect_err("a cut taken for the end");
                assert_eq!(cause(&e), Some(ErrorKind::UnexpectedEof), "{e:?}");
            }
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

/// Answers a WebSocket handshake with what `answer` makes of the right one, and then ends its side if it `ends`.
fn ws_answers(ends: bool, answer: impl FnOnce(String) -> String + Send + 'static) -> Server<usize> {
    Server::start(false, move |mut c| {
        let head = request_head(&mut c).unwrap().expect("a handshake");
        c.write_all(answer(ws_answer(&head)).as_bytes()).unwrap();
        if ends {
            c.end();
        }
        until_gone(&mut c)
    })
}

#[test]
fn a_wrong_answer_to_the_websocket_handshake_is_refused() {
    in_every_mode(20, || async {
        type Answer = fn(String) -> String;
        let cases: [(&str, Answer, ProtocolError); 4] = [
            ("for another key", |_| ws_answer("Sec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA=="), ProtocolError::SecWebSocketAcceptKeyMismatch),
            ("no Upgrade", |a| a.replace("Upgrade: websocket\r\n", ""), ProtocolError::MissingUpgradeWebSocketHeader),
            ("no Connection", |a| a.replace("Connection: Upgrade\r\n", ""), ProtocolError::MissingConnectionUpgradeHeader),
            ("cut in the head", |a| a[..40].to_string(), ProtocolError::HandshakeIncomplete),
        ];
        for (what, answer, wanted) in cases {
            let server = ws_answers(wanted == ProtocolError::HandshakeIncomplete, answer);
            let e = client_async("ws://localhost/", server.connect().await).await.err().expect(what);
            assert!(matches!(&e, WsError::Protocol(e) if *e == wanted), "{what}: {e:?}");
            server.join();
        }

        let server = ws_answers(false, |_| "SSH-2.0-server\r\n\r\n".into());
        let e = client_async("ws://localhost/", server.connect().await).await.err().expect("not HTTP");
        assert!(matches!(e, WsError::Protocol(ProtocolError::HttparseError(_))), "{e:?}");
        server.join();

        // A refusal comes with its status and its headers.
        let server = ws_answers(false, |_| "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 7\r\nContent-Length: 0\r\n\r\n".into());
        let e = client_async("ws://localhost/", server.connect().await).await.err().expect("a refusal");
        assert!(matches!(&e, WsError::Http(r) if r.status() == 429 && r.headers()["retry-after"] == "7"), "{e:?}");
        server.join();
    });
}

/// The library limits the number of reads too, so an honest server that sends its answer in crumbs is refused.
#[test]
fn a_websocket_handshake_answer_in_very_small_pieces_is_refused() {
    in_every_mode(20, || async {
        let server = Server::start(false, |mut c| {
            let head = request_head(&mut c).unwrap().expect("a handshake");
            let long = ws_answer(&head).replace("\r\n\r\n", &format!("\r\nx: {}\r\n\r\n", "a".repeat(1_000)));
            for b in long.as_bytes() {
                if c.write_all(&[*b]).is_err() {
                    return;
                }
                std::thread::sleep(MS);
            }
        });
        let e = client_async("ws://localhost/", server.connect().await).await.err().expect("an answer in crumbs");
        assert!(matches!(e, WsError::AttackAttempt), "{e:?}");
        server.join();
    });
}

/// `tungstenite` accepts it. The first frame that uses the extension has a reserved bit, and that ends the connection.
#[test]
fn an_extension_nobody_asked_for_is_accepted_until_a_frame_uses_it() {
    in_every_mode(20, || async {
        let server = Server::start(false, |mut c| {
            let head = request_head(&mut c).unwrap().expect("a handshake");
            let answer = ws_answer(&head).replace("\r\n\r\n", "\r\nSec-WebSocket-Extensions: permessage-deflate\r\n\r\n");
            // In one piece, so the first frames can come with the answer.
            c.write_all(&[answer.as_bytes(), &frame(true, TEXT, b"plain"), &[0xc1, 1, b'a']].concat()).unwrap();
            until_gone(&mut c)
        });
        let (mut ws, answer) = client_async("ws://localhost/", server.connect().await).await.unwrap();
        assert_eq!(answer.headers()["sec-websocket-extensions"], "permessage-deflate");
        assert_eq!(ws.next().await.unwrap().unwrap(), Message::text("plain"));
        let e = ws.next().await.unwrap().unwrap_err();
        assert!(matches!(e, WsError::Protocol(ProtocolError::NonZeroReservedBits)), "{e:?}");
        drop(ws);
        server.join();
    });
}

async fn websocket(stream: TcpStream) -> WebSocketStream<TcpStream> {
    client_async("ws://localhost/", stream).await.unwrap().0
}

#[test]
fn a_websocket_frame_that_makes_no_sense_ends_the_connection() {
    in_every_mode(20, || async {
        let long_ping = frame(true, PING, &[0; 126]);
        let broken: [(&str, &[u8]); 13] = [
            ("a control opcode that does not exist", &[0x8b, 0]),
            ("text that is not UTF-8, across two frames", &[0x01, 1, 0xc3, 0x80, 1, b'a']),
            ("a close reason that is not UTF-8", &[0x88, 3, 3, 0xe8, 0xff]),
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
            let bytes = bytes.to_vec();
            let server = Server::start(false, move |mut c| {
                ws_handshake(&mut c);
                c.write_all(&bytes).unwrap();
                until_gone(&mut c)
            });
            let mut ws = websocket(server.connect().await).await;
            match timeout(5_000 * MS, ws.next()).await.expect(what) {
                Some(Err(e)) => assert!(!matches!(e, WsError::Io(_) | WsError::ConnectionClosed), "{what}: {e:?}"),
                other => panic!("{what}: {other:?}"),
            }
            assert!(ws.next().await.is_none(), "{what}: more after the error");
            drop(ws);
            assert_eq!(server.join(), 0, "{what}: the library sends no close frame after an error");
        }
    });
}

/// 1006 means "no close frame came", so none may carry it. `tungstenite` gives no error: it reports and answers 1002.
#[test]
fn a_close_code_that_may_not_be_sent_is_turned_into_a_protocol_error() {
    in_every_mode(20, || async {
        let server = Server::start(false, |mut c| {
            ws_handshake(&mut c);
            c.write_all(&frame(true, CLOSE, &1006u16.to_be_bytes())).unwrap();
            let answer = client_frame(&mut c).unwrap();
            c.end();
            until_gone(&mut c);
            answer
        });
        let mut ws = websocket(server.connect().await).await;
        let told = CloseFrame { code: CloseCode::Protocol, reason: "Protocol violation".into() };
        assert_eq!(ws.next().await.unwrap().unwrap(), Message::Close(Some(told)));
        assert!(ws.next().await.is_none());
        drop(ws);
        assert_eq!(server.join(), (CLOSE, [&1002u16.to_be_bytes(), b"Protocol violation".as_slice()].concat()));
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

async fn tls_error<T: Send + 'static>(server: &Server<T>) -> io::Error {
    let name = ServerName::try_from("localhost").unwrap();
    client_tls().connect(name, server.connect().await).await.err().expect("a TLS connection that must not open")
}

#[test]
fn a_certificate_that_has_expired_or_is_for_a_name_and_not_the_address_is_refused() {
    fn bad_certificate(e: &io::Error) -> bool {
        matches!(e.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>()), Some(rustls::Error::InvalidCertificate(_)))
    }
    in_every_mode(20, || async {
        // The client trusts who signed it. Only the date is wrong, and the server is told so.
        let server = Server::start(true, |mut c| c.is_refused(Bad::Expired));
        let e = tls_error(&server).await;
        assert!(bad_certificate(&e), "{e:?}");
        server.join();

        // The good certificate, for `localhost`.
        let server = Server::start(true, |mut c| c.read(&mut [0; 1]).expect_err("the client took it").kind());
        let address = ServerName::try_from("127.0.0.1").unwrap();
        let e = client_tls().connect(address, server.connect().await).await.err().expect("a certificate without the address");
        assert!(bad_certificate(&e), "{e:?}");
        assert_eq!(server.join(), ErrorKind::InvalidData);
    });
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
