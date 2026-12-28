//! The program that every runtime runs: one task per feed, on one connection each. The task of the marked feed also has the order
//! connection, and sends an order when a message asks for one. The loops are the same text for all; only the calls differ.
use std::future::Future;
use std::net::SocketAddr;
use std::cell::Cell;
use std::pin::{pin, Pin};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use crate::exchange::{Feed, MSG};

pub struct Program {
    pub feeds: Vec<Feed>,
    pub marked: usize,
    pub feeds_at: SocketAddr,
    pub orders_at: SocketAddr,
}

/// Bytes that a buffered trial reads ahead of its caller on each feed: as many as rt2 does (`READ_AHEAD` in src/rt2/net.rs).
/// tokio, smol (futures-lite) and monoio read through the `BufReader` that they ship, and glommio through its `TcpStream::buffered_with`.
/// compio reads through [`CompioAhead`].
const BUFFER: usize = 32 * 1024;

/// compio's read-ahead, written here and not compio's own. The `BufReader` of compio-io 0.5.0 asks the socket again until a third of its
/// capacity has come since it was last empty, also while messages lie in it unread (`need_fill` in its `src/buffer.rs`). With 32 KiB a burst
/// of 10 messages then waits for the next bursts. This one goes to the socket only when it is empty, as the readers of the others do.
struct CompioAhead {
    s: compio::net::TcpStream,
    buf: Vec<u8>,
    /// The bytes of `buf` that the caller has.
    taken: usize,
}

impl CompioAhead {
    fn new(s: compio::net::TcpStream) -> Self {
        CompioAhead { s, buf: Vec::with_capacity(BUFFER), taken: 0 }
    }
}

impl compio::io::AsyncRead for CompioAhead {
    async fn read<B: compio::buf::IoBufMut>(&mut self, to: B) -> compio::BufResult<usize, B> {
        use compio::buf::{IntoInner, IoBuf};
        if self.taken == self.buf.len() {
            // The kernel gets the buffer for the length of the read. A read that is dropped before it ends would lose it; no trial drops one.
            let mut buf = std::mem::take(&mut self.buf);
            buf.clear();
            self.taken = 0;
            let compio::BufResult(got, buf) = self.s.read(buf.slice(..BUFFER)).await.into_inner();
            self.buf = buf;
            if let Err(e) = got {
                return compio::BufResult(Err(e), to);
            }
        }
        let mut rest = &self.buf[self.taken..];
        let compio::BufResult(got, to) = rest.read(to).await;
        self.taken = self.buf.len() - rest.len();
        compio::BufResult(got, to)
    }
}

/// `turn`: a feed that is not the marked one hands the thread back after each message, so that the marked feed is asked before the next one.
/// The same text for every runtime, and no runtime's own share of calls is needed for it.
static TURN: AtomicBool = AtomicBool::new(false);
/// The planted fault of the before-and-after scorer: nanoseconds that the program stays busy before it writes each order. 0 in every other trial.
static PLANT_NS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// Set by a feed that handed the thread back, and taken by `All`, which then stops its round.
    static TURNED: Cell<bool> = const { Cell::new(false) };
}

/// Pending once, with its own wake, in a trial with `turn`. Ready at once in every other trial.
struct Turn(bool);

fn turn() -> Turn {
    Turn(!TURN.load(Ordering::Relaxed))
}

impl Future for Turn {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }
        self.0 = true;
        TURNED.with(|t| t.set(true));
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

fn planted() {
    let ns = PLANT_NS.load(Ordering::Relaxed);
    if ns > 0 {
        let (t, d) = (Instant::now(), Duration::from_nanos(ns));
        while t.elapsed() < d {
            std::hint::spin_loop();
        }
    }
}

/// What a runtime ships so that one piece of work goes before the rest.
#[derive(Clone, Copy, PartialEq)]
enum Urgent {
    /// Nothing: a task among the others.
    No,
    /// tokio: the task has no share of calls that can be used up (`task::unconstrained`).
    Unconstrained,
    /// One task holds all feeds and looks at the marked one first: `select!` with `biased` (tokio, monoio), `future::or` (smol), `select` (rt2).
    /// glommio and compio ship nothing of the kind. They get `future::or` of futures-lite, the function that smol's trial uses.
    Biased,
    /// smol: two executors, the marked task alone in the first, as in the example `priority` of async-executor.
    Priority,
    /// glommio: a task queue with `Latency::Matters`, and feeds that call `yield_if_needed`.
    Latency,
}

/// The tools and the settings of each runtime.
const RUNTIMES: [(&str, &[&str], &[&str]); 8] = [
    ("tokio", &["unconstrained", "biased"], &["pin_core", "multi_thread", "buffered", "turn", "event_interval"]),
    ("smol", &["priority", "biased"], &["pin_core", "buffered", "turn"]),
    ("glommio", &["latency", "biased"], &["pin_core", "spin_before_park_us", "buffered", "turn"]),
    ("monoio", &["biased"], &["pin_core", "buffered", "turn"]),
    ("compio", &["biased"], &["pin_core", "event_interval", "buffered", "turn"]),
    ("rt2", &["biased"], &["pin_core", "idle", "read_ahead", "turn", "plant_order_ns"]),
    ("plain", &[], &["pin_core"]),
    ("plain-held", &[], &["pin_core"]),
];

pub struct Setup {
    rt: &'static str,
    urgent: Urgent,
    knobs: Map<String, Value>,
    pub pin: Option<usize>,
}

type Done = Result<(), String>;

impl Setup {
    pub fn new(rt: &str, knobs: &Map<String, Value>) -> Result<Self, String> {
        let (rt, tools, settings) = *RUNTIMES.iter().find(|r| r.0 == rt).ok_or_else(|| format!("no runtime {rt}"))?;
        let mut knobs = knobs.clone();
        let urgent = match knobs.remove("urgent") {
            None => Urgent::No,
            Some(u) => {
                let u = u.as_str().unwrap_or("such tool");
                if !tools.contains(&u) {
                    return Err(format!("{rt} has no {u}"));
                }
                match u {
                    "unconstrained" => Urgent::Unconstrained,
                    "biased" => Urgent::Biased,
                    "priority" => Urgent::Priority,
                    _ => Urgent::Latency,
                }
            }
        };
        for (k, v) in &knobs {
            if !settings.contains(&k.as_str()) {
                return Err(format!("unsupported setting {k}"));
            }
            let ok = match k.as_str() {
                "multi_thread" | "read_ahead" | "buffered" | "turn" => v.is_boolean(),
                "idle" => v.is_string(),
                _ => v.is_u64(),
            };
            if !ok {
                return Err(format!("unsupported value {k}={v}"));
            }
        }
        let pin = knobs.get("pin_core").and_then(Value::as_u64).map(|c| usize::try_from(c).expect("64 bit"));
        let s = Setup { rt, urgent, knobs, pin };
        if s.on("multi_thread") && (s.pin.is_some() || s.urgent != Urgent::No || s.on("buffered")) {
            return Err("multi_thread goes with no other setting: it is tokio as it comes".into());
        }
        if s.on("turn") && s.urgent != Urgent::Biased {
            return Err("turn goes with biased only: with a task for each feed there is no one to hand the thread back to".into());
        }
        TURN.store(s.on("turn"), Ordering::Relaxed);
        PLANT_NS.store(s.num("plant_order_ns").unwrap_or(0), Ordering::Relaxed);
        Ok(s)
    }

    /// Every feed is read on the same thread.
    pub fn one_thread(&self) -> bool {
        !self.on("multi_thread")
    }

    fn on(&self, k: &str) -> bool {
        self.knobs.get(k).and_then(Value::as_bool).unwrap_or(false)
    }

    fn num(&self, k: &str) -> Option<u64> {
        self.knobs.get(k).and_then(Value::as_u64)
    }

    fn pin_here(&self) -> Done {
        match self.pin {
            Some(id) if !core_affinity::set_for_current(core_affinity::CoreId { id }) => Err(format!("could not pin to CPU {id}")),
            _ => Ok(()),
        }
    }

    /// Run the program to the end of its feeds. The threads of the process come back only from a runtime whose own thread has ended by then.
    /// All others ran on the calling thread.
    pub fn serve(&self, p: Program) -> Result<Option<Vec<Value>>, String> {
        match self.rt {
            "glommio" => return self.glommio(p).map(Some),
            "tokio" => self.tokio(p),
            "smol" => self.smol(p),
            "monoio" => self.monoio(p),
            "compio" => self.compio(p),
            "rt2" => self.rt2(p),
            other => self.plain(p, other == "plain-held"),
        }?;
        Ok(None)
    }
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// A kernel that refuses io_uring is NOT RUN (exit 3), as in the study's program.
fn uring(e: std::io::Error) -> String {
    match e.raw_os_error() {
        Some(libc::EINVAL | libc::EPERM | libc::ENOSYS) => format!("NOT RUN: kernel refused io_uring setup: {e}"),
        _ => format!("io_uring setup failed: {e}"),
    }
}

/// Connect to every feed in turn and then to the order port: the marked feed with the order connection, and the other feeds.
macro_rules! connect {
    ($p:expr, $connect:path, $nodelay:expr) => {{
        let (mut marked, mut others) = (None, Vec::new());
        for (i, f) in $p.feeds.into_iter().enumerate() {
            let s = $connect($p.feeds_at).await.map_err(text)?;
            $nodelay(&s)?;
            if i == $p.marked { marked = Some((s, f)) } else { others.push((s, f)) }
        }
        let o = $connect($p.orders_at).await.map_err(text)?;
        $nodelay(&o)?;
        let (s, f) = marked.expect("the marked feed is one of the feeds");
        ((s, o, f), others)
    }};
}

/// The two loops for runtimes that read into a borrowed buffer. `$after`, if there is one, runs after each message.
macro_rules! borrowed {
    ($marked:expr $(, $after:expr)?) => {{
        let (mut s, mut to, mut f) = $marked;
        async move {
            let mut b = [0u8; MSG];
            while s.read_exact(&mut b).await.is_ok() {
                if let Some(order) = f.take(&b) {
                    planted();
                    if to.write_all(&order).await.is_err() { break; }
                }
                $($after;)?
            }
        }
    }};
    (feed $feed:expr $(, $after:expr)?) => {{
        let (mut s, mut f) = $feed;
        async move {
            let mut b = [0u8; MSG];
            while s.read_exact(&mut b).await.is_ok() {
                f.take(&b);
                turn().await;
                $($after;)?
            }
        }
    }};
}

/// The same loops for runtimes that take the buffer and hand it back. `$got` is what a call returns: the result and the buffer.
macro_rules! owned {
    ($marked:expr, |$r:ident, $back:ident| $got:pat) => {{
        let (mut s, mut to, mut f) = $marked;
        async move {
            let (mut b, mut o) = (vec![0u8; MSG], vec![0u8; MSG]);
            loop {
                let $got = s.read_exact(b).await;
                b = $back;
                if $r.is_err() { break; }
                if let Some(order) = f.take(b[..].try_into().expect("a whole message")) {
                    planted();
                    o.copy_from_slice(&order);
                    let $got = to.write_all(o).await;
                    o = $back;
                    if $r.is_err() { break; }
                }
            }
        }
    }};
    (feed $feed:expr, |$r:ident, $back:ident| $got:pat) => {{
        let (mut s, mut f) = $feed;
        async move {
            let mut b = vec![0u8; MSG];
            loop {
                let $got = s.read_exact(b).await;
                b = $back;
                if $r.is_err() { break; }
                f.take(b[..].try_into().expect("a whole message"));
                turn().await;
            }
        }
    }};
}

/// All feeds but the marked one as one future. Each time it starts with the next feed, so that none is left out when a
/// runtime stops the task after a number of calls.
struct All<F> {
    of: Vec<Option<Pin<Box<F>>>>,
    first: usize,
}

impl<F: Future<Output = ()>> All<F> {
    fn new(of: impl Iterator<Item = F>) -> Self {
        All { of: of.map(|f| Some(Box::pin(f))).collect(), first: 0 }
    }
}

impl<F: Future<Output = ()>> Future for All<F> {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let n = self.of.len();
        self.first = (self.first + 1) % n.max(1);
        let mut left = false;
        for i in 0..n {
            let at = (self.first + i) % n;
            if let Some(f) = &mut self.of[at] {
                if f.as_mut().poll(cx).is_ready() { self.of[at] = None } else { left = true }
                // A feed handed the thread back after one message: the round ends here, and the next one starts with the feed after it.
                if TURNED.with(|t| t.replace(false)) {
                    self.first = at;
                    return Poll::Pending;
                }
            }
        }
        if left { Poll::Pending } else { Poll::Ready(()) }
    }
}

/// Both to the end, the marked one asked first. `$first` waits until one has ended and says whether that was the marked one.
macro_rules! biased {
    ($marked:expr, $others:expr, |$m:ident, $o:ident| $first:expr) => {{
        let (mut $m, mut $o) = (pin!($marked), pin!($others));
        if $first { $o.await } else { $m.await }
    }};
}

/// tokio's tasks, the same for a feed that is read from its socket and for one that is read through a buffer.
async fn tokio_tasks<R>(urgent: Urgent, marked: (R, tokio::net::TcpStream, Feed), others: Vec<(R, Feed)>) -> Done
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let marked = borrowed!(marked);
    let others = others.into_iter().map(|x| borrowed!(feed x));
    if urgent == Urgent::Biased {
        let all = All::new(others);
        return tokio::spawn(async move {
            biased!(marked, all, |m, o| tokio::select! { biased; () = &mut m => true, () = &mut o => false })
        }).await.map_err(text);
    }
    let mut tasks: Vec<_> = others.map(|x| tokio::spawn(x)).collect();
    tasks.push(if urgent == Urgent::Unconstrained { tokio::spawn(tokio::task::unconstrained(marked)) } else { tokio::spawn(marked) });
    for t in tasks {
        t.await.map_err(text)?;
    }
    Ok(())
}

impl Setup {
    fn tokio(&self, p: Program) -> Done {
        let mut b = if self.on("multi_thread") { tokio::runtime::Builder::new_multi_thread() } else { tokio::runtime::Builder::new_current_thread() };
        self.pin_here()?;
        if let Some(n) = self.num("event_interval") {
            b.event_interval(u32::try_from(n).map_err(text)?);
        }
        let (urgent, buffered) = (self.urgent, self.on("buffered"));
        b.enable_all().build().map_err(text)?.block_on(async move {
            let (marked, others) = connect!(p, tokio::net::TcpStream::connect, |s: &tokio::net::TcpStream| s.set_nodelay(true).map_err(text));
            if !buffered {
                return tokio_tasks(urgent, marked, others).await;
            }
            let ahead = |s| tokio::io::BufReader::with_capacity(BUFFER, s);
            let (s, to, f) = marked;
            tokio_tasks(urgent, (ahead(s), to, f), others.into_iter().map(|(s, f)| (ahead(s), f)).collect()).await
        })
    }

    fn smol(&self, p: Program) -> Done {
        use futures_lite::{AsyncReadExt, AsyncWriteExt, FutureExt};
        use async_runtime_latency::{placement::start_off_cpu, workloads::start_smol_threads};
        // smol's own threads keep the CPUs of the thread that starts them: those of the program, without the runtime's.
        match self.pin {
            Some(cpu) => start_off_cpu(cpu, start_smol_threads)?,
            None => start_smol_threads(),
        }
        self.pin_here()?;
        let (urgent, buffered) = (self.urgent, self.on("buffered"));
        // One thread, as for the others: the executor runs where `block_on` is.
        let (first, second) = (smol::LocalExecutor::new(), smol::LocalExecutor::new());
        let program = async {
            let (marked, others) = connect!(p, smol::net::TcpStream::connect, |s: &smol::net::TcpStream| s.set_nodelay(true).map_err(text));
            // The same tasks for a feed that is read from its socket and for one that is read through smol's `BufReader`.
            macro_rules! tasks {
                ($marked:expr, $others:expr) => {{
                    let marked = borrowed!($marked);
                    let others = $others.into_iter().map(|x| borrowed!(feed x));
                    if urgent == Urgent::Biased {
                        let all = All::new(others);
                        biased!(marked, all, |m, o| async { (&mut m).await; true }.or(async { (&mut o).await; false }).await);
                    } else {
                        let tasks: Vec<_> = others.map(|x| second.spawn(x)).collect();
                        if urgent == Urgent::Priority { &first } else { &second }.spawn(marked).await;
                        for t in tasks {
                            t.await;
                        }
                    }
                }};
            }
            if buffered {
                let ahead = |s| smol::io::BufReader::with_capacity(BUFFER, s);
                let (s, to, f) = marked;
                tasks!((ahead(s), to, f), others.into_iter().map(|(s, f)| (ahead(s), f)).collect::<Vec<_>>());
            } else {
                tasks!(marked, others);
            }
            Ok(())
        };
        if urgent != Urgent::Priority {
            return smol::block_on(second.run(program));
        }
        let run = async {
            loop {
                for _ in 0..200 {
                    first.tick().or(second.tick()).await;
                }
                futures_lite::future::yield_now().await;
            }
        };
        smol::block_on(program.or(run))
    }

    /// glommio starts a thread of its own, which is gone when this returns. So the threads are read on it, after the last message.
    fn glommio(&self, p: Program) -> Result<Vec<Value>, String> {
        use futures_lite::{AsyncReadExt, AsyncWriteExt, FutureExt};
        use glommio::{Latency, LocalExecutorBuilder, Placement, Shares};
        let mut b = LocalExecutorBuilder::new(self.pin.map_or(Placement::Unbound, Placement::Fixed));
        if let Some(us) = self.num("spin_before_park_us") {
            b = b.spin_before_park(Duration::from_micros(us));
        }
        let (urgent, buffered) = (self.urgent, self.on("buffered"));
        b.spawn(move || async move {
            let (marked, others) = connect!(p, glommio::net::TcpStream::connect, |s: &glommio::net::TcpStream| s.set_nodelay(true).map_err(text));
            let mut tasks = Vec::new();
            // The same tasks for a feed that is read from its socket and for one that is read through glommio's own buffer.
            macro_rules! start {
                ($marked:expr, $others:expr) => {{
                    let (marked, others) = ($marked, $others);
                    if urgent == Urgent::Latency {
                        // The shares of the queues are 1000 and 100. The feeds look after each message whether they should make way.
                        let queue = |shares, l, name| glommio::executor().create_task_queue(Shares::Static(shares), l, name);
                        let first = queue(1000, Latency::Matters(Duration::from_micros(100)), "orders");
                        let rest = queue(100, Latency::NotImportant, "feeds");
                        tasks.push(glommio::spawn_local_into(borrowed!(marked, glommio::yield_if_needed().await), first).map_err(text)?);
                        for x in others {
                            tasks.push(glommio::spawn_local_into(borrowed!(feed x, glommio::yield_if_needed().await), rest).map_err(text)?);
                        }
                    } else if urgent == Urgent::Biased {
                        // glommio ships no select. `or` of futures-lite asks its first future first, as in smol's trial.
                        let (marked, all) = (borrowed!(marked), All::new(others.into_iter().map(|x| borrowed!(feed x))));
                        tasks.push(glommio::spawn_local(async move {
                            biased!(marked, all, |m, o| async { (&mut m).await; true }.or(async { (&mut o).await; false }).await)
                        }));
                    } else {
                        tasks.push(glommio::spawn_local(borrowed!(marked)));
                        tasks.extend(others.into_iter().map(|x| glommio::spawn_local(borrowed!(feed x))));
                    }
                }};
            }
            if buffered {
                let ahead = |s: glommio::net::TcpStream| s.buffered_with(glommio::net::Preallocated::new(BUFFER));
                let (s, to, f) = marked;
                start!((ahead(s), to, f), others.into_iter().map(|(s, f)| (ahead(s), f)).collect::<Vec<_>>());
            } else {
                start!(marked, others);
            }
            for t in tasks {
                t.await;
            }
            // The feeds have closed: the exchange took `cpu_ms` before that, and every order is written.
            Ok(crate::threads_here())
        }).map_err(text)?.join().map_err(text)?
    }

    fn monoio(&self, p: Program) -> Done {
        use monoio::io::{AsyncReadRentExt, AsyncWriteRentExt};
        self.pin_here()?;
        let (urgent, buffered) = (self.urgent, self.on("buffered"));
        monoio::RuntimeBuilder::<monoio::IoUringDriver>::new().build().map_err(uring)?.block_on(async move {
            let (marked, others) = connect!(p, monoio::net::TcpStream::connect, |s: &monoio::net::TcpStream| s.set_nodelay(true).map_err(text));
            // The same tasks for a feed that is read from its socket and for one that is read through monoio's `BufReader`.
            macro_rules! tasks {
                ($marked:expr, $others:expr) => {{
                    let marked = owned!($marked, |r, back| (r, back));
                    let others = $others.into_iter().map(|x| owned!(feed x, |r, back| (r, back)));
                    if urgent == Urgent::Biased {
                        biased!(marked, All::new(others), |m, o| monoio::select! { biased; _ = &mut m => true, _ = &mut o => false });
                    } else {
                        let mut tasks: Vec<_> = others.map(monoio::spawn).collect();
                        tasks.push(monoio::spawn(marked));
                        for t in tasks {
                            t.await;
                        }
                    }
                }};
            }
            if buffered {
                let ahead = |s| monoio::io::BufReader::with_capacity(BUFFER, s);
                let (s, to, f) = marked;
                tasks!((ahead(s), to, f), others.into_iter().map(|(s, f)| (ahead(s), f)).collect::<Vec<_>>());
            } else {
                tasks!(marked, others);
            }
            Ok(())
        })
    }

    fn compio(&self, p: Program) -> Done {
        use compio::io::{AsyncReadExt, AsyncWriteExt};
        use compio::BufResult;
        use futures_lite::FutureExt;
        self.pin_here()?;
        let (urgent, buffered) = (self.urgent, self.on("buffered"));
        let mut b = compio::runtime::RuntimeBuilder::new();
        if let Some(n) = self.num("event_interval") {
            b.event_interval(usize::try_from(n).expect("64 bit"));
        }
        b.build().map_err(uring)?.block_on(async move {
            let (marked, others) = connect!(p, compio::net::TcpStream::connect, nodelay);
            let mut tasks = Vec::new();
            // The same tasks for a feed that is read from its socket and for one that is read through `CompioAhead`.
            macro_rules! start {
                ($marked:expr, $others:expr) => {{
                    let marked = owned!($marked, |r, back| BufResult(r, back));
                    let others = $others.into_iter().map(|x| owned!(feed x, |r, back| BufResult(r, back)));
                    if urgent == Urgent::Biased {
                        // compio ships no select. `or` of futures-lite asks its first future first, as in smol's trial.
                        let all = All::new(others);
                        tasks.push(compio::runtime::spawn(async move {
                            biased!(marked, all, |m, o| async { (&mut m).await; true }.or(async { (&mut o).await; false }).await)
                        }));
                    } else {
                        tasks.extend(others.map(compio::runtime::spawn));
                        tasks.push(compio::runtime::spawn(marked));
                    }
                }};
            }
            if buffered {
                let (s, to, f) = marked;
                start!((CompioAhead::new(s), to, f), others.into_iter().map(|(s, f)| (CompioAhead::new(s), f)).collect::<Vec<_>>());
            } else {
                start!(marked, others);
            }
            for t in tasks {
                t.await.map_err(|_| "a task panicked".to_string())?;
            }
            Ok(())
        })
    }

    #[cfg(not(feature = "rt2"))]
    fn rt2(&self, _: Program) -> Done {
        Err("this binary was built without --features rt2".into())
    }

    #[cfg(feature = "rt2")]
    fn rt2(&self, p: Program) -> Done {
        use async_runtime_latency::rt2;
        let urgent = self.urgent;
        let mut knobs = self.knobs.clone();
        knobs.remove("turn");
        knobs.remove("plant_order_ns");
        rt2::Runtime::try_with_config(rt2::config_from_knobs(&knobs)?)?.block_on(async move {
            let (marked, others) = connect!(p, rt2::TcpStream::connect, |s: &rt2::TcpStream| s.set_nodelay(true).map_err(text));
            let marked = borrowed!(marked);
            let others = others.into_iter().map(|x| borrowed!(feed x));
            if urgent == Urgent::Biased {
                biased!(marked, All::new(others), |m, o| matches!(rt2::select(&mut m, &mut o).await, rt2::Either::Left(())));
                return Ok(());
            }
            let mut tasks: Vec<_> = others.map(rt2::spawn).collect();
            tasks.push(rt2::spawn(marked));
            for t in tasks {
                t.await;
            }
            Ok(())
        })
    }

    /// No runtime: one thread that asks each socket in turn, and the marked feed again before every message of another one.
    /// `held` is the planted fault: an order leaves only when a whole turn found nothing to read.
    fn plain(&self, p: Program, held: bool) -> Done {
        use std::io::{ErrorKind, Read, Write};
        use std::net::TcpStream;
        self.pin_here()?;
        struct Conn {
            s: TcpStream,
            f: Feed,
            b: [u8; MSG],
            have: usize,
            open: bool,
        }
        impl Conn {
            /// Read one message if it is there: whether it was, and the order it asks for.
            fn message(&mut self) -> Result<Option<Option<[u8; MSG]>>, String> {
                while self.open {
                    match self.s.read(&mut self.b[self.have..]) {
                        Ok(0) => self.open = false,
                        Ok(n) => {
                            self.have += n;
                            if self.have == MSG {
                                self.have = 0;
                                return Ok(Some(self.f.take(&self.b)));
                            }
                        }
                        Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                        Err(e) if e.kind() == ErrorKind::Interrupted => {}
                        Err(e) => return Err(text(e)),
                    }
                }
                Ok(None)
            }
        }
        let connect = |a: SocketAddr| TcpStream::connect(a).and_then(|s| s.set_nodelay(true).and_then(|()| s.set_nonblocking(true)).map(|()| s)).map_err(text);
        let mut conns = Vec::new();
        for f in p.feeds {
            conns.push(Conn { s: connect(p.feeds_at)?, f, b: [0; MSG], have: 0, open: true });
        }
        let mut to = connect(p.orders_at)?;
        // 64 bytes into an empty socket: a short or refused write does not happen, and would fail the run.
        let mut send = |o: &[u8]| to.write_all(o).map_err(text);
        let mut marked = conns.remove(p.marked);
        let mut kept: Vec<u8> = Vec::new();
        while marked.open || conns.iter().any(|c| c.open) {
            let mut quiet = true;
            for c in &mut conns {
                while let Some(order) = marked.message()? {
                    quiet = false;
                    match order {
                        Some(o) if held => kept.extend(o),
                        Some(o) => send(&o)?,
                        None => {}
                    }
                }
                quiet &= c.message()?.is_none();
            }
            if quiet && !kept.is_empty() {
                send(&kept)?;
                kept.clear();
            }
        }
        Ok(())
    }
}

fn nodelay<S: std::os::fd::AsRawFd>(s: &S) -> Done {
    let v: libc::c_int = 1;
    // SAFETY: a live descriptor, and a pointer to a c_int with its size.
    let rc = unsafe { libc::setsockopt(s.as_raw_fd(), libc::IPPROTO_TCP, libc::TCP_NODELAY, std::ptr::addr_of!(v).cast(), 4) };
    if rc == 0 { Ok(()) } else { Err(format!("TCP_NODELAY: {}", std::io::Error::last_os_error())) }
}
