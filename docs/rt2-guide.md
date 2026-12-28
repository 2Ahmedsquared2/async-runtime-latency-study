# Using `rt2` when you know tokio

`rt2` is a runtime and nothing more: tasks, timers and TCP sockets on one thread. It holds no exchange connection and sends no order. You bring the protocol code, your own or a library's, and it runs on the runtime the way it would on tokio. This page shows how, for somebody who has written tokio code before. How the runtime works inside is in [`rt2.md`](rt2.md).

Libraries reach the sockets through the standard `futures-io` traits (`AsyncRead`, `AsyncWrite`), which `rt2::TcpStream` has behind the feature `rt2-io`. A library that is written against those traits and does not start tokio's own reactor runs unchanged. Three were run that way, as published, against local servers and against public price feeds: `async-tungstenite` (WebSocket), `futures-rustls` (TLS) and `hyper` (HTTP/1.1). The tests are `tests/rt2_ws_lib.rs` and `tests/rt2_http_lib.rs`.

```toml
[dependencies]
# this repository; `rt2-full` turns on all of `rt2`: the standard traits (`rt2-io`), the hyper adapter (`rt2-hyper`),
# and the host lookup (`rt2-dns`)
async-runtime-latency = { git = "https://github.com/2Ahmedsquared2/async-runtime-latency-study", features = ["rt2-full"] }
futures-util = { version = "0.3", features = ["io"] }
async-tungstenite = "0.35"                                               # default features: no runtime
futures-rustls = { version = "0.26", default-features = false, features = ["ring", "tls12"] }
hyper = { version = "1.5", features = ["client", "http1"] }
http-body-util = "0.1"
webpki-roots = "1"
```

The runtime needs Linux: it waits with `epoll`, `eventfd` and `timerfd`. For now it lives in the crate of the latency study, so this dependency also builds the other runtimes that the study measures.

Three things need care when you come from tokio, and each has its own section below. Everything stays on one thread. An idle runtime uses a whole core unless you choose `Idle::Park`. And a task gets 128 socket calls, sleeps and channel receives in one poll, as on tokio. `rt2::timeout` and `rt2::select` know about that share; a `select` of another library does not.

## From tokio to `rt2`

| tokio | `rt2` |
|---|---|
| `#[tokio::main]`, `Runtime::block_on` | `rt2::Runtime::new().block_on(fut)`. There is no macro. |
| `tokio::spawn` | `rt2::spawn(fut)`, inside `block_on` only. The future must be `'static` and need not be `Send`. |
| `JoinHandle` | Awaiting it gives the output itself, not a `Result`. Dropping it lets the task run on. There is no `abort`. A panic in a task is not caught: it comes out of `block_on`. |
| `tokio::task::yield_now` | `rt2::yield_now()` |
| `tokio::time::sleep`, `sleep_until` | `rt2::sleep`, `rt2::sleep_until` |
| `tokio::time::timeout`, `timeout_at` | `rt2::timeout`, `rt2::timeout_at` |
| `tokio::select!` | `rt2::select(a, b)`, a function for two futures. `a` is asked first, as with tokio's `biased;`. Without that word tokio starts at a random branch. |
| `tokio::join!` | `rt2::join(a, b)`, a function for two futures, and `rt2::join_all` for a handful of the same type |
| `tokio::signal::ctrl_c`, `CancellationToken` of `tokio-util` | `rt2::Shutdown`, for Ctrl-C and SIGTERM. It has no child tokens. After a first Ctrl-C tokio leaves a second one without effect unless you wait for it; here the second ends the process. |
| `tokio::sync::mpsc` from another thread | `rt2::channel`, if the sender need not wait for room; otherwise as it is |
| `tokio::net::TcpStream` | `rt2::TcpStream::connect(addr)`. It takes a `SocketAddr`; for a host name there is `rt2::Resolver::connect`. |
| `tokio::net::lookup_host` | `rt2::Resolver::resolve` |
| `tokio::net::TcpListener` | `rt2::TcpListener::bind("127.0.0.1:9000")`. One task at a time may wait in `accept`; a second task gets an error of the kind `ResourceBusy`. Two calls in one `rt2::join` or `select` are fine. In a `FuturesUnordered`, or after the two have moved to another task together, one of them gets the error. |
| `tokio::io::AsyncReadExt`, `AsyncWriteExt` | `futures_util::io::AsyncReadExt`, `AsyncWriteExt` |
| `TcpStream::into_split` | `TcpStream::split()`, and `reunite` to get the stream back |
| `tokio-rustls` | `futures-rustls` |
| `tokio-tungstenite` | `async-tungstenite` with `client_async` |
| `reqwest` | `hyper`'s connection API with `rt2::hyper_io::HyperIo` |
| The other `tokio::sync` channels, `event-listener` | As they are. They need a waker and nothing else, and `rt2` takes a wake from any thread. |
| `spawn_blocking` | A thread of your own that sends its result through one of those channels. |

`block_on` returns when its own future is done. Tasks that are still running are left as they are, and they are dropped with the runtime. If the `Drop` of a task spawns another task there, whose `Drop` spawns the next, the runtime follows such a chain for 16 rounds. It leaks what is left then and says so on stderr.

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

## Threads started from a pinned runtime

On Linux a new thread takes over the set of cores of the thread that starts it. `pin_core` leaves one core in that set. So a thread that is started after the runtime was made, from inside a task or beside it, sits on the runtime's own core, and with `Idle::NeverPark` the two take turns there. Nothing reports it; the runtime is just late now and then. The same goes for threads that a library starts for you.

- `rt2::Resolver` sees to this for its lookups, as said below.
- Start your helper threads before `Runtime::with_config`. They keep the set that the program was started with.
- A thread that has to start later moves itself first, for example with `core_affinity::set_for_current` on another core. Read the list of cores (`core_affinity::get_core_ids`) before you make the runtime: a pinned thread sees only its own.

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

`TcpStream::connect` takes an address. For a host name there is `rt2::Resolver`, the next section.

## Host names

The system's lookup blocks its thread, for many seconds if a name server is slow. `rt2::Resolver`, behind the feature `rt2-dns`, runs each lookup on a thread of its own, and the loop goes on. Make one for the whole program, and clone it into every task that connects.

```rust
use async_runtime_latency::rt2::{self, Config, Resolver};
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let config = Config::default(); // or with `pin_core: Some(3)`
    // Before the runtime, because that pins this thread. The lookups keep off the cores in this list.
    let resolver = Resolver::new(config.pin_core.as_slice())?;
    let server = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = server.local_addr()?.port();
    rt2::Runtime::with_config(config).block_on(async {
        // At most 2 s for each address of the name, and 10 s for everything.
        let stream = resolver.connect("localhost", port, Duration::from_secs(2), Duration::from_secs(10)).await?;
        assert_eq!(stream.peer_addr()?.port(), port);
        Ok(())
    })
}
```

`connect` tries the addresses one after the other, in the order in which the system gives them, and goes on to the next one after a refusal or when the time for one has passed. `resolve` gives the addresses and connects to none. It has no time limit of its own: put it into an `rt2::timeout`. `Resolver::with` takes a function of yours in place of the system's lookup.

Nothing is cached: every call is a lookup. The addresses are not checked either. Whoever answers for a name can send your program to any address, `127.0.0.1` and those of your own network included. If the name comes from outside, call `resolve`, look at the addresses, and connect to those you allow.

What to know about the threads:

- **The pinned core.** A new thread may run where the thread that started it may run, so a pinned runtime would start its lookups on its own core. A `Resolver` keeps off the cores you name. Name the core of every pinned runtime, not only of this one. Made too late, on a thread that is pinned already, `new` gives an error, but only if you named the core. If a core has two hardware threads, the other one has a number of its own: name it too. A program that changes the CPU sets of your threads from outside can undo this.
- **At most 32 lookups at a time.** One more gets an error of kind `ResourceBusy` at once. Nothing waits in a queue. If the system cannot start a thread, that lookup gets the system's error.
- **Nobody can stop a lookup.** When you give up on one, its thread stays until the system answers or gives up too, and it counts towards the 32 until then. So one name whose lookup hangs, tried again and again, can take all 32 places, and then no other name is looked up. A wait between tries helps only if it is long enough. The time limit of a try plus the wait after it must be well over (the time after which the system gives up) × (the names that may hang) / 32. For one name and a system that gives up after 30 s, that is well over a second. With `rt2::Backoff` count half of its maximum, because the other half of each wait is random; its first waits are shorter still. Or give a name that may hang a `Resolver` of its own. That is safe however long the system tries, because each has its own 32 places. The thread holds neither your task nor the runtime, and the process ends without waiting for it.

## Socket options

`TcpStream` has `set_nodelay`. Every other option is set through the descriptor: a stream and a listener have `AsFd`, and the crate `socket2` (`socket2 = { version = "0.6", features = ["all"] }`) takes that. Tokio's streams work the same way.

```rust
use async_runtime_latency::rt2::{self, TcpListener, TcpStream};
use socket2::{SockRef, TcpKeepalive};
use std::time::Duration;

fn main() -> std::io::Result<()> {
    rt2::Runtime::new().block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        SockRef::from(&listener).set_recv_buffer_size(1 << 16)?; // the streams it accepts inherit this

        let stream = TcpStream::connect(listener.local_addr()?).await?;
        let socket = SockRef::from(&stream);
        // The first question after 10 s of silence, then one every 5 s.
        socket.set_tcp_keepalive(&TcpKeepalive::new().with_time(Duration::from_secs(10)).with_interval(Duration::from_secs(5)))?;
        socket.set_send_buffer_size(1 << 16)?;
        assert!(socket.keepalive()?);
        Ok(())
    })
}
```

Keepalive finds a peer that went away while nobody sends. Linux asks for the first time after two hours unless you set the time. It doubles the buffer size you ask for, up to a limit of the system (`net.core.rmem_max`, `net.core.wmem_max`). Set the options before a `split`.

The descriptor is for options only:

- Leave the socket non-blocking: a blocking one stops the whole core.
- Leave `SO_LINGER` alone. With a time above zero, dropping the stream blocks the core until the peer has acknowledged everything or the time is up, on a non-blocking socket too.
- Read through the stream. It may have read up to 32 KB ahead, so a `recv` on the descriptor gets later bytes first, without an error.
- A duplicate of the descriptor (`try_clone_to_owned`) keeps the connection open after the stream is dropped, and its events can still wake a runtime that sleeps. Drop the duplicate too.

## More messages a second, or each one sooner

A program with small messages can give up some latency for a higher rate, in two ways. A new stream already has the first one: TCP_NODELAY is off until the program turns it on. The second one the program writes itself. No speed is given here, because neither has been measured on `rt2` yet. The test is amendment A26 of `docs/round3-registration.md`. The test program turns TCP_NODELAY on and joins no writes unless a trial asks for it.

- **TCP_NODELAY off.** `rt2` never sets this option, so a new stream has it off, as in tokio. Then the kernel holds a small write back while earlier bytes are not acknowledged yet, and sends what has gathered as one segment. The cost: a message can wait until the peer sends its next message or its delayed acknowledgement. On other runtimes, over loopback, the p99.9 of a burst went from about 4 ms to about 48 ms (A20). Where every message has to leave at once, an order for example, call `set_nodelay(true)` right after `connect` or `accept`.
- **Joined writes.** Read into a large buffer, answer all whole messages in it with one `write_all`, and keep a part of a message for the next read. This works with TCP_NODELAY on, which the program has to turn on; with it off, a joined write smaller than a full segment can wait too. The cost: the first answer leaves only when the last one of that read is ready, so slow work on one message holds up those before it. It gains nothing when each read finds one message. Every connection also needs its own buffer, and the program has to know where a message ends. `src/tput/buffered.rs` has the loop that the test uses.

## Time limits, the first of two, and both

`rt2::timeout(d, f)` gives `Ok` with the result of `f`, or `Err(Elapsed)` when `d` has passed. The clock starts when you call `timeout`, not when you await it. `rt2::select(a, b)` gives `Either::Left` or `Either::Right`, whichever is ready first. `rt2::join(a, b)` waits for both.

The future that loses is dropped, and with it whatever it had done so far. For most waits that is harmless: a sleep, a `recv` on a channel and a single `read` of a stream have taken nothing until they are ready. A `read_exact`, a `write_all` or a request that is half sent does lose its place. Do not put those into a `select` whose other side can win; give them a task of their own. To keep a future instead of dropping it, lend it: `select(&mut tick, ...)`.

```rust
use async_runtime_latency::rt2::{self, Either};
use std::time::Duration;

fn main() {
    rt2::Runtime::new().block_on(async {
        // Values from another thread, and something to do every 5 ms.
        let (tx, mut rx) = rt2::channel(1024);
        let producer = std::thread::spawn(move || {
            for i in 0..100u32 {
                tx.try_send(i).unwrap();
                std::thread::sleep(Duration::from_micros(200));
            }
        });
        let (mut sum, mut ticks) = (0, 0);
        let mut tick = rt2::sleep(Duration::from_millis(5));
        loop {
            // The tick first: it is seldom ready, and the values may come without a pause.
            match rt2::select(&mut tick, rx.recv()).await {
                Either::Left(()) => {
                    ticks += 1;
                    tick = rt2::sleep(Duration::from_millis(5));
                }
                Either::Right(Some(v)) => sum += v,
                Either::Right(None) => break, // every sender is gone
            }
        }
        assert_eq!(sum, 4950);
        assert!(ticks > 0);
        assert!(rt2::timeout(Duration::from_millis(1), std::future::pending::<()>()).await.is_err());
        producer.join().unwrap();
    });
}
```

**The first future of a `select` has priority every time.** Put stop signals and timers first and busy work second. In a loop, a first future that is ready each time hides the second one for good. Code moved from tokio can behave differently here: tokio's `select!` starts with a random branch each time, unless you write `biased;`.

A short sleep can count as busy work too: if more time than its length passes between making it and its first poll, it is ready at once. There is one exception to the priority, for a first future that uses up the task's share of calls. It is described under "128 calls in one poll", with three loops to avoid.

## Values from another thread

`rt2::channel(capacity)` carries values from any thread to the runtime. `try_send` never waits. If the channel is full it gives the value back, and you decide: drop it, count it, or try again. `recv` gives the values in the order in which they went in, and `None` when every sender is gone and nothing is left. When the receiver goes away, `try_send` answers `Closed`, and values that were still waiting are dropped.

There is no `send().await`. A task that has to wait for room uses `tokio::sync::mpsc`, which works on `rt2` as it is.

Let the sending thread run on another core than the runtime. If the kernel stops a thread exactly while it stores a value, the receiver spins until that thread goes on.

## Stopping a program

`rt2::Shutdown` is one stop signal for the whole program. Clone it into every task, and wait for it next to the work. `Shutdown::on_signals()` gives the signal on Ctrl-C and on SIGTERM; `trigger()` gives it from code, on any thread. A second Ctrl-C ends the process at once, so a task that does not stop cannot hold you up. It runs no `atexit` functions, and output that is still in a buffer is lost. Make the `wait()` once, before the loop, and lend it: a new one in each round would enter the list of waiters each time. Call `on_signals` before you make a runtime with `pin_core`: it starts a small thread, which would otherwise be bound to the same core. A program that forks and wants the signal in the child calls it after the fork: a child of a process that has called it before gets an error.

```rust
use async_runtime_latency::rt2::{self, Either, Shutdown};
use std::time::Duration;

fn main() {
    let stop = Shutdown::new(); // in a program: Shutdown::on_signals()?
    rt2::Runtime::new().block_on(async {
        let mut stopped = stop.wait();
        let worker = rt2::spawn(async move {
            let mut rounds = 0;
            while let Either::Right(()) = rt2::select(&mut stopped, rt2::sleep(Duration::from_millis(1))).await {
                rounds += 1; // the work
            }
            rounds // and here it says goodbye to its peer
        });
        rt2::sleep(Duration::from_millis(10)).await;
        stop.trigger();
        // Give the tasks a limited time to end.
        assert!(rt2::timeout(Duration::from_secs(5), worker).await.is_ok());
    });
}
```

## Trying again

`rt2::Backoff::new(first, max)` tells you how long to wait before the next try: about `first`, then twice as long each time, up to `max`. Half of each wait is random, so that many clients that lost the same server do not all come back at once. Call `reset` when the connection has worked for a while, not as soon as it opens, or a server that accepts and then hangs up is asked again and again without a pause.

```rust
use async_runtime_latency::rt2::{self, Backoff};
use std::time::Duration;

fn main() {
    rt2::Runtime::new().block_on(async {
        let mut wait = Backoff::new(Duration::from_millis(1), Duration::from_millis(8));
        let mut tries = 0;
        let connected = loop {
            tries += 1;
            if tries == 4 {
                break "connected"; // here: the connection that works at last
            }
            rt2::sleep(wait.next_wait()).await;
        };
        assert_eq!((connected, wait.tries()), ("connected", 3));
    });
}
```

## 128 calls in one poll

Inside one poll a task may complete 128 socket calls, sleeps and channel receives. After that all of them answer `Pending`, and the task is queued again behind the others. A connection with endless input therefore cannot keep the core from the other tasks, and a library never sees more than an ordinary `Pending`. Tokio gives a task the same share, with the same number.

A read that the runtime serves from its own buffer, without a call into the kernel, counts as a quarter. So with one `read_exact` per message, one poll takes up to 512 small messages that have arrived together, and a ready task may wait that long behind each task in front of it.

A task that sleeps until a deadline, or waits for a message on a quiet socket, waits longer while others read from full buffers: if one task reads, for 1,024 messages before a deadline and 1,536 before a socket, 2,048 if two do and 3,072 if four do. If the main future reads as well, it is 1,536, 3,072 and 4,608. At 5 µs of work per message that is 5 to 23 ms. Every further task that reads adds 512 messages, or about 768 if the main future reads too: by arithmetic, 32 of them make it 17,408 or 26,112 messages, 87 or 131 ms. In `select`, a first future that waits for a socket is served after up to 1,024 messages of the second, if the `select` lives on. If your loop makes a new one each round, add what the rest of the round reads. **Do not leave a cancel on a timer, or one that waits for a fill, to these waits.** If you have such a task, let every task that reads, and the main future, call `rt2::yield_now().await` after each message, as described at the end of this section. By the arithmetic of the loop it then looks at the sockets after about 64 messages, and never after more than 128, where it is 1,024 or 1,536 without, and at the timers after one message of each task that reads. Each message costs one more poll and, if only one task reads, one more trip of the loop. A trip also takes in up to 1,024 wakes from other threads, so a flood of those slows a task that yields alone: 71 to 155 ns a poll on four shared machines (two EPYC 9V74, two Xeon 6975P-C), where it is 13 to 16 ns without other work. Before a task that wakes itself waited for the next trip it was 21 to 29 ns in the same flood. After every 16th message it is still up to about 1,000 for the sockets, so a rare `yield_now` helps little.

The bound counts reads, not messages. A message read as header and body takes two, so a poll takes 256 of them. If you put a buffer of your own in front of the stream, such as a `BufReader`, only the reads that fill it count, and one poll can hand you megabytes of messages. Give way yourself there too. [`rt2.md`](rt2.md#sockets) has the table and the reasons.

A `bind` is one of these calls, whether it works or not. An `accept`, a `connect` or a host lookup that fails at once counts as well, and so does the error for a socket that belongs to another runtime. So a task that tries again without a pause does not stop the others. It does keep the core busy: wait between tries, for example with `rt2::Backoff`.

One thing follows that is easy to miss. The share belongs to the whole task. The future that is polled first can use it up every time, and a sleep polled after it then never completes, even when its deadline has passed.

`rt2::timeout` is not caught by this: when the future inside has used up the share, it reads the clock itself. `rt2::select`, `join` and `join_all` are not either: when one future has used up the share and is still not ready, the one that was asked after it goes first in the next poll. That is the one time when `select` asks its second future first. If the share was gone before the `select` was polled at all, its first future stays first.

A wait remembers whose turn it is only as long as it lives. In a loop that makes a new one each round, a future that is ready can still go unseen, for example in these cases:

- **A wait inside another one**, be it a `select`, a `join` or a `timeout` around one of them. In `loop { select(select(&mut pump, &mut tick), rx.recv()).await }`, a `pump` that uses up every share hides the tick while the channel has values. Put the tick before the pump, or make the inner `select` once, before the loop, and lend it: `select(&mut inner, rx.recv())`.
- **128 calls between two `select`s.** If the rest of the loop uses the whole share each round, or a multiple of it, or leaves less than a whole call, and the second future is ready without a call, a sleep or a receive in first place is only ever asked with nothing left. Put `rt2::yield_now().await` right before the `select`: it then starts with a whole share. This costs one more poll of the task per round.
- **A first future that needs several calls.** If it is made anew each round and the share runs out in the middle of it, the second future goes first; when that one is ready, the calls already made are lost. Make the first future once, before the loop, and lend it.

A `select` of another library knows nothing of this. With `futures_util::future::select`, or `poll` calls written by hand, put the sleep first and the busy stream last.

```rust
use async_runtime_latency::rt2::{self, TcpStream};
use std::io::Write;
use std::time::Duration;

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
        let out = rt2::timeout(Duration::from_millis(50), read_to_the_end).await;
        assert!(out.is_err(), "the deadline ended the reading");
        Ok(())
    })
}
```

The share counts calls, not messages and not time. One read can bring hundreds of small messages, and a WebSocket library hands them over one at a time without another call into the runtime. A loop that takes long over each of them keeps the core for all of them, and meanwhile the runtime looks at no other socket and no timer. Such a loop gives way itself with `rt2::yield_now().await`: the tasks that are ready run, and after a bounded number of polls the runtime looks at its sockets and timers again. `examples/rt2_soak.rs` does it after every message.

The future given to `block_on` has its turn when only tasks that woke themselves are left to run, each after one poll, or after 64 polls if there are more. So a task that hands it messages over a channel and gives way after each does not pile them up, as long as it is not one of many. The same holds the other way round: a task that gives way after each small step runs once for each poll of a main future that reads from full buffers, which can be 512 messages. The same task also runs only once in 64 polls beside tasks that keep waking each other. A task that another one wakes, for example over a channel, does not wait like this: the hand-over comes before the main future reads on, unless the trip of the loop has had its 64 polls, or the task has already woken itself in this trip. Then it stays where it is and runs in the next one. **So do not call `yield_now` after each message in a task that gets its messages from another task.** It would take one for each poll of the main future, and if more than one is sent in a trip they pile up until the channel is full. `recv` gives way without it: when the channel is empty, and after 128 values in one poll. Put long reading into a task and let it give way too.

The other way out is two tasks: a heartbeat in a task of its own is queued like any other and cannot be shut out by a busy socket. Code that never awaits anything of the runtime keeps the core for as long as it runs, as on every cooperative runtime.

The share comes back only when the poll of the task ends. So do not run another library's blocking executor inside a task, for example `futures::executor::block_on` around code that reads a stream, or around a loop that tries a `bind`, a `connect` or a host lookup until it works: once the 128 calls are used, every call answers `Pending` and wakes that executor at once, and it spins without ever going back to the runtime. Spawn a task instead.

## WebSocket over TLS

`futures-rustls` wraps the TCP stream and `async-tungstenite` runs the WebSocket protocol on top. Neither knows which runtime it is on. `examples/rt2_ws_prices.rs` is the complete program for two public price streams. `examples/rt2_feeds/` follows one exchange for as long as it runs: the best 25 levels of each order book checked against the exchange's checksum, a new snapshot after a gap, a new connection after a failure, and a limit on every wait and every buffer.

```rust,no_run
use async_runtime_latency::rt2::{self, Config, Idle, Resolver};
use async_tungstenite::tungstenite::protocol::WebSocketConfig;
use async_tungstenite::tungstenite::Message;
use futures_rustls::pki_types::ServerName;
use futures_rustls::rustls::{ClientConfig, RootCertStore};
use futures_rustls::TlsConnector;
use futures_util::StreamExt;
use std::sync::Arc;
use std::time::Duration;

/// For each step until the feed runs. No library here has a time limit of its own.
const STEP: Duration = Duration::from_secs(10);
/// A feed that says nothing for so long is lost.
const SILENCE: Duration = Duration::from_secs(30);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let host = "stream.example.com";
    let resolver = Resolver::new(&[])?; // no core is pinned here
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let tls = TlsConnector::from(Arc::new(ClientConfig::builder().with_root_certificates(roots).with_no_client_auth()));

    let rt = rt2::Runtime::with_config(Config { idle: Idle::Park, ..Config::default() });
    rt.block_on(async {
        let tcp = resolver.connect(host, 443, STEP / 2, STEP).await?;
        tcp.set_nodelay(true)?;
        let stream = rt2::timeout(STEP, tls.connect(ServerName::try_from(host)?, tcp)).await??;
        // The library's own limits are far too wide for a price feed: see below.
        let limits = WebSocketConfig::default().max_message_size(Some(1 << 20)).max_frame_size(Some(1 << 20)).max_write_buffer_size(1 << 20);
        let open = async_tungstenite::client_async_with_config(format!("wss://{host}/feed"), stream, Some(limits));
        let (mut ws, _response) = rt2::timeout(STEP, open).await??;
        rt2::timeout(STEP, ws.send(Message::text(r#"{"op":"subscribe","channel":"ticker"}"#))).await??;
        while let Some(message) = rt2::timeout(SILENCE, ws.next()).await? {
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
use async_runtime_latency::rt2::{self, hyper_io::HyperIo, Config, Idle, Resolver};
use http_body_util::{BodyExt, Empty, Limited};
use hyper::body::Bytes;
use std::time::Duration;

/// For the connection, and once more for the request with its whole answer. `hyper` has no time limit of its own.
const WHOLE: Duration = Duration::from_secs(10);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let host = "api.example.com";
    let resolver = Resolver::new(&[])?; // no core is pinned here
    let rt = rt2::Runtime::with_config(Config { idle: Idle::Park, ..Config::default() });
    rt.block_on(async {
        let stream = resolver.connect(host, 80, WHOLE / 2, WHOLE).await?;
        let (mut sender, connection) = hyper::client::conn::http1::handshake(HyperIo::new(stream)).await?;
        // The same limit here, so that this task cannot outlive its request for long.
        drop(rt2::spawn(async move {
            let _ = rt2::timeout(WHOLE, connection).await;
        }));
        let request = hyper::Request::get("/price").header(hyper::header::HOST, host).body(Empty::<Bytes>::new())?;
        let answer = async {
            let response = sender.send_request(request).await?;
            // At most one mebibyte of body, whatever the server sends.
            Limited::new(response.into_body(), 1 << 20).collect().await
        };
        let body = rt2::timeout(WHOLE, answer).await?.map_err(|e| e.to_string())?.to_bytes();
        println!("{}", String::from_utf8_lossy(&body));
        Ok(())
    })
}
```

For HTTPS, put the `futures-rustls` stream of the section above inside `HyperIo::new`. `hyper` uses the tokio crate for its channels and nothing of tokio's reactor, so no tokio runtime is started. The adapter needs `hyper` 1.5 or later.

Bound the body and the time, as the block does with `Limited` and `rt2::timeout`: `collect` alone takes whatever the server sends, for as long as it sends.

## What a server can make the libraries hold

A server that is broken or hostile can send without end. These are the libraries' own limits, read in `hyper` 1.13, `tungstenite` 0.30 and `rustls` 0.23; another version may have others. `tests/rt2_lib_limits.rs` tests the ones that are built in. Where the table says "Set" or "Use", `tests/rt2_soak_local.rs` tests a limit of 1 MiB that the program sets, not the default.

| What grows | Limit |
|---|---|
| Head of an HTTP answer | Built into `hyper`: 100 headers, and about 400 KB. `http1::Builder` has `max_headers` and `max_buf_size`. |
| Body of an HTTP answer | **None.** Use `http_body_util::Limited`. |
| Extensions and trailers of a chunked body | Built into `hyper`: 16 KiB each, and 100 trailers. |
| Head of the answer to a WebSocket handshake | Built into `tungstenite`: 124 headers, 64 KiB, and 512 reads. After 64 reads it also gives up if they brought less than 128 bytes each on average, so a server that sends its head in very small pieces is refused with `AttackAttempt`. None of this can be changed. |
| WebSocket message and frame | 64 MiB and 16 MiB. Set `max_message_size` and `max_frame_size`. |
| Answers to pings, while the server does not read | **None.** Set `max_write_buffer_size`. |
| Handshake message of TLS | Built into `rustls`: 64 KiB. |
| Time | **None, in any of them.** Put the connection, the handshakes, each read and each write into an `rt2::timeout`, as the two programs above do. A write waits too, when the server does not read and the buffers between the two are full. |

A read that such a time limit gives up in the middle of a WebSocket frame loses nothing: call `next` again. A time limit around every read costs one timer for each read that has to wait, and with `Idle::Park` also up to one `timerfd_settime` call each time the runtime goes to sleep, when the earliest deadline has changed.

Some answers that a strict client would refuse are accepted. The same tests hold most of what happens then; the rest was read in the sources of the libraries:

- **A WebSocket extension that you did not ask for.** The connection opens. With `permessage-deflate`, the first compressed frame has a reserved bit set, and that is an error. An extension that uses neither a reserved bit nor a reserved opcode would be read as plain data. To refuse the connection yourself, look for `sec-websocket-extensions` in the answer that `client_async` returns.
- **A close code that may not be sent, such as 1006.** You get a `Close` message with code 1002 in its place, not an error.
- **`Content-Length` beside `Transfer-Encoding: chunked`.** `hyper` drops the length and reads the chunks. Your program cannot see that this happened, because the header is gone. With a proxy in between that goes by the length, this can be used to pass off one answer as another (RFC 9112, section 6.3). Do not share such a connection between requests that must not see each other's answers. That covers your own connection only: a proxy that shares its connection to the server between clients has to refuse or repair such an answer itself.
- **`Transfer-Encoding: gzip, chunked`.** There is no error, and the body you get is still packed. Look at the header if your server may do this. If you unpack the body, limit the unpacked size too: `Limited` counts the packed bytes.
- **A `Transfer-Encoding` that does not end in `chunked`, such as `chunked, gzip`.** `hyper` drops a `Content-Length` beside it and reads until the connection ends. You get the bytes as they came, chunk sizes included, and over plain TCP a cut goes unnoticed even if the server gave a length. To refuse this answer and the one before, treat a `Transfer-Encoding` that is there and is anything but `chunked` as an error.
- **A body with no length, which ends with the connection.** Over plain TCP a connection closed too early looks like its end. Over TLS a cut is an error.

After an error in a frame `tungstenite` sends no close frame, so the server is not told why the connection ends.

## What does not run on it

- `reqwest`, and every library that opens its own sockets through tokio or spawns with `tokio::spawn`. They need tokio's reactor on the thread. `connect_async` of `tokio-tungstenite` is one of them.
- Libraries written against tokio's own read and write traits (`tokio::io::AsyncRead` and `AsyncWrite`), for example `tokio-rustls`, and `client_async` of `tokio-tungstenite`. The `rt2` stream has the `futures-io` traits and not tokio's, so these libraries do not take it. An adapter between the two families of traits would be needed; this repository has none and none was tested. Use the libraries of the table, which are the same protocols written against `futures-io`.
- Libraries that demand a `Send` stream or a `Send` future for a multi-threaded executor.
- The system's host lookup on the thread of the runtime: it blocks. Use `rt2::Resolver`.
- UDP, files and child processes: of the operating system `rt2` has TCP sockets, timers and the two stop signals of `Shutdown`. Blocking calls go on a thread of your own.

HTTP/2 through `hyper` was not tried. It needs an executor type that is handed to `hyper`, and none was written or tested here.

## A long run

`examples/rt2_soak.rs` keeps two public WebSocket streams and one HTTP request a minute going through the three libraries, in `Idle::Park`. A stream that fails is connected again after a wait that doubles from 1 s to 60 s, and that starts at 1 s again after a connection that gave prices for a minute. A stream that sends nothing for 30 s has failed. So has one that sends no price for 60 s: a stream that lost its subscription may still send heartbeats.

It prints JSON lines. The first one names the commit, the hosts and the limits. Then one line a minute has, for each stream, `messages`, `prices`, `bytes`, `reconnects`, `longest_silence_ms` and `longest_price_silence_ms`, and for the whole program the last HTTP request, the errors by kind, the memory, the CPU time and `parks`, how often the runtime went to sleep in the kernel. `reconnects` counts every try to connect again, the failed ones too, so one outage shows as several. `tests/rt2_soak_local.rs` runs the same code against servers on the same machine that cut the connection, go silent, send garbage, send heartbeats and no price, never answer, show a bad certificate, or send more than the limits allow. `tests/rt2_soak_heap.rs` counts the memory that is allocated and not yet freed while the same code handles four million messages, and in runs of their own 1,000 HTTP requests and 1,000 reconnects after a warm-up: the amount at the end was the same as after the first eighth, but for a few buffers of the client and the test servers.

```sh
RT2_SOAK_COMMIT=$(git rev-parse HEAD) cargo run --release --features rt2-hyper --example rt2_soak
```
