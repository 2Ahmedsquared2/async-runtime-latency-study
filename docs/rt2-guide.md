# Using `rt2` when you know tokio

`rt2` is a runtime and nothing more: tasks, timers and TCP sockets on one thread. It holds no exchange connection and sends no order. You bring the protocol code, your own or a library's, and it runs on the runtime the way it would on tokio. This page shows how, for somebody who has written tokio code before. How the runtime works inside is in [`rt2.md`](rt2.md).

Libraries reach the sockets through the standard `futures-io` traits (`AsyncRead`, `AsyncWrite`), which `rt2::TcpStream` has behind the feature `rt2-io`. A library that is written against those traits and does not start tokio's own reactor runs unchanged. Three were run that way, as published, against local servers and against public price feeds: `async-tungstenite` (WebSocket), `futures-rustls` (TLS) and `hyper` (HTTP/1.1). The tests are `tests/rt2_ws_lib.rs` and `tests/rt2_http_lib.rs`.

```toml
[dependencies]
# this repository; `rt2-hyper` turns on `rt2`, `rt2-io` and the hyper adapter
async-runtime-latency = { git = "https://github.com/2Ahmedsquared2/async-runtime-latency-study", features = ["rt2-hyper"] }
futures-util = { version = "0.3", features = ["io"] }
async-tungstenite = "0.35"                                               # default features: no runtime
futures-rustls = { version = "0.26", default-features = false, features = ["ring", "tls12"] }
hyper = { version = "1.5", features = ["client", "http1"] }
http-body-util = "0.1"
webpki-roots = "1"
```

The runtime needs Linux: it waits with `epoll`, `eventfd` and `timerfd`. For now it lives in the crate of the latency study, so this dependency also builds the other runtimes that the study measures.

Three things need care when you come from tokio, and each has its own section below. Everything stays on one thread. An idle runtime uses a whole core unless you choose `Idle::Park`. And a task gets 128 socket calls and sleeps in one poll, as on tokio, but there is no ready-made `timeout` that is exempt from that share as tokio's is: a time limit is a `select` that you write, and it has to poll the sleep first.

## From tokio to `rt2`

| tokio | `rt2` |
|---|---|
| `#[tokio::main]`, `Runtime::block_on` | `rt2::Runtime::new().block_on(fut)`. There is no macro. |
| `tokio::spawn` | `rt2::spawn(fut)`, inside `block_on` only. The future must be `'static` and need not be `Send`. |
| `JoinHandle` | Awaiting it gives the output itself, not a `Result`. Dropping it lets the task run on. There is no `abort`. A panic in a task is not caught: it comes out of `block_on`. |
| `tokio::task::yield_now` | `rt2::yield_now()` |
| `tokio::time::sleep`, `sleep_until` | `rt2::sleep`, `rt2::sleep_until` |
| `tokio::time::timeout` | `futures_util::future::select` of `rt2::sleep` and your future, the sleep first (see "128 calls in one poll") |
| `tokio::select!` | `futures_util::future::select`, or any `select` that only polls its futures |
| `tokio::net::TcpStream` | `rt2::TcpStream::connect(addr)`. It takes a `SocketAddr`, not a host name. |
| `tokio::net::TcpListener` | `rt2::TcpListener::bind("127.0.0.1:9000")` |
| `tokio::io::AsyncReadExt`, `AsyncWriteExt` | `futures_util::io::AsyncReadExt`, `AsyncWriteExt` |
| `TcpStream::into_split` | `TcpStream::split()`, and `reunite` to get the stream back |
| `tokio-rustls` | `futures-rustls` |
| `tokio-tungstenite` | `async-tungstenite` with `client_async` |
| `reqwest` | `hyper`'s connection API with `rt2::hyper_io::HyperIo` |
| `tokio::sync` channels, `event-listener` | As they are. They need a waker and nothing else, and `rt2` takes a wake from any thread. |
| `spawn_blocking` | A thread of your own that sends its result through one of those channels. |

`block_on` returns when its own future is done. Tasks that are still running are left as they are, and they are dropped with the runtime.

## One thread, and nothing is `Send`

A `Runtime` belongs to the thread that calls `block_on`. Tasks never move, so a task may hold an `Rc` or a `RefCell` across an `await`, and no future has to be `Send`. A socket belongs to the runtime that opened it: a read, a write or an accept on another one returns an error. For a second core, start a second thread with its own runtime and pass messages between them.

```rust
use async_runtime_latency::rt2;
use std::time::Duration;

fn main() {
    let rt = rt2::Runtime::new();
    let answer = rt.block_on(async {
        let child = rt2::spawn(async {
            rt2::sleep(Duration::from_millis(5)).await;
            42
        });
        child.await
    });
    assert_eq!(answer, 42);
}
```

## An idle runtime uses a whole core by default

A runtime that has nothing to do either spins or sleeps. The default, `Idle::NeverPark`, spins: it never enters the kernel to wait, and it uses a whole core for as long as `block_on` runs. That is the mode for a pinned core that does nothing else. Everything else wants `Idle::Park`, which sleeps in `epoll_wait` until a socket, a timer or a wake from another thread has work for it. `Idle::Prewake` parks until shortly before the next timer and spins from there.

```rust
use async_runtime_latency::rt2::{self, Config, Idle};

fn main() {
    let rt = rt2::Runtime::with_config(Config { idle: Idle::Park, ..Config::default() });
    rt.block_on(async { rt2::sleep(std::time::Duration::from_millis(50)).await });
    assert!(rt.parks() > 0);
}
```

`Config::pin_core` pins the thread to a core and refuses to run if it cannot.

## Sockets with the standard traits

With `rt2-io`, `TcpStream` has `AsyncRead` and `AsyncWrite`, so the extension methods of `futures-util` work on it. `flush` returns at once, because the stream holds no bytes back. `close` ends the write side: the peer sees the end of the stream after everything written before, and reading goes on until the peer ends too. Read to that end before you drop the stream. As with every TCP socket, one that is dropped while input is still unread in it resets the connection, also after a `close`, and the peer can lose bytes that were written before. A write after `close` is an error.

```rust
use async_runtime_latency::rt2::{self, TcpListener, TcpStream};
use futures_util::io::{AsyncReadExt, AsyncWriteExt};

fn main() -> std::io::Result<()> {
    rt2::Runtime::new().block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let server = rt2::spawn(async move {
            let (mut peer, _) = listener.accept().await?;
            let mut line = Vec::new();
            peer.read_to_end(&mut line).await?;
            peer.write_all(&line).await?;
            peer.close().await
        });

        let stream = TcpStream::connect(addr).await?;
        stream.set_nodelay(true)?;
        let (mut reader, mut writer) = stream.split();
        writer.write_all(b"hello").await?;
        writer.close().await?;
        let mut back = Vec::new();
        reader.read_to_end(&mut back).await?;
        assert_eq!(back, b"hello");
        server.await
    })
}
```

The two halves of a split can live in two tasks, one that reads and one that writes. Dropping the write half ends the write side; the socket closes when both halves are gone.

`connect` takes an address. `rt2` does not look up host names, because the system's lookup blocks the thread. Do it before `block_on` with `std::net::ToSocketAddrs`, as the two sketches further down do, or on a thread of your own that sends the answer through a channel, as `examples/rt2_ws_prices.rs` does.

## 128 calls in one poll

Inside one poll a task may complete 128 socket calls and sleeps. After that every stream and every sleep answers `Pending` and the task is queued again behind the others. A connection with endless input therefore cannot keep the core from the other tasks, and a library never sees more than an ordinary `Pending`. Tokio gives a task the same share, with the same number.

One thing follows that is easy to miss. Inside a single task, the future that is polled first can use up the whole share every time, and a sleep polled after it then never completes, even when its deadline has passed. A deadline around a loop that reads a busy socket is such a case. Tokio's own `timeout` escapes it: when the future inside has used up the share, it polls its sleep without the limit. `rt2` has no `timeout` of its own. A timeout built from a `select` must therefore poll the sleep first:

```rust
use async_runtime_latency::rt2::{self, TcpStream};
use futures_util::future::{select, Either};
use std::io::Write;
use std::pin::pin;
use std::time::Duration;

/// `None` when `d` passes first.
async fn timeout<T>(d: Duration, work: impl std::future::Future<Output = T>) -> Option<T> {
    // The sleep is the first of the two on purpose.
    match select(pin!(rt2::sleep(d)), pin!(work)).await {
        Either::Left(_) => None,
        Either::Right((out, _)) => Some(out),
    }
}

fn main() -> std::io::Result<()> {
    // A peer that never stops sending.
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    std::thread::spawn(move || {
        let (mut peer, _) = listener.accept().unwrap();
        while peer.write_all(&[0; 4096]).is_ok() {}
    });

    rt2::Runtime::new().block_on(async {
        let mut stream = TcpStream::connect(addr).await?;
        let mut buf = vec![0; 4096];
        let read_to_the_end = async {
            while stream.read(&mut buf).await? > 0 {}
            Ok::<(), std::io::Error>(())
        };
        let out = timeout(Duration::from_millis(50), read_to_the_end).await;
        assert!(out.is_none(), "the deadline ended the reading");
        Ok(())
    })
}
```

The share counts calls, not messages and not time. One read can bring hundreds of small messages, and a WebSocket library hands them over one at a time without another call into the runtime. A loop that takes long over each of them keeps the core for all of them, and meanwhile the runtime looks at no other socket and no timer. Such a loop gives way itself with `rt2::yield_now().await`: the tasks that are ready run, and after a bounded number of polls the runtime looks at its sockets and timers again. `examples/rt2_soak.rs` does it after every message.

The other way out is two tasks: a heartbeat in a task of its own is queued like any other and cannot be shut out by a busy socket. Code that never awaits anything of the runtime keeps the core for as long as it runs, as on every cooperative runtime.

The share comes back only when the poll of the task ends. So do not run another library's blocking executor inside a task, for example `futures::executor::block_on` around code that reads a stream: once the 128 calls are used, every call answers `Pending` and wakes that executor at once, and it spins without ever going back to the runtime. Spawn a task instead.

## WebSocket over TLS

`futures-rustls` wraps the TCP stream and `async-tungstenite` runs the WebSocket protocol on top. Neither knows which runtime it is on. `examples/rt2_ws_prices.rs` is the complete program for two public price streams.

```rust,no_run
use async_runtime_latency::rt2::{self, Config, Idle, TcpStream};
use async_tungstenite::tungstenite::protocol::WebSocketConfig;
use async_tungstenite::tungstenite::Message;
use futures_rustls::pki_types::ServerName;
use futures_rustls::rustls::{ClientConfig, RootCertStore};
use futures_rustls::TlsConnector;
use futures_util::StreamExt;
use std::net::ToSocketAddrs;
use std::sync::Arc;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let host = "stream.example.com";
    let addr = (host, 443).to_socket_addrs()?.next().ok_or("no address")?;
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let tls = TlsConnector::from(Arc::new(ClientConfig::builder().with_root_certificates(roots).with_no_client_auth()));

    let rt = rt2::Runtime::with_config(Config { idle: Idle::Park, ..Config::default() });
    rt.block_on(async {
        let tcp = TcpStream::connect(addr).await?;
        tcp.set_nodelay(true)?;
        let stream = tls.connect(ServerName::try_from(host)?, tcp).await?;
        // The library's own limits are far too wide for a price feed: see below.
        let limits = WebSocketConfig::default().max_message_size(Some(1 << 20)).max_frame_size(Some(1 << 20)).max_write_buffer_size(1 << 20);
        let (mut ws, _response) = async_tungstenite::client_async_with_config(format!("wss://{host}/feed"), stream, Some(limits)).await?;
        ws.send(Message::text(r#"{"op":"subscribe","channel":"ticker"}"#)).await?;
        while let Some(message) = ws.next().await {
            if let Message::Text(text) = message? {
                println!("{text}");
            }
        }
        Ok(())
    })
}
```

The library answers pings by itself, as it does on tokio, as long as the stream is being read.

Set the limits, as the block does. They decide how much memory a server can make your program hold, and the library's defaults are wide: one message may be 64 MiB, one frame 16 MiB, and the buffer of what is still to be written has no limit. The block allows one mebibyte for each; choose what your feed needs. A message over the limit ends the connection with an error, and you connect again. `examples/rt2_soak.rs` sets the same three limits.

## HTTP with `hyper`

`hyper` has read and write traits of its own. `HyperIo` gives them to any stream with the standard ones, a TCP stream or a TLS stream on top of it. The connection is a future that does the reading and writing, so it needs a task. `examples/rt2_http_price.rs` is the complete program.

```rust,no_run
use async_runtime_latency::rt2::{self, hyper_io::HyperIo, Config, Idle, TcpStream};
use http_body_util::{BodyExt, Empty, Limited};
use hyper::body::Bytes;
use std::net::ToSocketAddrs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let host = "api.example.com";
    let addr = (host, 80).to_socket_addrs()?.next().ok_or("no address")?;
    let rt = rt2::Runtime::with_config(Config { idle: Idle::Park, ..Config::default() });
    rt.block_on(async {
        let stream = TcpStream::connect(addr).await?;
        let (mut sender, connection) = hyper::client::conn::http1::handshake(HyperIo::new(stream)).await?;
        drop(rt2::spawn(async move {
            let _ = connection.await;
        }));
        let request = hyper::Request::get("/price").header(hyper::header::HOST, host).body(Empty::<Bytes>::new())?;
        let response = sender.send_request(request).await?;
        // At most one mebibyte of body, whatever the server sends.
        let body = Limited::new(response.into_body(), 1 << 20).collect().await.map_err(|e| e.to_string())?.to_bytes();
        println!("{}", String::from_utf8_lossy(&body));
        Ok(())
    })
}
```

For HTTPS, put the `futures-rustls` stream of the section above inside `HyperIo::new`. `hyper` uses the tokio crate for its channels and nothing of tokio's reactor, so no tokio runtime is started. The adapter needs `hyper` 1.5 or later.

Bound the body, as the block does with `Limited`: `collect` alone takes whatever the server sends.

## What does not run on it

- `reqwest`, and every library that opens its own sockets through tokio or spawns with `tokio::spawn`. They need tokio's reactor on the thread. `connect_async` of `tokio-tungstenite` is one of them.
- Libraries written against tokio's own read and write traits (`tokio::io::AsyncRead` and `AsyncWrite`), for example `tokio-rustls`, and `client_async` of `tokio-tungstenite`. The `rt2` stream has the `futures-io` traits and not tokio's, so these libraries do not take it. An adapter between the two families of traits would be needed; this repository has none and none was tested. Use the libraries of the table, which are the same protocols written against `futures-io`.
- Libraries that demand a `Send` stream or a `Send` future for a multi-threaded executor.
- A host-name lookup inside the runtime, as said above.
- UDP, files, signals and child processes: `rt2` has TCP sockets and timers only. Blocking calls go on a thread of your own.

HTTP/2 through `hyper` was not tried. It needs an executor type that is handed to `hyper`, and none was written or tested here.

## A long run

`examples/rt2_soak.rs` keeps two public WebSocket streams and one HTTP request a minute going through the three libraries, in `Idle::Park`. A stream that fails is connected again after a wait that doubles from 1 s to 60 s, and that starts at 1 s again after a connection that gave prices for a minute. A stream that sends nothing for 30 s has failed. So has one that sends no price for 60 s: a stream that lost its subscription may still send heartbeats.

It prints JSON lines. The first one names the commit, the hosts and the limits. Then one line a minute has, for each stream, `messages`, `prices`, `bytes`, `reconnects`, `longest_silence_ms` and `longest_price_silence_ms`, and for the whole program the last HTTP request, the errors by kind, the memory, the CPU time and `parks`, how often the runtime went to sleep in the kernel. `reconnects` counts every try to connect again, the failed ones too, so one outage shows as several. `tests/rt2_soak_local.rs` runs the same code against servers on the same machine that cut the connection, go silent, send garbage, send heartbeats and no price, never answer, show a bad certificate, or send more than the limits allow. `tests/rt2_soak_heap.rs` counts the memory that is allocated and not yet freed while the same code handles four million messages, and in runs of their own 1,000 HTTP requests and 1,000 reconnects after a warm-up: the amount at the end was the same as after the first eighth, but for a few buffers of the client and the test servers.

```sh
RT2_SOAK_COMMIT=$(git rev-parse HEAD) cargo run --release --features rt2-hyper --example rt2_soak
```
