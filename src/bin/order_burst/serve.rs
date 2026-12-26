//! The program that every runtime runs: one task per feed, on one connection each. The task of the marked feed also has the order
//! connection, and sends an order when a message asks for one. The loops are the same text for all; only the calls differ.
use std::future::Future;
use std::net::SocketAddr;
use std::pin::{pin, Pin};
use std::task::{Context, Poll};
use std::time::Duration;

use serde_json::{Map, Value};

use crate::exchange::{Feed, MSG};

pub struct Program {
    pub feeds: Vec<Feed>,
    pub marked: usize,
    pub feeds_at: SocketAddr,
    pub orders_at: SocketAddr,
}

/// Bytes that a buffered tokio reads ahead of its caller on each feed: as many as rt2 does (`READ_AHEAD` in src/rt2/net.rs).
const BUFFER: usize = 32 * 1024;

/// What a runtime ships so that one piece of work goes before the rest.
#[derive(Clone, Copy, PartialEq)]
enum Urgent {
    /// Nothing: a task among the others.
    No,
    /// tokio: the task has no share of calls that can be used up (`task::unconstrained`).
    Unconstrained,
    /// One task holds all feeds and looks at the marked one first: `select!` with `biased` (tokio, monoio), `future::or` (smol), `select` (rt2).
    Biased,
    /// smol: two executors, the marked task alone in the first, as in the example `priority` of async-executor.
    Priority,
    /// glommio: a task queue with `Latency::Matters`, and feeds that call `yield_if_needed`.
    Latency,
}

/// The tools and the settings of each runtime.
const RUNTIMES: [(&str, &[&str], &[&str]); 8] = [
    ("tokio", &["unconstrained", "biased"], &["pin_core", "multi_thread", "buffered"]),
    ("smol", &["priority", "biased"], &["pin_core"]),
    ("glommio", &["latency"], &["pin_core", "spin_before_park_us"]),
    ("monoio", &["biased"], &["pin_core"]),
    ("compio", &[], &["pin_core", "event_interval"]),
    ("rt2", &["biased"], &["pin_core", "idle", "read_ahead"]),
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
                "multi_thread" | "read_ahead" | "buffered" => v.is_boolean(),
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
        Ok(s)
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
        let urgent = self.urgent;
        // One thread, as for the others: the executor runs where `block_on` is.
        let (first, second) = (smol::LocalExecutor::new(), smol::LocalExecutor::new());
        let program = async {
            let (marked, others) = connect!(p, smol::net::TcpStream::connect, |s: &smol::net::TcpStream| s.set_nodelay(true).map_err(text));
            let marked = borrowed!(marked);
            let others = others.into_iter().map(|x| borrowed!(feed x));
            if urgent == Urgent::Biased {
                let all = All::new(others);
                biased!(marked, all, |m, o| async { (&mut m).await; true }.or(async { (&mut o).await; false }).await);
                return Ok(());
            }
            let tasks: Vec<_> = others.map(|x| second.spawn(x)).collect();
            if urgent == Urgent::Priority { &first } else { &second }.spawn(marked).await;
            for t in tasks {
                t.await;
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
        use futures_lite::{AsyncReadExt, AsyncWriteExt};
        use glommio::{Latency, LocalExecutorBuilder, Placement, Shares};
        let mut b = LocalExecutorBuilder::new(self.pin.map_or(Placement::Unbound, Placement::Fixed));
        if let Some(us) = self.num("spin_before_park_us") {
            b = b.spin_before_park(Duration::from_micros(us));
        }
        let latency = self.urgent == Urgent::Latency;
        b.spawn(move || async move {
            let (marked, others) = connect!(p, glommio::net::TcpStream::connect, |s: &glommio::net::TcpStream| s.set_nodelay(true).map_err(text));
            let mut tasks = Vec::new();
            if latency {
                // The shares of the queues are 1000 and 100. The feeds look after each message whether they should make way.
                let queue = |shares, l, name| glommio::executor().create_task_queue(Shares::Static(shares), l, name);
                let first = queue(1000, Latency::Matters(Duration::from_micros(100)), "orders");
                let rest = queue(100, Latency::NotImportant, "feeds");
                tasks.push(glommio::spawn_local_into(borrowed!(marked, glommio::yield_if_needed().await), first).map_err(text)?);
                for x in others {
                    tasks.push(glommio::spawn_local_into(borrowed!(feed x, glommio::yield_if_needed().await), rest).map_err(text)?);
                }
            } else {
                tasks.push(glommio::spawn_local(borrowed!(marked)));
                tasks.extend(others.into_iter().map(|x| glommio::spawn_local(borrowed!(feed x))));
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
        let urgent = self.urgent;
        monoio::RuntimeBuilder::<monoio::IoUringDriver>::new().build().map_err(uring)?.block_on(async move {
            let (marked, others) = connect!(p, monoio::net::TcpStream::connect, |s: &monoio::net::TcpStream| s.set_nodelay(true).map_err(text));
            let marked = owned!(marked, |r, back| (r, back));
            let others = others.into_iter().map(|x| owned!(feed x, |r, back| (r, back)));
            if urgent == Urgent::Biased {
                biased!(marked, All::new(others), |m, o| monoio::select! { biased; _ = &mut m => true, _ = &mut o => false });
                return Ok(());
            }
            let mut tasks: Vec<_> = others.map(monoio::spawn).collect();
            tasks.push(monoio::spawn(marked));
            for t in tasks {
                t.await;
            }
            Ok(())
        })
    }

    fn compio(&self, p: Program) -> Done {
        use compio::io::{AsyncReadExt, AsyncWriteExt};
        use compio::BufResult;
        self.pin_here()?;
        let mut b = compio::runtime::RuntimeBuilder::new();
        if let Some(n) = self.num("event_interval") {
            b.event_interval(usize::try_from(n).expect("64 bit"));
        }
        b.build().map_err(uring)?.block_on(async move {
            let (marked, others) = connect!(p, compio::net::TcpStream::connect, nodelay);
            let mut tasks: Vec<_> = others.into_iter().map(|x| compio::runtime::spawn(owned!(feed x, |r, back| BufResult(r, back)))).collect();
            tasks.push(compio::runtime::spawn(owned!(marked, |r, back| BufResult(r, back))));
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
        rt2::Runtime::try_with_config(rt2::config_from_knobs(&self.knobs)?)?.block_on(async move {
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
