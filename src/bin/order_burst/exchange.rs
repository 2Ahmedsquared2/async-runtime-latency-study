//! The mock exchange: one thread sends the feeds, one takes the orders. Neither ever sleeps, and neither waits for the program.
//!
//! Every message has a time at which it is due, known before the run. An order's delay counts from the due time of the message
//! that asked for it, so a message that this side sent late makes the figure larger and is not lost. How late is in the record.
//!
//! Local, made-up data. No exchange, account or key is involved.
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering::{Acquire, Relaxed, Release}};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use async_runtime_latency::placement::spawn_notifier;
use async_runtime_latency::workloads::{hist, record_ns};
use hdrhistogram::Histogram;

/// Bytes of a feed message and of an order.
pub const MSG: usize = 64;
/// In a flood the groups of all feeds are due at the same moment. One thread cannot write them all in a moment, so it starts this much
/// earlier for each feed, and the program gets no message of a burst before the burst is due and all of it is in the kernel.
const LEAD_PER_FEED_NS: u64 = 25_000;
/// From one burst to the next, in every flood and in every control: a program that has waited longer is colder, so with two different times a
/// flood would differ from its control by more than the other feeds. 16 ms, because 64 feeds are held back for 1.6 ms, a tenth of it, and 32 feeds
/// with 200 messages each take some programs over 8 ms to read on a shared machine.
const BURST_PERIOD_NS: u64 = 16_000_000;
const QUIET_PERIOD_NS: u64 = 4_000_000;
/// How long before a marked message is released the exchange looks at the count of the other feeds' messages: not at the release itself,
/// where the look would be a part of every order's time.
const LOOK_AHEAD: Duration = Duration::from_micros(1);
/// How long the program has for all its connections together.
const CONNECT: Duration = Duration::from_secs(10);
/// How long after the last message the program may still read and send.
const DRAIN: Duration = Duration::from_secs(10);
/// How long the exchange listens for a surplus order.
const SURPLUS: Duration = Duration::from_millis(50);

/// What one workload sends.
#[derive(Clone, Copy)]
pub struct Shape {
    pub feeds: usize,
    group: usize,
    period_ns: u64,
    /// Time from one feed's group to the next one's. 0: all at once.
    slot_ns: u64,
    /// How long before it is due the exchange starts to write a burst that is held back until then. 0: nothing is held back.
    lead_ns: u64,
    /// Every feed gets its group; otherwise only the marked one does, and the others are open and silent.
    all: bool,
}

pub fn shape(wl: &str) -> Option<Shape> {
    // `group` messages for every feed at one time. The messages a second grow with the feeds: 5,000 with 8x10, 400,000 with 32x200.
    let flood = |feeds: usize, group: usize| Shape {
        feeds,
        group,
        period_ns: BURST_PERIOD_NS,
        slot_ns: 0,
        lead_ns: feeds as u64 * LEAD_PER_FEED_NS,
        all: true,
    };
    // A name is feeds x messages. The list is fixed: a name that is not in it is refused, so no run has a shape that nobody described.
    Some(match wl {
        // One message at a time, evenly spread: nothing ever waits for anything.
        "order-calm" => Shape { feeds: 8, group: 1, period_ns: QUIET_PERIOD_NS, slot_ns: QUIET_PERIOD_NS / 8, lead_ns: 0, all: true },
        "order-alone-10" => Shape { all: false, ..flood(8, 10) },
        "order-alone-200" => Shape { all: false, ..flood(8, 200) },
        // The matched control of a flood: as many open feeds, the same hold, and only the marked one sends.
        "order-alone-64x10" => Shape { all: false, ..flood(64, 10) },
        "order-alone-32x200" => Shape { all: false, ..flood(32, 200) },
        "order-burst-8x10" => flood(8, 10),
        "order-burst-32x10" => flood(32, 10),
        "order-burst-64x10" => flood(64, 10),
        "order-burst-32x200" => flood(32, 200),
        _ => return None,
    })
}

/// splitmix64
fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn words(w: [u64; 8]) -> [u8; MSG] {
    let mut b = [0u8; MSG];
    for (to, w) in b.chunks_exact_mut(8).zip(w) {
        to.copy_from_slice(&w.to_le_bytes());
    }
    b
}

/// All that is sent, when, and what must come back. The same for every runtime: it follows from the workload and the length alone.
pub struct Plan {
    pub shape: Shape,
    /// Groups before the measured part, and in all.
    skip: usize,
    groups: usize,
    /// The place of each feed in each group, and the feeds of each group in that order.
    place: Vec<u16>,
    order: Vec<u16>,
}

impl Plan {
    pub fn new(shape: Shape, warm: Duration, measure: Duration) -> Self {
        let count = |d: Duration| usize::try_from(d.as_nanos() / u128::from(shape.period_ns)).expect("group count");
        let skip = count(warm);
        let groups = skip + count(measure).max(1);
        let (mut place, mut order) = (vec![0u16; groups * shape.feeds], Vec::with_capacity(groups * shape.feeds));
        for g in 0..groups {
            let mut o: Vec<u16> = (0..u16::try_from(shape.feeds).expect("few feeds")).collect();
            for i in (1..o.len()).rev() {
                let r = mix(mix(g as u64) ^ i as u64) % (i as u64 + 1);
                o.swap(i, usize::try_from(r).expect("small"));
            }
            for (at, feed) in o.iter().enumerate() {
                place[g * shape.feeds + usize::from(*feed)] = u16::try_from(at).expect("few feeds");
            }
            order.extend(o);
        }
        Plan { shape, skip, groups, place, order }
    }

    /// The feed whose messages can carry a mark. Not the first and not the last connection.
    pub fn marked(&self) -> usize {
        self.shape.feeds / 2
    }

    fn sends(&self, feed: usize) -> bool {
        self.shape.all || feed == self.marked()
    }

    /// Nanoseconds after the start at which this feed's group is due.
    fn due(&self, group: usize, feed: usize) -> u64 {
        let place = if self.shape.all { u64::from(self.place[group * self.shape.feeds + feed]) } else { 0 };
        group as u64 * self.shape.period_ns + place * self.shape.slot_ns
    }

    /// One message in each group of the marked feed asks for an order, at a place that is not the same in every group.
    fn is_marked(&self, feed: usize, seq: usize) -> bool {
        feed == self.marked() && seq % self.shape.group == usize::try_from(mix(!(seq as u64 / self.shape.group as u64)) % self.shape.group as u64).expect("small")
    }

    fn message(&self, feed: usize, seq: usize) -> [u8; MSG] {
        let m = mix(((feed as u64) << 40) | seq as u64);
        words([seq as u64, feed as u64, u64::from(self.is_marked(feed, seq)), m, m ^ 0x5555, m.rotate_left(13), m.rotate_left(29), !m])
    }

    fn order_of(group: usize) -> [u8; MSG] {
        let m = mix(!0 ^ group as u64);
        words([group as u64, 0x006F_7264_6572, m, !m, m.rotate_left(7), m.rotate_left(19), m.rotate_left(37), m ^ 0xAAAA])
    }

    fn sent_to(&self, feed: usize, groups: usize) -> u64 {
        if self.sends(feed) { (groups * self.shape.group) as u64 } else { 0 }
    }
}

/// A counter on a cache line of its own. The program writes one per feed after each message, and the exchange reads those twice in a run.
/// `Shared::foreign` is one too: the program writes it after each message of a feed but the marked one, and the exchange reads it before each
/// release of a marked message.
#[repr(align(128))]
#[derive(Default)]
struct Count(AtomicU64);

struct Shared {
    plan: Plan,
    start: OnceLock<Instant>,
    read: Vec<Count>,
    /// How many groups of every feed are out: in the kernel, and free for the program to read.
    out: Count,
    /// When the message that asks for the order of a group was handed over, in nanoseconds after the start: just before the write, and
    /// for a burst that is held back, when all of it was in the kernel and the program got it.
    handed: Vec<AtomicU64>,
    /// Of each measured group, how many feeds other than the marked one were read to its end.
    done: Vec<AtomicU64>,
    /// Of each group that is not held back, how many feeds other than the marked one were handed their messages. A group that is held back
    /// is out for every feed before the program gets any of it, so it needs no count.
    sent: Vec<AtomicU64>,
    /// Messages that the program took of all feeds but the marked one. Counted without a locked instruction, so it holds for a program that
    /// has one thread only.
    foreign: Count,
    /// `foreign` when the marked message of each group was released, and when the program took it.
    foreign_released: Vec<AtomicU64>,
    foreign_marked: Vec<AtomicU64>,
    /// Of all feeds together, added when a feed ends.
    seen: Mutex<Seen>,
    /// CPU clock of the order thread, for the feed thread to read.
    order_clock: AtomicI32,
    /// Its CPU time when it ended.
    order_ended_us: AtomicU64,
}

impl Shared {
    fn note_release(&self, group: usize) {
        self.foreign_released[group].store(self.foreign.0.load(Relaxed), Relaxed);
    }

    /// Messages of other feeds that the program took between the release of the marked message of this group and the message itself.
    fn foreign_before_mark(&self, group: usize) -> u64 {
        self.foreign_marked[group].load(Relaxed).saturating_sub(self.foreign_released[group].load(Relaxed))
    }
}

/// What the program's side writes down in the measured part.
#[derive(Clone)]
struct Seen {
    /// How long after its due time a feed's group was read to the end.
    delay: Histogram<u64>,
    /// Entry n: the marked messages that were taken while n other feeds had unread messages of the same or an earlier group.
    waiting: Vec<u64>,
}

impl Seen {
    fn new(feeds: usize) -> Self {
        Seen { delay: hist(), waiting: vec![0; feeds] }
    }
}

/// The program's side of one feed: checks every byte, and says when to send an order.
pub struct Feed {
    shared: Arc<Shared>,
    feed: usize,
    next: usize,
    seen: Seen,
}

impl Feed {
    /// The other feeds that are not read to the end of this group. The order waits for this, so it is one load whatever the number of feeds:
    /// a load per feed would cost a runtime with several threads more than the others. Where nothing is held back, a feed counts only once
    /// its messages were handed over, which is a second load.
    fn waiting(&self, group: usize) -> usize {
        let (s, shape) = (&self.shared, &self.shared.plan.shape);
        // First what was read, then what was sent, so that a feed handed over in between waits and is not missing.
        let done = usize::try_from(s.done[group].load(Acquire)).expect("few feeds");
        let others = match (shape.all, shape.lead_ns) {
            (false, _) => 0,
            (true, 0) => usize::try_from(s.sent[group].load(Relaxed)).expect("few feeds"),
            (true, _) => shape.feeds - 1,
        };
        others.saturating_sub(done)
    }

    fn check(&mut self, b: &[u8; MSG]) -> Result<Option<[u8; MSG]>, String> {
        let plan = &self.shared.plan;
        let (seq, group) = (self.next, self.next / plan.shape.group);
        if plan.shape.lead_ns > 0 && seq % plan.shape.group == 0 {
            // The burst is not out yet. The time of the order starts after this wait.
            while self.shared.out.0.load(Acquire) <= group as u64 {
                std::hint::spin_loop();
            }
        }
        if *b != plan.message(self.feed, seq) {
            return Err(format!("feed {}: message {seq} is not the one that was sent", self.feed));
        }
        self.next += 1;
        self.shared.read[self.feed].0.store(self.next as u64, Relaxed);
        if self.feed != plan.marked() {
            let n = &self.shared.foreign.0;
            n.store(n.load(Relaxed) + 1, Relaxed);
        }
        if self.next % plan.shape.group == 0 && group >= plan.skip {
            let now = self.shared.start.get().expect("a message came, so the start is set").elapsed();
            record_ns(&mut self.seen.delay, ns(now).saturating_sub(plan.due(group, self.feed)));
            if self.feed != plan.marked() {
                self.shared.done[group].fetch_add(1, Release);
            }
        }
        if b[16] == 0 {
            return Ok(None);
        }
        let order = Plan::order_of(group);
        self.shared.foreign_marked[group].store(self.shared.foreign.0.load(Relaxed), Relaxed);
        if group >= plan.skip {
            let waiting = self.waiting(group);
            self.seen.waiting[waiting] += 1;
        }
        Ok(Some(order))
    }

    /// Take a message. A wrong one ends the process: a runtime that lost or mixed up bytes has no result.
    pub fn take(&mut self, b: &[u8; MSG]) -> Option<[u8; MSG]> {
        self.check(b).unwrap_or_else(|e| {
            eprintln!("order-burst: {e}");
            std::process::exit(1)
        })
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let mut all = self.shared.seen.lock().expect("no holder panics");
        all.delay.add(&self.seen.delay).expect("the same bounds");
        for (all, own) in all.waiting.iter_mut().zip(&self.seen.waiting) {
            *all += own;
        }
    }
}

fn ns(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// What a good run gives.
pub struct Outcome {
    /// From the due time of the marked message until the whole order was read.
    pub delay: Histogram<u64>,
    pub from_sent: Histogram<u64>,
    pub feed_delay: Histogram<u64>,
    /// Entry n: the orders whose message was taken while n other feeds had unread messages.
    pub waiting: Vec<u64>,
    /// Of each order, the messages of other feeds that the program took after the release of the marked message and before it. Wrong for a
    /// program with several threads.
    pub foreign: Histogram<u64>,
    /// How late the groups, or the bursts that are held back, were handed over.
    pub late: Histogram<u64>,
    pub messages: u64,
    pub messages_per_s: f64,
    /// Messages read in the measured part, over those sent in it.
    pub kept_up_pct: f64,
    /// CPU time of the process in the measured part without the two threads of the exchange.
    pub cpu_ms: u64,
}

struct Sent {
    late: Histogram<u64>,
    read: u64,
    cpu_us: u64,
}

pub struct Exchange {
    pub feeds: SocketAddr,
    pub orders: SocketAddr,
    shared: Arc<Shared>,
    feeder: JoinHandle<Result<Ended, String>>,
}

type Orders = (Histogram<u64>, Histogram<u64>);
/// How the feed thread fared, and the order thread to wait for.
type Ended = (Result<Sent, String>, JoinHandle<Result<Orders, String>>);

fn pin(cpu: Option<usize>) -> Result<(), String> {
    match cpu {
        Some(id) if !core_affinity::set_for_current(core_affinity::CoreId { id }) => Err(format!("could not pin the exchange to CPU {id}")),
        _ => Ok(()),
    }
}

fn prepared(s: TcpStream) -> io::Result<TcpStream> {
    s.set_nodelay(true)?;
    s.set_nonblocking(true)?;
    Ok(s)
}

/// The next connection, or None if none comes before `until`. The listener does not block, so only poll(2) waits.
fn accept(l: &TcpListener, until: Instant) -> io::Result<Option<TcpStream>> {
    loop {
        match l.accept() {
            Ok((s, _)) => return prepared(s).map(Some),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e),
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        let mut p = libc::pollfd { fd: l.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let ms = libc::c_int::try_from(left.as_millis() + 1).unwrap_or(libc::c_int::MAX);
        // SAFETY: `p` is one pollfd, and `l` keeps its descriptor open during the call.
        if unsafe { libc::poll(&mut p, 1, ms) } < 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }
}

/// Every feed connection and the order connection. All of this is before the start of the run is set, so no order's time holds any of it.
fn connections(n: usize, feeds: &TcpListener, orders: &TcpListener) -> Result<(Vec<TcpStream>, TcpStream), String> {
    let until = Instant::now() + CONNECT;
    let next = |l: &TcpListener| accept(l, until).map_err(|e| e.to_string());
    for l in [feeds, orders] {
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
    }
    let mut streams = Vec::with_capacity(n);
    while streams.len() < n {
        let Some(s) = next(feeds)? else { return Err(format!("the program connected to {} of {n} feeds within {CONNECT:?}", streams.len())) };
        streams.push(s);
    }
    let order = next(orders)?.ok_or_else(|| format!("the program connected to {n} of {n} feeds and not to the order port within {CONNECT:?}"))?;
    Ok((streams, order))
}

impl Exchange {
    /// Listen. The run starts when the program has connected to `feeds` once per feed, in the order of the feeds, and then to `orders`.
    /// `cpus`: for the feed thread and for the order thread.
    pub fn start(plan: Plan, cpus: Option<(usize, usize)>) -> io::Result<(Self, Vec<Feed>)> {
        let (feeds_l, orders_l) = (TcpListener::bind("127.0.0.1:0")?, TcpListener::bind("127.0.0.1:0")?);
        let (feeds, orders) = (feeds_l.local_addr()?, orders_l.local_addr()?);
        let n = plan.shape.feeds;
        let shared = Arc::new(Shared {
            start: OnceLock::new(),
            read: (0..n).map(|_| Count::default()).collect(),
            out: Count::default(),
            handed: (0..plan.groups).map(|_| AtomicU64::new(0)).collect(),
            done: (0..plan.groups).map(|_| AtomicU64::new(0)).collect(),
            sent: (0..plan.groups).map(|_| AtomicU64::new(0)).collect(),
            foreign: Count::default(),
            foreign_released: (0..plan.groups).map(|_| AtomicU64::new(0)).collect(),
            foreign_marked: (0..plan.groups).map(|_| AtomicU64::new(0)).collect(),
            seen: Mutex::new(Seen::new(n)),
            order_clock: AtomicI32::new(0),
            order_ended_us: AtomicU64::new(0),
            plan,
        });
        let programs = (0..n).map(|feed| Feed { shared: shared.clone(), feed, next: 0, seen: Seen::new(n) }).collect();
        let s = shared.clone();
        let feeder = spawn_notifier(move || {
            pin(cpus.map(|c| c.0))?;
            // Said here too: a program that sleeps for good never comes to `finish`.
            let (streams, orders) = connections(n, &feeds_l, &orders_l).inspect_err(|e| eprintln!("order-burst: {e}"))?;
            let start = Instant::now() + Duration::from_millis(20);
            s.start.set(start).expect("set once");
            let s2 = s.clone();
            let taker = spawn_notifier(move || {
                let taken = s2.order_thread_starts().and_then(|()| pin(cpus.map(|c| c.1))).and_then(|()| take_orders(orders, &s2, start));
                s2.order_thread_ends();
                taken
            });
            let sent = send_feeds(&streams, &s, start);
            // The feeds close here, also after an error, which ends the program's tasks.
            drop(streams);
            Ok((sent, taker))
        });
        Ok((Exchange { feeds, orders, shared, feeder }, programs))
    }

    /// The program has ended and dropped its feeds. Err says why the run does not count.
    pub fn finish(self) -> Result<Outcome, String> {
        let (sent, taker) = self.feeder.join().map_err(|_| "the feed thread panicked")??;
        let (sent, (delay, from_sent)) = both(sent, taker.join().map_err(|_| "the order thread panicked")?)?;
        let plan = &self.shared.plan;
        for (feed, read) in self.shared.read.iter().enumerate() {
            let (read, want) = (read.0.load(Relaxed), plan.sent_to(feed, plan.groups));
            if read != want {
                return Err(format!("feed {feed}: {read} messages were read of {want}"));
            }
        }
        let groups = plan.groups - plan.skip;
        let messages: u64 = (0..plan.shape.feeds).map(|f| plan.sent_to(f, groups)).sum();
        let seen = self.shared.seen.lock().expect("no holder panics").clone();
        let mut foreign = Histogram::new(3).expect("3 digits are allowed");
        for g in plan.skip..plan.groups {
            foreign.record(self.shared.foreign_before_mark(g)).expect("it grows");
        }
        Ok(Outcome {
            delay,
            from_sent,
            feed_delay: seen.delay,
            waiting: seen.waiting,
            foreign,
            late: sent.late,
            messages,
            messages_per_s: sent.read as f64 * 1e9 / (groups as f64 * plan.shape.period_ns as f64),
            kept_up_pct: sent.read as f64 * 100.0 / messages as f64,
            cpu_ms: sent.cpu_us / 1_000,
        })
    }
}

/// A wrong order closes the order connection, and then the feeds often fail too: say both, the cause first.
fn both<A, B>(feeds: Result<A, String>, orders: Result<B, String>) -> Result<(A, B), String> {
    match (feeds, orders) {
        (Ok(f), Ok(o)) => Ok((f, o)),
        (Err(f), Err(o)) => Err(format!("{o}; {f}")),
        (Err(e), Ok(_)) | (Ok(_), Err(e)) => Err(e),
    }
}

/// None: the thread of this clock has ended.
fn clock_us(clock: libc::clockid_t) -> Option<u64> {
    // SAFETY: a zeroed timespec is valid, and clock_gettime fills it in.
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::clock_gettime(clock, &mut ts) };
    (rc == 0).then(|| u64::try_from(ts.tv_sec).unwrap_or(0) * 1_000_000 + u64::try_from(ts.tv_nsec).unwrap_or(0) / 1_000)
}

impl Shared {
    fn order_thread_starts(&self) -> Result<(), String> {
        let mut clock: libc::clockid_t = 0;
        // SAFETY: the calling thread is alive, and `clock` is where the call puts its answer.
        let rc = unsafe { libc::pthread_getcpuclockid(libc::pthread_self(), &mut clock) };
        if rc != 0 {
            return Err(format!("pthread_getcpuclockid: {}", io::Error::from_raw_os_error(rc)));
        }
        self.order_clock.store(clock, Relaxed);
        Ok(())
    }

    fn order_thread_ends(&self) {
        self.order_ended_us.store(clock_us(libc::CLOCK_THREAD_CPUTIME_ID).unwrap_or(0), Relaxed);
    }

    /// The order thread can end first: 50 ms after the last order, or at a wrong one. Its clock ends with it, its CPU time still counts.
    fn order_cpu_us(&self) -> u64 {
        clock_us(self.order_clock.load(Relaxed)).unwrap_or_else(|| self.order_ended_us.load(Relaxed))
    }

    fn read_so_far(&self) -> u64 {
        self.read.iter().map(|c| c.0.load(Relaxed)).sum()
    }

    /// CPU time of the process without the feed thread, which calls this, and the order thread.
    fn program_cpu_us(&self) -> u64 {
        let own = clock_us(libc::CLOCK_THREAD_CPUTIME_ID).unwrap_or(0) + self.order_cpu_us();
        async_runtime_latency::proc_cpu_us().saturating_sub(own)
    }
}

/// A feed connection, and what the kernel has not taken yet.
struct Out<'a> {
    to: &'a TcpStream,
    owed: Vec<u8>,
}

impl Out<'_> {
    fn push(&mut self) -> Result<(), String> {
        while !self.owed.is_empty() {
            match self.to.write(&self.owed) {
                Ok(n) => drop(self.owed.drain(..n)),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(format!("feed: {e}")),
            }
        }
        Ok(())
    }
}

/// Holds no burst back once the feed thread is done, also after an error: a program that waits for one would never end.
struct AllOut<'a>(&'a Shared);

impl Drop for AllOut<'_> {
    fn drop(&mut self) {
        self.0.out.0.fetch_max(self.0.plan.groups as u64, Release);
    }
}

fn send_feeds(streams: &[TcpStream], s: &Shared, start: Instant) -> Result<Sent, String> {
    let _all_out = AllOut(s);
    let plan = &s.plan;
    let mut out: Vec<Out> = streams.iter().map(|to| Out { to, owed: Vec::new() }).collect();
    // Until `at`, hand over what a full socket did not take before. The clock is read after each write, so that many full sockets do not make
    // the exchange late.
    let wait = |out: &mut Vec<Out>, at: Instant| -> Result<Instant, String> {
        loop {
            let now = Instant::now();
            if now >= at {
                return Ok(now);
            }
            for o in out.iter_mut().filter(|o| !o.owed.is_empty()) {
                o.push()?;
                if Instant::now() >= at {
                    break;
                }
            }
            std::hint::spin_loop();
        }
    };
    let at = |t: u64| start + Duration::from_nanos(t);
    // When to start writing what is due at `t`.
    let write_at = |t: u64| at(t) - Duration::from_nanos(plan.shape.lead_ns);
    let held = plan.shape.lead_ns > 0;
    let (mut late, mut before) = (hist(), (0, 0));
    let mut bytes: Vec<Vec<u8>> = vec![Vec::new(); streams.len()];
    for g in 0..plan.groups {
        // Made ahead, in the pause between two groups.
        for (feed, b) in bytes.iter_mut().enumerate().filter(|(f, _)| plan.sends(*f)) {
            b.clear();
            b.extend((g * plan.shape.group..(g + 1) * plan.shape.group).flat_map(|seq| plan.message(feed, seq)));
        }
        if g == plan.skip {
            wait(&mut out, write_at(g as u64 * plan.shape.period_ns))?;
            before = (s.read_so_far(), s.program_cpu_us());
        }
        let mut handed_over = |feed: usize, now: Instant| {
            if g >= plan.skip {
                record_ns(&mut late, ns(now - at(plan.due(g, feed))));
            }
            if feed == plan.marked() {
                s.handed[g].store(ns(now - start), Relaxed);
            }
        };
        for &feed in &plan.order[g * streams.len()..(g + 1) * streams.len()] {
            let feed = usize::from(feed);
            if !plan.sends(feed) {
                continue;
            }
            let due = write_at(plan.due(g, feed));
            if !held && feed == plan.marked() {
                wait(&mut out, due - LOOK_AHEAD)?;
                s.note_release(g);
            }
            let now = wait(&mut out, due)?;
            if !held {
                handed_over(feed, now);
                if feed != plan.marked() {
                    s.sent[g].fetch_add(1, Relaxed);
                }
            }
            out[feed].owed.extend_from_slice(&bytes[feed]);
            out[feed].push()?;
        }
        if held {
            let due = at(plan.due(g, plan.marked()));
            wait(&mut out, due - LOOK_AHEAD)?;
            s.note_release(g);
            let now = wait(&mut out, due)?;
            handed_over(plan.marked(), now);
        }
        s.out.0.store(g as u64 + 1, Release);
    }
    let end = write_at(plan.groups as u64 * plan.shape.period_ns);
    wait(&mut out, end)?;
    let (read, cpu_us) = (s.read_so_far() - before.0, s.program_cpu_us().saturating_sub(before.1));
    while out.iter().any(|o| !o.owed.is_empty()) {
        if Instant::now() > end + DRAIN {
            return Err("the program did not read its feeds to the end".into());
        }
        for o in &mut out {
            o.push()?;
        }
    }
    Ok(Sent { late, read, cpu_us })
}

fn take_orders(mut from: TcpStream, s: &Shared, start: Instant) -> Result<Orders, String> {
    let plan = &s.plan;
    let limit = start + Duration::from_nanos(plan.groups as u64 * plan.shape.period_ns) + DRAIN;
    let (mut delay, mut from_sent) = (hist(), hist());
    let mut b = [0u8; MSG];
    for g in 0..plan.groups {
        let mut have = 0;
        while have < MSG {
            match from.read(&mut b[have..]) {
                Ok(0) => return Err(format!("the program closed its order connection before order {g}")),
                Ok(n) => have += n,
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => {
                    if Instant::now() > limit {
                        return Err(format!("{} orders did not arrive", plan.groups - g));
                    }
                }
                Err(e) => return Err(format!("orders: {e}")),
            }
        }
        let now = ns(start.elapsed());
        if b != Plan::order_of(g) {
            return Err(format!("a wrong order in place of order {g}"));
        }
        // Order bytes that come before their message are a fault of the program, and `handed` is 0 or later than now.
        let handed = s.handed[g].load(Relaxed);
        if (handed == 0 && g > 0) || handed > now {
            return Err(format!("order {g} came before the message that asks for it"));
        }
        if g >= plan.skip {
            record_ns(&mut delay, now.saturating_sub(plan.due(g, plan.marked())));
            record_ns(&mut from_sent, now - handed);
        }
    }
    from.set_nonblocking(false).and_then(|()| from.set_read_timeout(Some(SURPLUS))).map_err(|e| e.to_string())?;
    match from.read(&mut b) {
        Ok(0) => Ok((delay, from_sent)),
        Ok(_) => Err("an order that no message asked for, after the last one".into()),
        Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => Ok((delay, from_sent)),
        Err(e) => Err(format!("orders: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn all_groups_of_a_burst_are_due_at_once_and_the_marked_ones_place_in_it_moves() {
        let p = Plan::new(shape("order-burst-64x10").unwrap(), 64 * MS, 6_400 * MS);
        assert_eq!((p.skip, p.groups), (4, 404));
        let mut places = std::collections::HashSet::new();
        for g in 0..p.groups {
            assert!((0..64).all(|f| p.due(g, f) == g as u64 * 16_000_000), "group {g}");
            let mut feeds = p.order[g * 64..(g + 1) * 64].to_vec();
            places.insert(feeds.iter().position(|&f| usize::from(f) == p.marked()));
            feeds.sort_unstable();
            assert!((0..64).eq(feeds), "group {g}: every feed is written once");
        }
        assert!(places.len() > 50, "{} places in 404 groups", places.len());
        let calm = Plan::new(shape("order-calm").unwrap(), MS, 40 * MS);
        let mut due: Vec<u64> = (0..8).map(|f| calm.due(3, f)).collect();
        due.sort_unstable();
        assert!(due.iter().enumerate().all(|(i, d)| *d == 12_000_000 + i as u64 * 500_000), "one message each 0.5 ms: {due:?}");
    }

    /// Between floods of one burst size only the number of feeds differs, and the control has the bursts of its floods. The time from one
    /// burst to the next is the same in all of them: a program that has waited longer is colder, and that must not look like a delay.
    #[test]
    fn the_name_of_a_flood_holds_its_feeds_and_its_messages_per_feed() {
        for (wl, feeds, burst, per_s, control) in [
            ("order-burst-8x10", 8, 10, 5_000, Some("order-alone-10")),
            ("order-burst-32x10", 32, 10, 20_000, None),
            ("order-burst-64x10", 64, 10, 40_000, Some("order-alone-64x10")),
            ("order-burst-32x200", 32, 200, 400_000, Some("order-alone-32x200")),
        ] {
            let s = shape(wl).unwrap();
            assert_eq!((s.feeds, s.group, s.all), (feeds, burst, true), "{wl}");
            assert_eq!((feeds * burst) as u64 * 1_000_000_000 / s.period_ns, per_s, "{wl}: messages a second");
            assert!(s.lead_ns * 10 <= s.period_ns, "{wl}: held back for {} of {} ns", s.lead_ns, s.period_ns);
            let alone = shape(&format!("order-alone-{burst}")).unwrap();
            assert_eq!((alone.feeds, alone.group, alone.all), (8, burst, false), "{wl}");
            assert_eq!((s.period_ns, alone.period_ns), (16_000_000, 16_000_000), "{wl} and its control: time between bursts");
            // The matched control differs from its flood in one thing: who sends.
            let Some(control) = control else { continue };
            let c = shape(control).unwrap();
            assert_eq!((c.feeds, c.group, c.period_ns, c.slot_ns, c.lead_ns), (s.feeds, s.group, s.period_ns, s.slot_ns, s.lead_ns), "{control}");
            let p = Plan::new(c, Duration::ZERO, 16 * MS);
            assert_eq!((0..feeds).filter(|&f| p.sends(f)).collect::<Vec<_>>(), [p.marked()], "{control}: only the marked feed sends");
        }
    }

    /// The program's side alone, with nothing sent: `out` groups are free to read.
    fn program(wl: &str, out: u64) -> (Arc<Shared>, Vec<Feed>) {
        async_runtime_latency::placement::remember_start_cpus();
        let (x, feeds) = Exchange::start(Plan::new(shape(wl).unwrap(), Duration::ZERO, 80 * MS), None).unwrap();
        x.shared.start.set(Instant::now()).unwrap();
        x.shared.out.0.store(out, Release);
        (x.shared, feeds)
    }

    #[test]
    fn no_message_of_a_burst_is_taken_before_all_of_it_is_out() {
        let (s, mut feeds) = program("order-burst-8x10", 0);
        let mut feed = feeds.remove(3);
        let first = s.plan.message(3, 0);
        let taken = std::thread::spawn(move || feed.check(&first));
        std::thread::sleep(50 * MS);
        assert!(!taken.is_finished(), "taken before the burst was out");
        s.out.0.store(1, Release);
        assert_eq!(taken.join().unwrap(), Ok(None));
    }

    #[test]
    fn a_marked_message_counts_the_other_feeds_that_have_unread_messages() {
        let (s, mut feeds) = program("order-burst-8x10", 1);
        let read = |f: &mut Feed, n: usize| (0..n).for_each(|seq| { f.check(&s.plan.message(f.feed, seq)).unwrap(); });
        // Of the 7 others, two are read to the end, one all but the last message, and four not at all.
        read(&mut feeds[0], 10);
        read(&mut feeds[7], 10);
        read(&mut feeds[1], 9);
        read(&mut feeds[4], 10);
        assert_eq!(feeds[4].seen.waiting, [0, 0, 0, 0, 0, 1, 0, 0]);
        let (s, mut feeds) = program("order-alone-10", 1);
        (0..10).for_each(|seq| { feeds[4].check(&s.plan.message(4, seq)).unwrap(); });
        assert_eq!(feeds[4].seen.waiting[0], 1, "silent feeds do not wait");
        drop(feeds);
        assert_eq!(s.seen.lock().unwrap().waiting, [1, 0, 0, 0, 0, 0, 0, 0]);
    }

    /// The marks of three groups, with one other feed a group behind, the rest up to date, and the marked feed's own end not counted.
    #[test]
    fn a_feed_that_is_a_group_behind_waits_in_every_group_it_has_not_ended() {
        let (s, mut feeds) = program("order-burst-8x10", 3);
        let read = |f: &mut Feed, seqs: std::ops::Range<usize>| seqs.for_each(|seq| { f.check(&s.plan.message(f.feed, seq)).unwrap(); });
        for g in 0..3 {
            for f in [0, 1, 2, 3, 5, 6] {
                read(&mut feeds[f], g * 10..(g + 1) * 10);
            }
            if g > 0 {
                read(&mut feeds[7], (g - 1) * 10..g * 10);
            }
            read(&mut feeds[4], g * 10..(g + 1) * 10);
        }
        assert_eq!(feeds[4].seen.waiting, [0, 3, 0, 0, 0, 0, 0, 0]);
        assert_eq!(s.done.iter().take(3).map(|d| d.load(Relaxed)).collect::<Vec<_>>(), [7, 7, 6]);
    }

    /// What the program took before the release of a burst does not count for it, and the marked feed's own messages never do.
    #[test]
    fn the_messages_of_other_feeds_between_the_release_and_the_marked_one_are_counted() {
        let (s, mut feeds) = program("order-burst-8x10", 2);
        let read = |f: &mut Feed, seqs: std::ops::Range<usize>| seqs.for_each(|seq| { f.check(&s.plan.message(f.feed, seq)).unwrap(); });
        s.note_release(0);
        read(&mut feeds[0], 0..10);
        read(&mut feeds[1], 0..3);
        read(&mut feeds[4], 0..10);
        // Left over from the first burst when the second one comes out, and then two after it.
        read(&mut feeds[1], 3..8);
        s.note_release(1);
        read(&mut feeds[1], 8..10);
        read(&mut feeds[4], 10..20);
        read(&mut feeds[0], 10..20);
        assert_eq!([s.foreign_before_mark(0), s.foreign_before_mark(1)], [13, 2]);
    }

    /// The first feed is closed by the program, so the exchange fails in the middle of a burst that the other feeds wait for.
    #[test]
    fn a_program_that_waits_for_a_burst_is_let_go_when_the_exchange_fails() {
        let (x, feeds) = start("order-burst-8x10");
        let streams: Vec<_> = feeds.iter().map(|_| TcpStream::connect(x.feeds).unwrap()).collect();
        let _orders = TcpStream::connect(x.orders).unwrap();
        let (done, ended) = std::sync::mpsc::channel::<()>();
        for (i, (mut f, mut s)) in feeds.into_iter().zip(streams).enumerate() {
            let done = done.clone();
            std::thread::spawn(move || {
                let mut b = [0u8; MSG];
                while i > 0 && s.read_exact(&mut b).is_ok() {
                    f.take(&b);
                }
                drop(done);
            });
        }
        drop(done);
        let ended = ended.recv_timeout(Duration::from_secs(20));
        assert_eq!(ended, Err(std::sync::mpsc::RecvTimeoutError::Disconnected), "a feed is still waiting for a burst");
    }

    /// A program that falls asleep before it has connected does not wake up to say so. Four at once, because each takes the whole limit: no
    /// connection, some feeds, every feed but no order connection, and a new feed every 3 s, which must not start the limit again.
    #[test]
    fn a_program_that_does_not_connect_to_everything_fails_the_run() {
        let runs: Vec<_> = [Some(0), Some(3), Some(8), None].into_iter().map(|connected| {
            let (x, _feeds) = start("order-calm");
            let at = x.feeds;
            let (done, ended) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _open: Vec<_> = (0..connected.unwrap_or(0)).map(|_| TcpStream::connect(at).unwrap()).collect();
                if connected.is_none() {
                    std::thread::spawn(move || {
                        let mut open = Vec::new();
                        while let Ok(s) = TcpStream::connect(at) {
                            open.push(s);
                            std::thread::sleep(3_000 * MS);
                        }
                    });
                }
                let _ = done.send(x.finish().map(|_| ()));
            });
            (connected, ended)
        }).collect();
        for (connected, ended) in runs {
            let r = ended.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| panic!("feeds connected: {connected:?}, and the exchange still waits"));
            let says = match connected {
                Some(8) => "connected to 8 of 8 feeds and not to the order port within 10s".into(),
                Some(n) => format!("connected to {n} of 8 feeds within 10s"),
                None => " of 8 feeds within 10s".into(),
            };
            let e = r.unwrap_err();
            assert!(e.contains(&says), "feeds connected: {connected:?}: {e}");
        }
    }

    /// Where the mark stands decides whether a share of calls is used up before it, so it must be anywhere in the group.
    #[test]
    fn one_message_in_each_group_is_marked_and_before_and_after_the_128th_alike() {
        let p = Plan::new(shape("order-burst-32x200").unwrap(), MS, 16_000 * MS);
        let at: Vec<usize> = (0..p.groups * 200).filter(|&s| p.is_marked(p.marked(), s)).collect();
        assert!(at.len() == p.groups && at.iter().enumerate().all(|(g, s)| s / 200 == g));
        let late = at.iter().filter(|&s| s % 200 >= 128).count() as f64 / at.len() as f64;
        assert!((0.30..0.42).contains(&late), "{late} of the marks after the 128th message, 0.36 expected");
        assert!((0..p.groups * 200).all(|s| !p.is_marked(0, s)));
    }

    /// 4 groups before the measured part and 40 in it, whatever the time between them.
    fn start(wl: &str) -> (Exchange, Vec<Feed>) {
        async_runtime_latency::placement::remember_start_cpus();
        let shape = shape(wl).unwrap();
        let groups = |n: u64| Duration::from_nanos(n * shape.period_ns);
        Exchange::start(Plan::new(shape, groups(4), groups(40)), None).unwrap()
    }

    /// A plain program that sends `answer(group, order)`, and `end` after the last message.
    fn trade(answer: impl Fn(usize, [u8; MSG]) -> Vec<u8> + Send + Copy + 'static, end: &[u8]) -> Result<Outcome, String> {
        let (x, feeds) = start("order-burst-8x10");
        let marked = x.shared.plan.marked();
        let streams: Vec<_> = feeds.iter().map(|_| TcpStream::connect(x.feeds).unwrap()).collect();
        let orders = Arc::new(TcpStream::connect(x.orders).unwrap());
        let tasks: Vec<_> = feeds.into_iter().zip(streams).enumerate().map(|(i, (mut f, mut s))| {
            let to = (i == marked).then(|| orders.clone());
            std::thread::spawn(move || {
                let mut b = [0u8; MSG];
                let mut g = 0;
                while s.read_exact(&mut b).is_ok() {
                    if let Some(o) = f.take(&b) {
                        let _ = to.as_ref().unwrap().as_ref().write_all(&answer(g, o));
                        g += 1;
                    }
                }
            })
        }).collect();
        for t in tasks {
            t.join().unwrap();
        }
        let _ = orders.as_ref().write_all(end);
        drop(orders);
        x.finish()
    }

    #[test]
    fn right_orders_count_and_wrong_missing_or_extra_ones_fail_the_run() {
        let r = trade(|_, o| o.to_vec(), &[]).unwrap();
        assert_eq!((r.delay.len(), r.from_sent.len(), r.feed_delay.len(), r.messages), (40, 40, 320, 3_200));
        assert!(r.delay.min() > 1_000);
        let fails = |r: Result<Outcome, String>, says: &str| {
            let e = r.err().unwrap_or_else(|| panic!("accepted, should say: {says}"));
            assert!(e.contains(says), "{e}");
        };
        fails(trade(|g, mut o| { o[63] ^= u8::from(g == 5); o.to_vec() }, &[]), "a wrong order in place of order 5");
        fails(trade(|g, o| if g == 5 { Vec::new() } else { o.to_vec() }, &[]), "a wrong order in place of order 5");
        fails(trade(|g, o| if g == 43 { Vec::new() } else { o.to_vec() }, &[]), "before order 43");
        fails(trade(|_, o| o.to_vec(), &[1]), "after the last one");
    }

    #[test]
    fn a_wrong_order_is_named_before_the_feed_error_that_follows_from_it() {
        let e = |s: &str| Err::<(), _>(s.to_string());
        assert_eq!(both(e("feed: broken pipe"), e("a wrong order")).unwrap_err(), "a wrong order; feed: broken pipe");
        assert_eq!(both(e("feed: broken pipe"), Ok(1)).unwrap_err(), "feed: broken pipe");
        assert_eq!(both(Ok(1), e("a wrong order")).unwrap_err(), "a wrong order");
        assert_eq!(both(Ok(1), Ok(2)), Ok((1, 2)));
    }

    /// Otherwise `cpu_ms` of a good run would hold the whole CPU time of a thread that never sleeps.
    #[test]
    fn the_cpu_time_of_an_order_thread_that_has_ended_still_counts() {
        let (x, _feeds) = start("order-calm");
        let s = x.shared.clone();
        std::thread::spawn(move || {
            s.order_thread_starts().unwrap();
            while clock_us(libc::CLOCK_THREAD_CPUTIME_ID).unwrap() < 30_000 {}
            s.order_thread_ends();
        }).join().unwrap();
        let got = x.shared.order_cpu_us();
        assert!((30_000..1_000_000).contains(&got), "{got} us");
    }

    #[test]
    fn one_wrong_byte_anywhere_in_a_feed_message_is_noticed() {
        let (x, mut feeds) = start("order-calm");
        x.shared.start.set(Instant::now()).unwrap();
        for at in 0..MSG {
            let mut b = x.shared.plan.message(3, 0);
            b[at] ^= 1;
            assert!(feeds[3].check(&b).is_err(), "byte {at}");
        }
        let second = x.shared.plan.message(3, 1);
        assert!(feeds[3].check(&second).is_err(), "the first message is missing");
        assert_eq!(feeds[3].check(&x.shared.plan.message(3, 0)), Ok(None));
    }

    /// Late by 30 ms on purpose: the delay holds it, the time from the hand-over does not.
    #[test]
    fn a_message_sent_late_counts_from_the_time_it_was_due() {
        let (x, feeds) = start("order-calm");
        let s = x.shared.clone();
        drop((x, feeds));
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut to = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let from = prepared(l.accept().unwrap().0).unwrap();
        let start = Instant::now();
        for g in 0..s.plan.groups {
            s.handed[g].store(s.plan.due(g, s.plan.marked()) + 30_000_000, Relaxed);
            to.write_all(&Plan::order_of(g)).unwrap();
        }
        // read after everything was due and handed over
        std::thread::sleep(Duration::from_nanos(s.plan.groups as u64 * s.plan.shape.period_ns) + 40 * MS);
        let (delay, from_sent) = take_orders(from, &s, start).unwrap();
        assert!(delay.min() >= from_sent.min() + 29_000_000, "{} and {}", delay.min(), from_sent.min());
    }
}
