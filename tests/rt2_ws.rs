//! TLS, WebSocket and HTTP clients of `rt2` against local servers (`--features rt2-net`).
#![cfg(feature = "rt2-net")]

#[path = "common/mock.rs"]
mod mock;

use async_runtime_latency::rt2::http::{self, Limits, Url};
use async_runtime_latency::rt2::tls::{Conn, TlsConfig, TlsStream};
use async_runtime_latency::rt2::ws::{Config as WsConfig, Error, Message, Reconnector, WebSocket};
use async_runtime_latency::rt2::{sleep, timeout, Backoff, Config, Idle, Runtime, TcpStream};
use mock::{accept_ws, certs, frame, read_frame, read_request, serve, serve_tls, text, upgrade};
use std::future::{poll_fn, Future};
use std::io::{ErrorKind, Read, Write};
use std::task::Poll;
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);

/// Run `f` on a fresh runtime with a time limit, once per way in which `rt2` reaches its sockets.
fn on_each<Fut: Future<Output = ()> + 'static>(f: impl Fn() -> Fut + Copy + Send + 'static) {
    for (name, cfg) in [
        ("spin, direct", Config::default()),
        ("spin, epoll", Config { direct_sockets: 0, ..Config::default() }),
        ("park", Config { idle: Idle::Park, ..Config::default() }),
        ("park, batching", Config { idle: Idle::Park, batch_io: true, ..Config::default() }),
    ] {
        println!("mode: {name}");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            Runtime::with_config(cfg).block_on(f());
            mock::join_servers();
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(60)).expect("rt2 client test failed or timed out");
    }
}

fn tls() -> TlsConfig {
    TlsConfig::with_roots(certs().roots())
}

async fn plain(port: u16) -> WebSocket {
    WebSocket::connect(&format!("ws://127.0.0.1:{port}/feed?a=1"), &tls(), WsConfig::default()).await.unwrap()
}

/// Open a WebSocket to a server that sends `bytes` after the handshake and then reads until the end.
fn sends(bytes: Vec<u8>) -> u16 {
    serve(1, move |_, mut s| {
        accept_ws(&mut s);
        let _ = s.write_all(&bytes);
        let _ = std::io::copy(&mut s, &mut std::io::sink());
    })
}

// ---- handshake ----

#[test]
fn the_handshake_asks_for_the_right_thing_and_messages_go_both_ways() {
    on_each(|| async {
        let port = serve(1, |_, mut s| {
            let r = accept_ws(&mut s);
            assert!(r.starts_with("GET /feed?a=1 HTTP/1.1\r\n"), "{r}");
            assert!(mock::header(&r, "host").unwrap().starts_with("127.0.0.1:"));
            assert_eq!(mock::header(&r, "upgrade"), Some("websocket"));
            assert_eq!(mock::header(&r, "sec-websocket-version"), Some("13"));
            assert_eq!(mock::header(&r, "sec-websocket-key").unwrap().len(), 24);
            assert_eq!(mock::header(&r, "sec-websocket-extensions"), None);
            assert_eq!(read_frame(&mut s), Some((0x81, "héllo".into())));
            s.write_all(&text("wörld")).unwrap();
            s.write_all(&frame(0x82, &[0, 255])).unwrap();
            assert_eq!(read_frame(&mut s), Some((0x82, vec![7; 70_000])));
        });
        let mut ws = plain(port).await;
        ws.send_text("héllo").await.unwrap();
        assert_eq!(ws.next().await.unwrap(), Message::Text("wörld"));
        assert_eq!(ws.next().await.unwrap(), Message::Binary(&[0, 255]));
        ws.queue_binary(&[7; 70_000]).unwrap();
        ws.flush().await.unwrap();
    });
}

#[test]
fn a_wrong_handshake_answer_is_refused() {
    on_each(|| async {
        type Answer = fn(&str) -> Vec<u8>;
        let cases: [(&str, Answer); 7] = [
            ("answer to another key", |_| upgrade("sec-websocket-key: AAAAAAAAAAAAAAAAAAAAAA==\r\n")),
            ("no upgrade header", |r| String::from_utf8(upgrade(r)).unwrap().replace("Upgrade: websocket\r\n", "").into_bytes()),
            ("no connection header", |r| String::from_utf8(upgrade(r)).unwrap().replace("Connection: Upgrade\r\n", "").into_bytes()),
            ("an extension nobody asked for", |r| String::from_utf8(upgrade(r)).unwrap().replace("\r\n\r\n", "\r\nSec-WebSocket-Extensions: permessage-deflate\r\n\r\n").into_bytes()),
            ("not HTTP", |_| b"SSH-2.0-OpenSSH_9.6\r\n\r\n".to_vec()),
            ("cut off", |r| upgrade(r)[..40].to_vec()),
            ("headers without end", |_| [b"HTTP/1.1 101 X\r\nA: ".to_vec(), vec![b'a'; 100_000]].concat()),
        ];
        for (name, answer) in cases {
            let port = serve(1, move |_, mut s| {
                let r = read_request(&mut s);
                let _ = s.write_all(&answer(&r));
            });
            let r = WebSocket::connect(&format!("ws://127.0.0.1:{port}/"), &tls(), WsConfig::default()).await;
            assert!(matches!(r, Err(Error::Protocol(_) | Error::Io(_))), "{name}: {:?}", r.err());
        }
    });
}

#[test]
fn a_refusal_gives_its_status_and_the_wait_the_server_asks_for() {
    on_each(|| async {
        let port = serve(1, |_, mut s| {
            read_request(&mut s);
            s.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 7\r\nContent-Length: 0\r\n\r\n").unwrap();
        });
        let r = WebSocket::connect(&format!("ws://127.0.0.1:{port}/"), &tls(), WsConfig::default()).await;
        assert!(matches!(r, Err(Error::Refused { status: 429, retry_after: Some(w) }) if w == Duration::from_secs(7)), "{:?}", r.err());
    });
}

#[test]
fn a_server_that_does_not_answer_hits_the_time_limit() {
    on_each(|| async {
        let port = serve(1, |_, mut s| {
            let _ = std::io::copy(&mut s, &mut std::io::sink());
        });
        let config = WsConfig { connect_time: 50 * MS, ..WsConfig::default() };
        let r = WebSocket::connect(&format!("ws://127.0.0.1:{port}/"), &tls(), config).await;
        assert!(matches!(r, Err(Error::Io(ref e)) if e.kind() == ErrorKind::TimedOut), "{:?}", r.err());
    });
}

// ---- reading ----

fn conversation() -> Vec<u8> {
    [
        text("one"),
        frame(0x01, b"two "),
        frame(0x89, b"are you there"),
        frame(0x00, "h\u{e9}".as_bytes().split_at(2).0), // cut inside a character
        frame(0x80, "h\u{e9}".as_bytes().split_at(2).1),
        frame(0x02, b""),
        frame(0x80, b""),
        text(&"x".repeat(70_000)),
        frame(0x8a, b"late"),
        frame(0x88, b"\x03\xe8bye"),
    ]
    .concat()
}

async fn check_conversation(ws: &mut WebSocket) {
    assert_eq!(ws.next().await.unwrap(), Message::Text("one"));
    assert_eq!(ws.next().await.unwrap(), Message::Ping(b"are you there"));
    assert_eq!(ws.next().await.unwrap(), Message::Text("two h\u{e9}"));
    assert_eq!(ws.next().await.unwrap(), Message::Binary(b""));
    let big = ws.next().await.unwrap();
    assert!(matches!(big, Message::Text(t) if t.len() == 70_000 && t.bytes().all(|b| b == b'x')));
    assert_eq!(ws.next().await.unwrap(), Message::Pong(b"late"));
    assert_eq!(ws.next().await.unwrap(), Message::Close(Some((1000, "bye"))));
    assert!(matches!(ws.next().await, Err(Error::Closed)));
    assert!(matches!(ws.queue_text("too late"), Err(Error::Closed)));
}

/// Pongs and the answer to the close, as the server sees them.
fn check_answers(s: &mut dyn mock::Stream) {
    assert_eq!(read_frame(s), Some((0x8a, b"are you there".to_vec())));
    assert_eq!(read_frame(s), Some((0x88, vec![3, 0xe8])));
    assert_eq!(read_frame(s), None, "nothing after the close");
}

#[test]
fn frames_split_at_every_byte_and_all_in_one_piece_read_the_same() {
    on_each(|| async {
        let port = serve(2, |i, mut s| {
            let r = read_request(&mut s);
            let all = [upgrade(&r), conversation()].concat();
            if i == 0 {
                // The first frames arrive in the same segment as the handshake.
                s.write_all(&all).unwrap();
            } else {
                let (slow, rest) = all.split_at(400);
                for b in slow {
                    s.write_all(&[*b]).unwrap();
                    std::thread::sleep(MS / 20);
                }
                for piece in rest.chunks(9_973) {
                    s.write_all(piece).unwrap();
                    std::thread::sleep(MS);
                }
            }
            check_answers(&mut s);
        });
        for _ in 0..2 {
            let mut ws = plain(port).await;
            check_conversation(&mut ws).await;
        }
    });
}

#[test]
fn dropping_a_read_half_way_loses_nothing() {
    on_each(|| async {
        let port = serve(1, |_, mut s| {
            let r = read_request(&mut s);
            s.write_all(&upgrade(&r)).unwrap();
            for piece in conversation().chunks(5_000) {
                for part in piece.chunks(piece.len().min(if piece[0] == b'x' { 5_000 } else { 7 })) {
                    s.write_all(part).unwrap();
                }
                std::thread::sleep(3 * MS);
            }
            check_answers(&mut s);
        });
        let mut ws = plain(port).await;
        let mut seen = Vec::new();
        let mut cancelled = 0;
        loop {
            match timeout(MS / 5, ws.next()).await {
                Err(_) => cancelled += 1,
                Ok(Ok(m)) => seen.push(format!("{m:?}").len()),
                Ok(Err(e)) => {
                    assert!(matches!(e, Error::Closed), "{e}");
                    break;
                }
            }
        }
        assert_eq!(seen.len(), 7);
        assert!(cancelled > 0, "no read was dropped, so this showed nothing");
    });
}

#[test]
fn breaking_the_protocol_ends_the_connection_with_the_right_code() {
    on_each(|| async {
        let big_length = [vec![0x82, 127], u64::MAX.to_be_bytes().to_vec()].concat();
        let cases: Vec<(&str, Vec<u8>, u16)> = vec![
            ("reserved bit", frame(0xc1, b"a"), 1002),
            ("masked", vec![0x81, 0x81, 0, 0, 0, 0, b'a'], 1002),
            ("unknown data opcode", frame(0x83, b""), 1002),
            ("unknown control opcode", frame(0x8b, b""), 1002),
            ("fragmented ping", frame(0x09, b"a"), 1002),
            ("long ping", frame(0x89, &[0; 126]), 1002),
            ("continuation of nothing", frame(0x80, b"a"), 1002),
            ("message inside a message", [frame(0x01, b"a"), text("b")].concat(), 1002),
            ("text that is not UTF-8", frame(0x81, &[0xff]), 1007),
            ("the same in pieces", [frame(0x01, &[0xc3]), frame(0x80, b"a")].concat(), 1007),
            ("half a close code", frame(0x88, &[3]), 1002),
            ("a close code for internal use", frame(0x88, &1006u16.to_be_bytes()), 1002),
            ("a close reason that is not UTF-8", frame(0x88, &[3, 0xe8, 0xff]), 1007),
            ("more bytes than exist", big_length, 1009),
        ];
        for (name, bytes, code) in cases {
            let port = serve(1, move |_, mut s| {
                accept_ws(&mut s);
                s.write_all(&bytes).unwrap();
                assert_eq!(read_frame(&mut s), Some((0x88, code.to_be_bytes().to_vec())), "{name}");
            });
            let mut ws = plain(port).await;
            let e = ws.next().await.expect_err(name);
            assert!(matches!(e, Error::Protocol(_) | Error::TooLarge { .. }), "{name}: {e}");
            assert!(matches!(ws.next().await, Err(Error::Closed)), "{name}");
        }
    });
}

#[test]
fn a_message_over_the_limit_is_refused_from_its_header() {
    on_each(|| async {
        let config = WsConfig { max_message: 1000, ..WsConfig::default() };
        // Exactly the limit passes. The next header promises one byte more and nothing follows it.
        let port = sends([frame(0x82, &[1; 1000]), frame(0x82, &[1; 1001])[..4].to_vec()].concat());
        let mut ws = WebSocket::connect(&format!("ws://127.0.0.1:{port}/"), &tls(), config).await.unwrap();
        assert_eq!(ws.next().await.unwrap(), Message::Binary(&[1; 1000]));
        assert!(matches!(ws.next().await, Err(Error::TooLarge { size: 1001, max: 1000 })));
        // Fragments count together, also when each one is small.
        let port = sends([frame(0x02, &[1; 600]), frame(0x00, &[1; 400]), frame(0x80, &[1; 1])].concat());
        let mut ws = WebSocket::connect(&format!("ws://127.0.0.1:{port}/"), &tls(), config).await.unwrap();
        assert!(matches!(ws.next().await, Err(Error::TooLarge { size: 1001, max: 1000 })));
    });
}

#[test]
fn a_dropped_connection_is_an_error_wherever_it_is_cut() {
    on_each(|| async {
        for cut in [0, 1, 3, 6] {
            let port = serve(1, move |_, mut s| {
                accept_ws(&mut s);
                s.write_all(&[text("first"), text("second")[..cut].to_vec()].concat()).unwrap();
            });
            let mut ws = plain(port).await;
            assert_eq!(ws.next().await.unwrap(), Message::Text("first"));
            assert!(matches!(ws.next().await, Err(Error::Io(e)) if e.kind() == ErrorKind::UnexpectedEof), "cut after {cut}");
            assert!(matches!(ws.next().await, Err(Error::Closed)));
        }
    });
}

// ---- writing and closing ----

#[test]
fn close_waits_for_the_peer_but_not_for_ever() {
    on_each(|| async {
        let port = serve(2, |i, mut s| {
            accept_ws(&mut s);
            s.write_all(&text("still on its way")).unwrap();
            assert_eq!(read_frame(&mut s), Some((0x88, 1000u16.to_be_bytes().to_vec())));
            if i == 0 {
                s.write_all(&frame(0x88, &1000u16.to_be_bytes())).unwrap();
            }
            assert_eq!(read_frame(&mut s), None);
        });
        plain(port).await.close(1000, Duration::from_secs(20)).await.unwrap();
        let t = Instant::now();
        let e = plain(port).await.close(1000, 50 * MS).await.expect_err("the server never answers");
        assert!(matches!(e, Error::Io(e) if e.kind() == ErrorKind::TimedOut));
        assert!(t.elapsed() < Duration::from_secs(10));
    });
}

#[test]
fn a_peer_that_does_not_read_cannot_make_the_queue_grow() {
    on_each(|| async {
        let port = serve(1, |_, mut s| {
            accept_ws(&mut s);
            // Ask for pongs without ever reading one.
            while s.write_all(&frame(0x89, &[0; 125])).is_ok() {}
        });
        let config = WsConfig { max_backlog: 10_000, ..WsConfig::default() };
        let mut ws = WebSocket::connect(&format!("ws://127.0.0.1:{port}/"), &tls(), config).await.unwrap();
        let e = loop {
            if let Err(e) = ws.next().await {
                break e;
            }
        };
        assert!(matches!(e, Error::Backlog), "{e}");
    });
}

#[test]
fn a_tls_flush_ends_only_when_the_kernel_has_everything() {
    on_each(|| async {
        let (go, wait) = std::sync::mpsc::channel::<usize>();
        let (tell, got) = std::sync::mpsc::channel();
        let wait = std::sync::Mutex::new(wait);
        let port = serve_tls(&certs().good, 1, move |_, mut s| {
            // Read nothing until the client's side is full.
            s.write_all(b"!").unwrap();
            s.flush().unwrap();
            let size = wait.lock().unwrap().recv().unwrap();
            let mut all = vec![0; size];
            tell.send(s.read_exact(&mut all).is_ok() && all.iter().all(|b| *b == 7)).unwrap();
        });
        let tcp = TcpStream::connect(([127, 0, 0, 1], port).into()).await.unwrap();
        let mut conn = Conn::Tls(Box::new(TlsStream::connect(tcp, "localhost", &tls()).await.unwrap()));
        let mut one = [0];
        assert_eq!(poll_fn(|cx| conn.poll_read(cx, &mut one)).await.unwrap(), 1);
        // Write until no more is accepted: now encrypted records wait in the stream.
        let mut size = 0;
        poll_fn(|cx| {
            while let Poll::Ready(n) = conn.poll_write(cx, &[7; 16 * 1024]) {
                size += n.unwrap();
            }
            Poll::Ready(())
        })
        .await;
        go.send(size).unwrap();
        timeout(Duration::from_secs(20), poll_fn(|cx| conn.poll_flush(cx))).await.expect("flush hangs").unwrap();
        // The loop stands still from here on, so nothing can be sent later.
        assert_eq!(got.recv_timeout(Duration::from_secs(5)), Ok(true), "flush ended too early");
    });
}

/// Against another implementation, with every way to write a length.
#[test]
fn talks_to_tungstenite_over_tls() {
    use tokio_tungstenite::tungstenite;
    on_each(|| async {
        let port = serve_tls(&certs().good, 1, |_, s| {
            let mut ws = tungstenite::accept(s).unwrap();
            loop {
                match ws.read() {
                    Ok(m) if m.is_text() || m.is_binary() => ws.send(m).unwrap(),
                    Ok(_) => {}
                    Err(e) => {
                        assert!(matches!(e, tungstenite::Error::ConnectionClosed), "{e}");
                        return;
                    }
                }
            }
        });
        let config = WsConfig { max_backlog: 2 << 20, ..WsConfig::default() };
        let mut ws = WebSocket::connect(&format!("wss://localhost:{port}/"), &tls(), config).await.unwrap();
        for len in [0, 1, 125, 126, 65_535, 65_536, 1_000_000] {
            let sent: String = (0..len).map(|i| char::from(b'a' + u8::try_from(i % 26).unwrap())).collect();
            ws.send_text(&sent).await.unwrap();
            assert_eq!(ws.next().await.unwrap(), Message::Text(&sent), "{len} bytes");
        }
        ws.queue_ping(b"p").unwrap();
        assert_eq!(ws.next().await.unwrap(), Message::Pong(b"p"));
        ws.close(1000, Duration::from_secs(20)).await.unwrap();
    });
}

// ---- certificates ----

#[test]
fn only_a_valid_certificate_for_the_right_name_is_accepted() {
    on_each(|| async {
        let c = certs();
        for (name, cert, host, roots, ok) in [
            ("good", &c.good, "localhost", tls(), true),
            ("wrong name", &c.other_name, "localhost", tls(), false),
            ("address instead of name", &c.good, "127.0.0.1", tls(), false),
            ("expired", &c.expired, "localhost", tls(), false),
            ("signed by itself", &c.self_signed, "localhost", tls(), false),
            ("authority nobody knows", &c.good, "localhost", TlsConfig::new(), false),
        ] {
            let port = serve_tls(cert, 1, |_, mut s| {
                let mut b = [0; 1024];
                if s.read(&mut b).is_ok_and(|n| n > 0) {
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
                    let _ = s.flush();
                }
            });
            let r = http::get(&format!("https://{host}:{port}/"), &roots, Limits::default()).await;
            if ok {
                assert_eq!(r.unwrap().body, b"ok", "{name}");
            } else {
                let e = r.expect_err(name);
                assert!(e.kind() == ErrorKind::InvalidData && e.to_string().contains("certificate"), "{name}: {e}");
            }
        }
    });
}

#[test]
fn a_tls_stream_that_is_cut_is_not_taken_for_its_end() {
    on_each(|| async {
        let port = serve_tls(&certs().good, 2, |i, mut s| {
            read_request(&mut s);
            s.write_all(b"HTTP/1.1 200 OK\r\n\r\nhalf of a snapshot").unwrap();
            if i == 1 {
                s.conn.send_close_notify();
            }
            s.flush().unwrap();
        });
        let url = format!("https://localhost:{port}/");
        let e = http::get(&url, &tls(), Limits::default()).await.expect_err("no close_notify");
        assert_eq!(e.kind(), ErrorKind::UnexpectedEof);
        assert_eq!(http::get(&url, &tls(), Limits::default()).await.unwrap().body, b"half of a snapshot");
    });
}

// ---- HTTP ----

/// GET from a server that answers with these bytes, in one piece or byte by byte, and closes.
async fn answer(bytes: &'static [u8], slowly: bool, limits: Limits) -> std::io::Result<http::Response> {
    let port = serve(1, move |_, mut s| {
        let r = read_request(&mut s);
        assert!(r.starts_with("GET /depth?symbol=X&limit=5 HTTP/1.1\r\n"), "{r}");
        for piece in bytes.chunks(if slowly { 1 } else { bytes.len().max(1) }) {
            if s.write_all(piece).is_err() {
                return;
            }
            if slowly {
                std::thread::sleep(MS / 20);
            }
        }
    });
    http::get(&format!("http://127.0.0.1:{port}/depth?symbol=X&limit=5"), &tls(), limits).await
}

#[test]
fn http_bodies_of_every_kind_arrive_whole() {
    on_each(|| async {
        for slowly in [false, true] {
            for (name, bytes, status, body) in [
                ("length", &b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhello"[..], 200, &b"hello"[..]),
                ("length 0", b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n", 200, b""),
                ("until the end", b"HTTP/1.0 200 OK\r\n\r\nhello", 200, b"hello"),
                ("chunks", b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nhel\r\nA;x=y\r\nlo there, \r\n1\r\n!\r\n0\r\nT: 1\r\n\r\n", 200, b"hello there, !"),
                ("no content", b"HTTP/1.1 204 No Content\r\n\r\n", 204, b""),
                ("an error page", b"HTTP/1.1 418 No\r\nContent-Length: 3\r\n\r\ntea", 418, b"tea"),
                ("an interim answer first", b"HTTP/1.1 103 Early Hints\r\nLink: x\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok", 200, b"ok"),
            ] {
                let r = answer(bytes, slowly, Limits::default()).await.unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!((r.head.status, &r.body[..]), (status, body), "{name}");
            }
        }
    });
}

#[test]
fn http_refuses_what_is_too_large_cut_or_ambiguous() {
    on_each(|| async {
        let limits = Limits { max_body: 10, ..Limits::default() };
        let (large, cut) = (ErrorKind::InvalidData, ErrorKind::UnexpectedEof);
        for (name, bytes, kind) in [
            ("length over the limit", &b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n"[..], large),
            ("chunks over the limit", b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nabcdef\r\n5\r\nabcde\r\n0\r\n\r\n", large),
            ("a chunk size that overflows", b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nFFFFFFFFFFFFFFFF\r\n", large),
            ("no length, over the limit", b"HTTP/1.1 200 OK\r\n\r\n12345678901", large),
            ("cut in the headers", b"HTTP/1.1 200 OK\r\nContent-Le", cut),
            ("cut before the length", b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhell", cut),
            ("cut between chunks", b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n", cut),
            ("cut inside a chunk", b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nab", cut),
            ("a chunk longer than it says", b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabcdef\r\n0\r\n\r\n", large),
            ("two lengths", b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab", large),
            ("length and chunks", b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n", large),
            ("a length that is no number", b"HTTP/1.1 200 OK\r\nContent-Length: +5\r\n\r\nhello", large),
            ("another coding", b"HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n", large),
            ("not HTTP", b"hello\r\n\r\n", large),
            ("nothing", b"", cut),
        ] {
            let e = answer(bytes, false, limits).await.err().unwrap_or_else(|| panic!("{name}: accepted"));
            assert_eq!(e.kind(), kind, "{name}: {e}");
        }
    });
}

#[test]
fn http_gives_up_on_a_server_that_goes_silent() {
    on_each(|| async {
        let port = serve(1, |_, mut s| {
            read_request(&mut s);
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhe").unwrap();
            let _ = std::io::copy(&mut s, &mut std::io::sink());
        });
        let limits = Limits { time: 100 * MS, ..Limits::default() };
        let e = http::get(&format!("http://127.0.0.1:{port}/"), &tls(), limits).await.expect_err("silent server");
        assert_eq!(e.kind(), ErrorKind::TimedOut);
    });
}

#[test]
fn urls() {
    let u = |tls, host: &str, port, path: &str, authority: &str| Url { tls, host: host.into(), port, path: path.into(), authority: authority.into() };
    assert_eq!(Url::parse("wss://a.example").unwrap(), u(true, "a.example", 443, "/", "a.example"));
    assert_eq!(Url::parse("ws://a:81/x?y=/z").unwrap(), u(false, "a", 81, "/x?y=/z", "a:81"));
    assert_eq!(Url::parse("https://a?b=1").unwrap(), u(true, "a", 443, "/?b=1", "a"));
    assert_eq!(Url::parse("http://[::1]:8080/").unwrap(), u(false, "::1", 8080, "/", "[::1]:8080"));
    for bad in ["", "a.example", "ftp://a", "wss://", "wss:///x", "ws://a:/", "ws://a:x", "ws://a:+1", "ws://a:65536", "ws://u@a/", "ws://a/#f", "ws://a/ b", "ws://a/\r\nX: y", "ws://[::1", "ws://[::1]x", "ws://ä/"] {
        assert_eq!(Url::parse(bad).expect_err(bad).kind(), ErrorKind::InvalidInput, "{bad:?}");
    }
}

// ---- coming back ----

#[test]
fn waits_double_up_to_the_limit_and_differ() {
    let (first, max) = (100 * MS, Duration::from_secs(5));
    let mut b = Backoff::new(first, max);
    let mut seen = Vec::new();
    for i in 0..80u32 {
        let step = (first * 2u32.pow(i.min(10))).min(max);
        let w = b.next_wait();
        assert!(w >= step / 2 && w <= step, "try {i}: {w:?} for a step of {step:?}");
        seen.push(w);
    }
    let last = &seen[20..];
    assert!(last.iter().max().unwrap().abs_diff(*last.iter().min().unwrap()) > Duration::from_secs(1), "no jitter: {last:?}");
    assert_eq!(b.tries(), 80);
    b.reset();
    assert!(b.next_wait() <= first);
    assert_ne!(Backoff::new(first, max).next_wait(), Backoff::new(first, max).next_wait(), "two clients wait equally long");
}

#[test]
fn reconnecting_goes_on_through_refusals_and_cuts_and_waits_between_tries() {
    on_each(|| async {
        let port = serve(5, |i, mut s| {
            let r = read_request(&mut s);
            match i {
                0 => {}
                1 => s.write_all(b"HTTP/1.1 503 Busy\r\n\r\n").unwrap(),
                2 | 4 => {
                    s.write_all(&upgrade(&r)).unwrap();
                    s.write_all(&text(&format!("connection {i}"))).unwrap();
                }
                _ => s.write_all(b"nonsense\r\n\r\n").unwrap(),
            }
        });
        let mut re = Reconnector::new(&format!("ws://127.0.0.1:{port}/"), tls(), WsConfig::default(), Backoff::new(8 * MS, 40 * MS));
        let t = Instant::now();
        let mut failed = Vec::new();
        for i in [2, 4] {
            let mut ws = re.connect_until_ok(|e| failed.push(e.to_string())).await;
            assert_eq!(ws.next().await.unwrap(), Message::Text(&format!("connection {i}")));
            assert!(ws.next().await.is_err());
        }
        assert_eq!(failed.len(), 3, "{failed:?}");
        // Four waits of at least 4, 8, 16 and 20 ms: a connection that was cut at once does not start them over (see the test in ws.rs).
        assert!(t.elapsed() >= 48 * MS, "{:?}", t.elapsed());
        // The server is gone. The tries go on until the caller stops them.
        assert!(timeout(100 * MS, re.connect_until_ok(|_| {})).await.is_err());
        sleep(MS).await;
    });
}
