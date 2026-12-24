//! WebSocket through `async-tungstenite`, unchanged, on `rt2` sockets (`--features rt2-io`), plain and through
//! `futures-rustls`. The servers are blocking ones on `std` threads (`common/lib_servers.rs`).
#![cfg(feature = "rt2-io")]

#[path = "common/lib_servers.rs"]
mod servers;
#[allow(dead_code)]
#[path = "../examples/rt2_ws_prices.rs"]
mod ws_prices;

use async_tungstenite::tungstenite::error::ProtocolError;
use async_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use async_tungstenite::tungstenite::protocol::CloseFrame;
use async_tungstenite::tungstenite::{Error, Message};
use async_tungstenite::{client_async, WebSocketStream};
use futures_util::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use futures_util::{SinkExt, StreamExt};
use servers::{in_every_mode, pattern, Server, WsEnd};
use std::io::ErrorKind;

async fn handshake<S: AsyncRead + AsyncWrite + Unpin>(stream: S) -> WebSocketStream<S> {
    client_async("ws://localhost/", stream).await.unwrap().0
}

async fn echo<S: AsyncRead + AsyncWrite + Unpin>(ws: &mut WebSocketStream<S>, m: Message) {
    ws.send(m.clone()).await.unwrap();
    let back = ws.next().await.unwrap().unwrap();
    assert!(back == m, "not the message that was sent: {} bytes for {}", back.len(), m.len());
}

/// The close handshake, started here. Ends with the last thing the library reports.
async fn close<S: AsyncRead + AsyncWrite + Unpin>(ws: &mut WebSocketStream<S>) {
    let bye = CloseFrame { code: CloseCode::Normal, reason: "done".into() };
    ws.close(Some(bye.clone())).await.unwrap();
    assert_eq!(ws.next().await.unwrap().unwrap(), Message::Close(Some(bye)), "the server's answer");
    assert!(ws.next().await.is_none(), "the end of the stream");
}

/// The server's library calls the close complete, and the stream ended after it.
fn assert_clean(server: Server<WsEnd>) {
    let end = server.join();
    assert!(matches!(end.ws, Error::ConnectionClosed), "{:?}", end.ws);
    end.stream.unwrap();
}

#[test]
fn text_and_binary_messages_come_back_and_the_client_closes() {
    in_every_mode(10, || async {
        let server = servers::ws_echo(false);
        let mut ws = handshake(server.connect().await).await;
        for i in 0..50 {
            echo(&mut ws, Message::text(format!("message {i}"))).await;
            echo(&mut ws, Message::binary(pattern(i * 100))).await;
        }
        close(&mut ws).await;
        drop(ws);
        assert_clean(server);
    });
}

#[test]
fn messages_sent_before_any_is_read_come_back_in_order() {
    in_every_mode(10, || async {
        let server = servers::ws_echo(false);
        let mut ws = handshake(server.connect().await).await;
        for i in 0..200 {
            ws.feed(Message::text(format!("message {i}"))).await.unwrap();
        }
        ws.flush().await.unwrap();
        for i in 0..200 {
            assert_eq!(ws.next().await.unwrap().unwrap(), Message::text(format!("message {i}")));
        }
        close(&mut ws).await;
        drop(ws);
        assert_clean(server);
    });
}

#[test]
fn a_ping_is_answered_while_the_stream_is_read() {
    in_every_mode(10, || async {
        let server = servers::ws_ping(b"still there?");
        let mut ws = handshake(server.connect().await).await;
        assert_eq!(ws.next().await.unwrap().unwrap(), Message::Ping(b"still there?".as_slice().into()));
        // The server sends this only after the pong.
        assert_eq!(ws.next().await.unwrap().unwrap(), Message::text("got the pong"));
        close(&mut ws).await;
        drop(ws);
        assert_clean(server);
    });
}

#[test]
fn a_message_in_three_fragments_arrives_as_one() {
    in_every_mode(10, || async {
        let server = servers::ws_fragments(["one ", "message ", "in three frames"]);
        let mut ws = handshake(server.connect().await).await;
        assert_eq!(ws.next().await.unwrap().unwrap(), Message::text("one message in three frames"));
        close(&mut ws).await;
        drop(ws);
        server.join().unwrap();
    });
}

#[test]
fn a_message_of_one_megabyte_goes_both_ways() {
    in_every_mode(20, || async {
        let server = servers::ws_echo(false);
        let mut ws = handshake(server.connect().await).await;
        echo(&mut ws, Message::binary(pattern(1 << 20))).await;
        echo(&mut ws, Message::text("x".repeat(1 << 20))).await;
        close(&mut ws).await;
        drop(ws);
        assert_clean(server);
    });
}

#[test]
fn a_frame_cut_by_the_end_of_the_stream_is_the_librarys_error() {
    in_every_mode(10, || async {
        let server = servers::ws_cut(false);
        let mut ws = handshake(server.connect().await).await;
        ws.send(Message::text("go")).await.unwrap();
        let e = ws.next().await.unwrap().unwrap_err();
        assert!(matches!(e, Error::Protocol(ProtocolError::ResetWithoutClosingHandshake)), "{e:?}");
        assert!(ws.next().await.is_none());
        server.join();
    });
}

#[test]
fn a_frame_cut_by_a_reset_is_an_io_error() {
    in_every_mode(10, || async {
        let server = servers::ws_cut(true);
        let mut ws = handshake(server.connect().await).await;
        ws.send(Message::text("go")).await.unwrap();
        let e = ws.next().await.unwrap().unwrap_err();
        assert!(matches!(&e, Error::Io(e) if e.kind() == ErrorKind::ConnectionReset), "{e:?}");
        assert!(ws.next().await.is_none());
        server.join();
    });
}

#[test]
fn a_close_started_by_the_server_is_answered() {
    in_every_mode(10, || async {
        let server = servers::ws_server_closes(1001, "going away");
        let mut ws = handshake(server.connect().await).await;
        let bye = CloseFrame { code: CloseCode::Away, reason: "going away".into() };
        assert_eq!(ws.next().await.unwrap().unwrap(), Message::Close(Some(bye)));
        assert!(ws.next().await.is_none());
        drop(ws);
        let (answer, stream) = server.join();
        assert_eq!(answer, [&1001u16.to_be_bytes(), b"going away".as_slice()].concat());
        stream.unwrap();
    });
}

#[test]
fn text_and_close_over_tls() {
    in_every_mode(20, || async {
        let server = servers::ws_echo(true);
        let mut ws = handshake(server.connect_tls().await).await;
        for i in 0..20 {
            echo(&mut ws, Message::text(format!("message {i}"))).await;
        }
        echo(&mut ws, Message::text("y".repeat(1 << 20))).await;
        close(&mut ws).await;
        // The TLS library's own close: a `close_notify`, then the end of the TCP stream. The socket stays open here
        // until the server has seen both, so the end can only come from that close.
        ws.get_mut().close().await.unwrap();
        assert_clean(server);
        drop(ws);
    });
}

/// What `examples/rt2_ws_prices.rs` lets a server send. The tests of the long run do the same for its limits.
#[test]
fn the_prices_example_takes_no_message_over_the_limit() {
    use servers::{frame, frame_head, ws_sends, TEXT};
    const LIMIT: usize = 1 << 20;
    in_every_mode(10, || async {
        let one_frame = frame_head(true, TEXT, LIMIT + 1);
        let two_frames = [frame(false, TEXT, &vec![b' '; LIMIT]), frame(true, 0, b" ")].concat();
        for (bytes, fits) in [(frame(true, TEXT, &vec![b' '; LIMIT]), true), (one_frame, false), (two_frames, false)] {
            let server = ws_sends(bytes);
            let mut ws = ws_prices::open("ws://localhost/".into(), server.connect().await).await.unwrap();
            assert_eq!(ws.get_config().max_write_buffer_size, LIMIT);
            match ws.next().await.unwrap() {
                Ok(m) => assert!(fits && m.len() == LIMIT, "{} bytes", m.len()),
                Err(e) => assert!(!fits && matches!(e, Error::Capacity(_)), "{e}"),
            }
            drop(ws);
            server.join();
        }
    });
}
