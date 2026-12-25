//! What is the same for every runtime: the mailboxes, the driver that fills them, the thread that sends the paced messages, and the
//! checks. The state that the tasks share sits behind one lock. All of them run on one thread, so nobody waits for it, and connections
//! with and without a timeout take it equally often.
use std::collections::VecDeque;
use std::future::{poll_fn, Future};
use std::io::Write as _;
use std::net::{SocketAddr, TcpListener};
use std::pin::{pin, Pin};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use async_runtime_latency::placement::spawn_notifier;
use async_runtime_latency::workloads::{hist, record_ns};
use hdrhistogram::Histogram;
use serde::Serialize;

/// The flood keeps this many mailboxes full, and compares blocks of this many messages.
const FULL: usize = 64;
pub const BLOCK: u64 = 4096;
/// The paced part: this many messages of this many bytes in one write, every millisecond.
const BURST: usize = 32;
const MSG: usize = 64;
pub const BURST_BYTES: usize = BURST * MSG;
const EVERY: Duration = Duration::from_millis(1);
/// A timeout that fires later than this after its deadline fails the run.
const LATE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub struct Shape {
    pub timers: usize,
    /// Deadlines in a mixed order. Otherwise each new deadline is later than all others.
    pub mixed: bool,
}

/// `timers-<100, 1000 or 10000>-<usual or mixed>`
pub fn shape(wl: &str) -> Option<Shape> {
    let (n, order) = wl.strip_prefix("timers-")?.split_once('-')?;
    let timers = [100, 1000, 10_000].into_iter().find(|t| t.to_string() == n)?;
    let mixed = match order {
        "usual" => false,
        "mixed" => true,
        _ => return None,
    };
    Some(Shape { timers, mixed })
}

pub struct Plan {
    pub shape: Shape,
    pub warm: Duration,
    pub measure: Duration,
    pub sender_cpu: Option<usize>,
    pub patience: Patience,
}

/// What happens to a run that hangs.
#[derive(Clone, Copy)]
pub struct Patience {
    /// So long after its time it is stopped: the driver returns, and the record says that the messages did not end.
    pub stop: Duration,
    /// So long after that the process ends itself, because the driver did not return: it waits for a socket that never wakes it, or the
    /// runtime's loop spins.
    pub end: Duration,
}

pub const PATIENCE: Patience = Patience { stop: Duration::from_secs(30), end: Duration::from_secs(10) };
/// The exit code of a process that ended itself. It leaves no record.
pub const HUNG: i32 = 4;

/// What the checks look at.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Counts {
    /// Connections with a timeout.
    pub timers: u64,
    /// Timeouts that were set and had not ended, at the start and at the end of the measured part.
    pub live_start: u64,
    pub live_end: u64,
    /// Timeouts that fired after the last message.
    pub fired: u64,
    pub early: u64,
    pub early_by_max_ns: u64,
    pub late_by_max_ns: u64,
    /// Timeouts that fired before the last message. None is due then.
    pub while_running: u64,
    /// Times that a task was woken with no message there and its timeout not over.
    pub empty_polls: u64,
    /// Messages that were not the next one of their connection.
    pub wrong: u64,
    pub sent: u64,
    pub handled: u64,
    /// All messages were sent and handled.
    pub finished: bool,
}

impl Counts {
    pub fn failures(&self) -> Vec<String> {
        let mut v = Vec::new();
        let mut say = |bad: bool, text: String| if bad { v.push(text) };
        say(!self.finished, "the messages did not end".into());
        say(self.handled != self.sent, format!("{} of {} messages were handled", self.handled, self.sent));
        say(self.wrong > 0, format!("{} messages were wrong or out of order", self.wrong));
        say(self.early > 0, format!("{} timeouts fired early, by up to {} ns", self.early, self.early_by_max_ns));
        say(self.while_running > 0, format!("{} timeouts fired while messages ran", self.while_running));
        say(self.fired != self.timers, format!("{} of {} timeouts fired", self.fired, self.timers));
        say(Duration::from_nanos(self.late_by_max_ns) > LATE, format!("a timeout fired {} ns too late", self.late_by_max_ns));
        say(self.live_start != self.timers, format!("{} timeouts of {} were live at the start", self.live_start, self.timers));
        say(self.live_end != self.timers, format!("{} timeouts of {} were live at the end", self.live_end, self.timers));
        say(self.empty_polls > 0, format!("tasks were woken for nothing {} times", self.empty_polls));
        v
    }
}

/// Of connections without a timeout, and with one.
type Both<T> = [T; 2];

pub struct Outcome {
    pub counts: Counts,
    /// What went wrong with the sockets.
    pub error: Option<String>,
    /// Messages in the measured flood, for each kind, and the time that they took.
    pub flood_messages: u64,
    pub flood_time: Both<Duration>,
    /// From the due time of a paced message to the end of the poll that took it.
    pub delay: Both<Histogram<u64>>,
    /// From the moment a paced message was taken to the end of that poll.
    pub inside: Both<Histogram<u64>>,
    /// How late the bursts were sent.
    pub late: Histogram<u64>,
}

impl Outcome {
    /// Why the run failed. Empty for a good run.
    pub fn failures(&self) -> Vec<String> {
        let mut v = self.counts.failures();
        v.extend(self.error.clone());
        v
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Flood,
    Paced,
    Silence,
}

struct State {
    out: Outcome,
    part: Part,
    live: Both<u64>,
    /// First polls, messages handled and timeouts fired in the silence. The driver waits until `done` reaches `goal`.
    done: u64,
    goal: u64,
    driver: Option<Waker>,
    /// The poll that runs now has taken a message or seen its timeout end.
    spoke: bool,
    /// The paced messages of the poll that runs now: when each was due and when it was taken.
    seen: Vec<(Instant, Instant)>,
    /// A run that hangs is stopped here.
    stop_at: Instant,
    stop: bool,
    over: bool,
}

pub struct Shared(Mutex<State>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().expect("no task panics while it holds the lock")
    }

    /// Take the results. Call once, after the runtime has ended.
    pub fn outcome(&self) -> Outcome {
        let mut s = self.lock();
        s.over = true;
        let empty = Outcome::new(0);
        std::mem::replace(&mut s.out, empty)
    }

    /// True when `done` has reached `goal`, false when the run was ended from outside.
    async fn reach(&self, goal: u64) -> bool {
        self.lock().goal = goal;
        poll_fn(|cx| {
            let mut s = self.lock();
            if s.done >= goal || s.stop {
                return Poll::Ready(s.done >= goal);
            }
            s.driver = Some(cx.waker().clone());
            Poll::Pending
        })
        .await
    }

    /// After each poll of a connection's task.
    fn polled(&self, timed: bool, first: bool) {
        let end = Instant::now();
        let mut guard = self.lock();
        let s = &mut *guard;
        if first {
            s.done += 1;
        } else if !s.spoke {
            s.out.counts.empty_polls += 1;
        }
        s.spoke = false;
        for (due, taken) in s.seen.drain(..) {
            record_ns(&mut s.out.delay[usize::from(timed)], ns(end.saturating_duration_since(due)));
            record_ns(&mut s.out.inside[usize::from(timed)], ns(end - taken));
        }
        let wake = if s.done >= s.goal { s.driver.take() } else { None };
        drop(guard);
        if let Some(w) = wake {
            w.wake();
        }
    }
}

impl Outcome {
    fn new(timers: usize) -> Self {
        Outcome {
            counts: Counts { timers: timers as u64, ..Counts::default() },
            error: None,
            flood_messages: 0,
            flood_time: [Duration::ZERO; 2],
            delay: [hist(), hist()],
            inside: [hist(), hist()],
            late: hist(),
        }
    }
}

fn ns(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

pub struct Msg {
    to: usize,
    nth: u64,
    due: Instant,
    taken: Instant,
}

/// The same mailbox for every runtime. It can hold several messages, because on a busy host a task can be behind by more than one burst.
#[derive(Default)]
pub struct Mailbox(Mutex<(VecDeque<Msg>, Option<Waker>)>);

impl Mailbox {
    fn put(&self, m: Msg) {
        let mut b = self.0.lock().expect("a mailbox is never held in a panic");
        b.0.push_back(m);
        let w = b.1.take();
        drop(b);
        if let Some(w) = w {
            w.wake();
        }
    }

    pub fn recv(&self) -> Recv<'_> {
        Recv(self)
    }
}

pub struct Recv<'a>(&'a Mailbox);

impl Future for Recv<'_> {
    type Output = Msg;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Msg> {
        let mut b = self.0 .0.lock().expect("a mailbox is never held in a panic");
        if let Some(mut m) = b.0.pop_front() {
            drop(b);
            m.taken = Instant::now();
            return Poll::Ready(m);
        }
        let old = b.1.replace(cx.waker().clone());
        drop(b);
        drop(old);
        Poll::Pending
    }
}

/// One connection: a task that waits for the next message, with a timeout or without.
pub struct Conn {
    pub id: usize,
    pub timed: bool,
    pub mail: Arc<Mailbox>,
    pub all: Arc<Shared>,
    limit: Duration,
    mixed: bool,
    seed: u64,
    nth: u64,
    deadline: Instant,
}

impl Conn {
    /// Before each wait: how long it may take. The clock is read last, so the runtime's own deadline is never before `deadline`.
    pub fn arm(&mut self) -> Duration {
        let more = if self.mixed { next(&mut self.seed) % ns(self.limit) } else { 0 };
        let limit = self.limit + Duration::from_nanos(more);
        self.all.lock().live[usize::from(self.timed)] += 1;
        self.deadline = Instant::now() + limit;
        limit
    }

    #[cfg(test)]
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// After each wait, with the message or, when the timeout fired, with nothing. False when the connection is at its end.
    pub fn took(&mut self, got: Option<Msg>) -> bool {
        let now = if got.is_none() { Some(Instant::now()) } else { None };
        let mut guard = self.all.lock();
        let s = &mut *guard;
        s.live[usize::from(self.timed)] -= 1;
        s.spoke = true;
        let c = &mut s.out.counts;
        if let Some(m) = got {
            if m.to != self.id || m.nth != self.nth {
                c.wrong += 1;
            }
            self.nth = m.nth + 1;
            c.handled += 1;
            s.done += 1;
            if s.part == Part::Paced {
                s.seen.push((m.due, m.taken));
            }
            return true;
        }
        let now = now.expect("read above");
        if now < self.deadline {
            c.early += 1;
            c.early_by_max_ns = c.early_by_max_ns.max(ns(self.deadline - now));
        } else {
            c.late_by_max_ns = c.late_by_max_ns.max(ns(now - self.deadline));
        }
        if s.part != Part::Silence {
            c.while_running += 1;
            return true;
        }
        c.fired += 1;
        s.done += 1;
        false
    }
}

/// A connection's task, with the end of each of its polls noted.
pub async fn watched<F: Future<Output = ()>>(all: Arc<Shared>, timed: bool, task: F) {
    let mut task = pin!(task);
    let mut first = true;
    poll_fn(move |cx| {
        let p = task.as_mut().poll(cx);
        all.polled(timed, first);
        first = false;
        p
    })
    .await
}

/// Picks connections: any number of different ones at a time, in an order that is the same in every run. Counts the messages of each.
#[derive(Clone)]
struct Pick {
    timers: usize,
    /// The numbers of the connections of one kind, shuffled a little more with each pick.
    order: Both<Vec<usize>>,
    nth: Vec<u64>,
    seed: u64,
}

impl Pick {
    fn new(timers: usize) -> Self {
        // Connections 0 .. timers have a timeout, the others have none.
        Pick { timers, order: [(timers..2 * timers).collect(), (0..timers).collect()], nth: vec![0; 2 * timers], seed: 0x9e37_79b9_7f4a_7c15 }
    }

    /// The `i`-th of a group of different connections, and the number of its message.
    fn one(&mut self, timed: bool, i: usize) -> (usize, u64) {
        let order = &mut self.order[usize::from(timed)];
        let left = (self.timers - i) as u64;
        order.swap(i, i + (next(&mut self.seed) % left) as usize);
        let to = order[i];
        self.nth[to] += 1;
        (to, self.nth[to] - 1)
    }
}

/// Fills the mailboxes. Runs as one task among the others.
pub struct Driver {
    all: Arc<Shared>,
    mail: Vec<Arc<Mailbox>>,
    pick: Pick,
    plan: Plan,
    epoch: Instant,
    goal: u64,
    bursts: u64,
    sender: Option<std::thread::JoinHandle<Result<Histogram<u64>, String>>>,
}

pub struct Program {
    pub all: Arc<Shared>,
    pub conns: Vec<Conn>,
    pub driver: Driver,
}

impl Program {
    pub fn new(plan: Plan) -> Self {
        let (timers, now) = (plan.shape.timers, Instant::now());
        let state = State {
            out: Outcome::new(timers),
            part: Part::Flood,
            live: [0; 2],
            done: 0,
            goal: u64::MAX,
            driver: None,
            spoke: false,
            seen: Vec::with_capacity(BURST),
            stop_at: now + plan.warm + plan.measure + plan.patience.stop,
            stop: false,
            over: false,
        };
        let all = Arc::new(Shared(Mutex::new(state)));
        let mail: Vec<Arc<Mailbox>> = (0..2 * timers).map(|_| Arc::default()).collect();
        // Longer than all messages together, so that none is due before the last of them.
        let limit = plan.warm + plan.measure + Duration::from_secs(1);
        let mut seed = 0x2545_f491_4f6c_dd1d;
        let conns = mail.iter().enumerate();
        let conns = conns.map(|(id, m)| Conn {
            id,
            timed: id < timers,
            mail: m.clone(),
            all: all.clone(),
            limit,
            mixed: plan.shape.mixed,
            seed: next(&mut seed),
            nth: 0,
            deadline: now,
        });
        let conns = conns.collect();
        // Every other burst has a timeout, so their number is even.
        let bursts = (ns(plan.measure / 2) / ns(EVERY) / 2).max(1) * 2;
        let driver = Driver { all: all.clone(), mail, pick: Pick::new(timers), plan, epoch: now, goal: 0, bursts, sender: None };
        Program { all, conns, driver }
    }
}

impl Driver {
    /// One block of messages. How long it took, or `None` when the run was ended from outside.
    async fn block(&mut self, timed: bool) -> Option<Duration> {
        let t = Instant::now();
        for _ in 0..BLOCK / FULL as u64 {
            for i in 0..FULL {
                let (to, nth) = self.pick.one(timed, i);
                self.mail[to].put(Msg { to, nth, due: t, taken: t });
            }
            self.goal += FULL as u64;
            if !self.all.reach(self.goal).await {
                return None;
            }
        }
        Some(t.elapsed())
    }

    /// Blocks with and without a timeout in turn, for so long. False when the run was ended from outside.
    async fn blocks(&mut self, long: Duration, measured: bool) -> bool {
        let start = Instant::now();
        loop {
            self.all.lock().out.counts.sent += 2 * BLOCK;
            let (Some(with), Some(without)) = (self.block(true).await, self.block(false).await) else { return false };
            if measured {
                let o = &mut self.all.lock().out;
                o.flood_messages += BLOCK;
                o.flood_time[1] += with;
                o.flood_time[0] += without;
            }
            if start.elapsed() >= long {
                return true;
            }
        }
    }

    /// Everything before the paced part. False when the run was ended from outside.
    pub async fn flood(&mut self) -> bool {
        let (all, end) = (self.all.clone(), self.plan.patience.end);
        // Placed like the study's other helper threads: away from the CPU of a pinned runtime.
        spawn_notifier(move || loop {
            std::thread::sleep(Duration::from_millis(50));
            let mut s = all.lock();
            if s.over {
                return;
            }
            let now = Instant::now();
            if s.stop && now >= s.stop_at + end {
                // Not eprintln: that panics when nobody reads stderr any more, and then nothing would end the process.
                let _ = writeln!(std::io::stderr(), "many-timers: the run hangs and could not be stopped: no record");
                std::process::exit(HUNG);
            }
            if !s.stop && now >= s.stop_at {
                s.stop = true;
                let w = s.driver.take();
                drop(s);
                w.into_iter().for_each(Waker::wake);
            }
        });
        // Every task has been polled once, so every timeout is set.
        self.goal = 2 * self.plan.shape.timers as u64;
        if !self.all.reach(self.goal).await || !self.blocks(self.plan.warm, false).await {
            return false;
        }
        self.live(|c, n| c.live_start = n);
        self.blocks(self.plan.measure / 2, true).await
    }

    /// Note how many timeouts are live now.
    pub fn live(&self, to: impl FnOnce(&mut Counts, u64)) {
        let mut s = self.all.lock();
        let n = s.live[1];
        to(&mut s.out.counts, n);
    }

    pub fn fail(&self, e: String) {
        self.all.lock().out.error.get_or_insert(e);
    }

    /// The connection to the sender broke. When the sender failed, its own error is the reason, and the socket only shows it.
    pub fn lost(&mut self, e: String) {
        // It may still be on its way out. If it is not, it is left alone: nobody reads any more, so it could write forever.
        let until = Instant::now() + Duration::from_secs(1);
        while self.sender.as_ref().is_some_and(|s| !s.is_finished()) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1));
        }
        if self.sender.as_ref().is_some_and(std::thread::JoinHandle::is_finished) {
            self.sent();
        }
        self.fail(e);
    }

    /// The sender has ended: take its result.
    fn sent(&mut self) {
        match self.sender.take().map(std::thread::JoinHandle::join) {
            Some(Ok(Ok(late))) => self.all.lock().out.late = late,
            Some(Ok(Err(e))) => self.fail(format!("the sender: {e}")),
            _ => self.fail("the sender is gone".into()),
        }
    }

    /// Start the thread that sends the paced messages. It starts when somebody has connected to the address.
    pub fn listen(&mut self) -> Result<SocketAddr, String> {
        let l = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let at = l.local_addr().map_err(|e| e.to_string())?;
        let (pick, epoch, bursts, cpu) = (self.pick.clone(), self.epoch, self.bursts, self.plan.sender_cpu);
        self.all.lock().part = Part::Paced;
        self.sender = Some(spawn_notifier(move || send(&l, pick, epoch, bursts, cpu)));
        Ok(at)
    }

    pub fn bursts(&self) -> u64 {
        self.bursts
    }

    /// Hand out what was read.
    pub fn burst(&mut self, bytes: &[u8]) {
        self.all.lock().out.counts.sent += BURST as u64;
        self.goal += BURST as u64;
        for m in bytes.chunks_exact(MSG) {
            let word = |i: usize| u64::from_le_bytes(m[i * 8..i * 8 + 8].try_into().expect("eight bytes"));
            let (to, nth, due) = (word(0) as usize, word(1), self.epoch + Duration::from_nanos(word(2)));
            match self.mail.get(to) {
                Some(b) if m[24..] == FILL => b.put(Msg { to, nth, due, taken: due }),
                _ => self.all.lock().out.counts.wrong += 1,
            }
        }
    }

    /// No more messages: every timeout must fire now.
    pub async fn silence(&mut self) {
        if !self.all.reach(self.goal).await {
            return;
        }
        self.live(|c, n| {
            c.live_end = n;
            c.finished = true;
        });
        let longest = (self.plan.warm + self.plan.measure + Duration::from_secs(1)) * if self.plan.shape.mixed { 2 } else { 1 };
        {
            let mut s = self.all.lock();
            s.part = Part::Silence;
            s.stop_at = Instant::now() + longest + LATE + Duration::from_millis(500);
        }
        self.goal += self.plan.shape.timers as u64;
        self.all.reach(self.goal).await;
        // The sender ended with its last burst.
        self.sent();
    }
}

const FILL: [u8; MSG - 24] = [0xa5; MSG - 24];

/// The sending thread: one write of 32 messages every millisecond, bursts for connections with and without a timeout in turn.
fn send(l: &TcpListener, mut pick: Pick, epoch: Instant, bursts: u64, cpu: Option<usize>) -> Result<Histogram<u64>, String> {
    // Before anything else that can fail. When a listener closes while the runtime connects to it, Linux can leave the runtime with an open
    // connection that has no other end: its read never returns, and the run hangs instead of saying why the sender failed.
    let (mut s, _) = l.accept().map_err(|e| e.to_string())?;
    if let Some(id) = cpu {
        if !core_affinity::set_for_current(core_affinity::CoreId { id }) {
            return Err(format!("could not run on CPU {id}"));
        }
    }
    s.set_nodelay(true).map_err(|e| e.to_string())?;
    let mut late = hist();
    let first = Instant::now() + Duration::from_millis(5);
    for k in 0..bursts {
        let due = first + EVERY * u32::try_from(k).map_err(|e| e.to_string())?;
        let mut b = Vec::with_capacity(BURST_BYTES);
        for i in 0..BURST {
            let (to, nth) = pick.one(k % 2 == 0, i);
            for word in [to as u64, nth, ns(due - epoch)] {
                b.extend(word.to_le_bytes());
            }
            b.extend(FILL);
        }
        // Asleep until shortly before, then awake: a sleep alone ends some 50 us late.
        std::thread::sleep(due.saturating_duration_since(Instant::now()).saturating_sub(Duration::from_micros(200)));
        while Instant::now() < due {
            std::hint::spin_loop();
        }
        record_ns(&mut late, ns(due.elapsed()));
        s.write_all(&b).map_err(|e| e.to_string())?;
    }
    Ok(late)
}
