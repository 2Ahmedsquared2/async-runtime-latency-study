//! What is the same for every runtime: who sends to whom, the links between the runtimes, the one task that each of them runs, the
//! thread that sends the first messages, and the checks. Nothing here takes a lock or uses a locked instruction while messages run, so
//! those that a run shows belong to the runtime.
use std::future::Future;
use std::mem::ManuallyDrop;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use async_runtime_latency::workloads::{hist, record_ns};
use hdrhistogram::Histogram;
use serde::Serialize;

const NODES: usize = 4;
/// The thread that sends the first messages, as the start of a link.
const OUTSIDE: usize = NODES;
/// Room in a link. There are never more messages on the way than `MAX_OUT`, so a sender needs no look at how far the receiver is.
const SLOTS: usize = 256;
const MAX_OUT: u64 = 128;
/// Messages at once, in a burst and in the closed loop.
const BATCH: u64 = 32;
/// The rates of docs/tick-to-order.md, in ns.
const STEADY_EVERY: u64 = 100_000;
const BURST_EVERY: u64 = 3_200_000;
/// A message that lies longer than this fails the run.
const TOO_LONG: u64 = 1_000_000_000;
/// After this long without a message a receiver has had every wake that was sent to it. For a planted fault only.
const LONG_ASLEEP: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    /// 0 to 1 to 2 to 3 to 0.
    Ring4,
    /// 0 and 1, and beside them 2 and 3.
    Pairs2,
    /// 0 and 1, and nothing else.
    Pair1,
    /// 0 and 1. The runtimes 2 and 3 run and have nothing to do.
    Pair1Busy,
    /// 1, 2 and 3 wake 0.
    Fanin,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    /// One message that goes round.
    Idle,
    /// One message every 100 us.
    Expected,
    /// 32 messages every 3.2 ms.
    Burst,
    /// 32 messages that go round.
    Peak,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub layout: Layout,
    pub load: Load,
}

/// `<layout>-<load>`
pub fn shape(wl: &str) -> Option<Shape> {
    let (layout, load) = wl.rsplit_once('-')?;
    let layout = match layout {
        "ring4" => Layout::Ring4,
        "pairs2" => Layout::Pairs2,
        "pair1" => Layout::Pair1,
        "pair1-busy" => Layout::Pair1Busy,
        "fanin" => Layout::Fanin,
        _ => return None,
    };
    let load = match load {
        "idle" => Load::Idle,
        "expected" => Load::Expected,
        "burst" => Load::Burst,
        "peak" => Load::Peak,
        _ => return None,
    };
    Some(Shape { layout, load })
}

impl Shape {
    pub fn nodes(self) -> usize {
        if self.layout == Layout::Pair1 { 2 } else { NODES }
    }

    /// Messages go round until the end of the run. Otherwise each has an end of its way.
    fn goes_round(self) -> bool {
        matches!(self.load, Load::Idle | Load::Peak)
    }

    /// Time between two groups of messages from outside, in ns.
    fn every(self) -> Option<u64> {
        match self.load {
            Load::Expected => Some(STEADY_EVERY),
            Load::Burst => Some(BURST_EVERY),
            Load::Idle | Load::Peak => None,
        }
    }

    /// Messages in a group, for each entry.
    fn at_once(self) -> u64 {
        if matches!(self.load, Load::Burst | Load::Peak) { BATCH } else { 1 }
    }

    /// Where messages come in from outside.
    fn entries(self) -> &'static [usize] {
        match (self.layout, self.load) {
            (Layout::Pairs2, _) => &[0, 2],
            (Layout::Fanin, Load::Idle) => &[1],
            (Layout::Fanin, _) => &[1, 2, 3],
            _ => &[0],
        }
    }

    /// Where `at` sends a message that came from `from`, or `None` at the end of its way.
    pub fn next(self, at: usize, from: usize) -> Option<usize> {
        let last = match self.layout {
            Layout::Ring4 | Layout::Fanin => at == 0,
            Layout::Pairs2 | Layout::Pair1 | Layout::Pair1Busy => at % 2 == 0,
        };
        if last && from != OUTSIDE && !self.goes_round() {
            return None;
        }
        Some(match self.layout {
            Layout::Ring4 => (at + 1) % NODES,
            Layout::Pairs2 | Layout::Pair1 | Layout::Pair1Busy => at ^ 1,
            Layout::Fanin if at != 0 => 0,
            // One message visits 1, 2 and 3 in turn. Many go back to where they came from.
            Layout::Fanin if self.load == Load::Idle => from % 3 + 1,
            Layout::Fanin => from,
        })
    }

    /// The hops that count: all between two runtimes. In `fanin` only those to 0; the way back is there to keep the messages coming.
    pub fn counts(self, from: usize, to: usize) -> bool {
        from != OUTSIDE && (self.layout != Layout::Fanin || to == 0)
    }

    /// Every link: the ones from outside, and those on the way of a message.
    fn links(self) -> Vec<(usize, usize)> {
        let mut found: Vec<_> = self.entries().iter().map(|&e| (OUTSIDE, e)).collect();
        let mut i = 0;
        while i < found.len() {
            let (from, at) = found[i];
            if let Some(to) = self.next(at, from) {
                if !found.contains(&(at, to)) {
                    found.push((at, to));
                }
            }
            i += 1;
        }
        found
    }
}

/// Alone on its cache line, and on the one beside it, which the processor loads with it.
#[derive(Default)]
#[repr(align(128))]
struct Padded<T>(T);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Msg {
    /// Its number on the link.
    pub nth: u64,
    /// In ns since the start of the program.
    pub sent: u64,
}

/// From one sender to one receiver. A message is there when the turn of its slot says so.
pub struct Link(Box<[Padded<Slot>]>);

#[derive(Default)]
struct Slot {
    turn: AtomicU64,
    nth: AtomicU64,
    sent: AtomicU64,
}

impl Link {
    pub fn new() -> Self {
        Link((0..SLOTS).map(|_| Padded::default()).collect())
    }

    fn slot(&self, at: u64) -> &Slot {
        &self.0[at as usize % SLOTS].0
    }

    pub fn put(&self, at: u64, m: Msg) {
        let s = self.slot(at);
        s.nth.store(m.nth, Ordering::Relaxed);
        s.sent.store(m.sent, Ordering::Relaxed);
        s.turn.store(at + 1, Ordering::Release);
    }

    /// The message at `at`, if it is there and was sent no later than `by`.
    pub fn take(&self, at: u64, by: u64) -> Option<Msg> {
        let s = self.slot(at);
        if s.turn.load(Ordering::Acquire) != at + 1 {
            return None;
        }
        let m = Msg { nth: s.nth.load(Ordering::Relaxed), sent: s.sent.load(Ordering::Relaxed) };
        (m.sent <= by).then_some(m)
    }
}

/// Written before the first message, then only read, until `stop`.
struct Times {
    epoch: Instant,
    /// A hop counts when its message was sent in here. In ns since `epoch`.
    from: AtomicU64,
    to: AtomicU64,
    stop: AtomicBool,
}

/// What the threads share.
pub struct All {
    pub shape: Shape,
    times: Padded<Times>,
    /// From each runtime and from outside, to each runtime.
    links: [[Option<Link>; NODES]; NODES + 1],
    /// The waker of the task of each runtime, stored at its first poll. Never dropped: the last waker of a compio task ends the process
    /// when it is dropped on another thread, and this one outlives the runtimes.
    wakers: [Padded<ManuallyDrop<OnceLock<Waker>>>; NODES],
    /// Messages at the end of their way. Written by one runtime each.
    ended: [Padded<AtomicU64>; NODES],
    ready: Padded<AtomicUsize>,
    tallies: Mutex<Vec<Tally>>,
}

impl All {
    pub fn new(shape: Shape) -> Self {
        let links = shape.links();
        All {
            shape,
            times: Padded(Times { epoch: Instant::now(), from: AtomicU64::new(u64::MAX), to: AtomicU64::new(u64::MAX), stop: AtomicBool::new(false) }),
            links: std::array::from_fn(|from| std::array::from_fn(|to| links.contains(&(from, to)).then(Link::new))),
            wakers: Default::default(),
            ended: Default::default(),
            ready: Padded::default(),
            tallies: Mutex::default(),
        }
    }

    pub fn now(&self) -> u64 {
        ns(self.times.0.epoch.elapsed())
    }

    fn wake(&self, node: usize) {
        if let Some(w) = self.wakers[node].0.get() {
            w.wake_by_ref();
        }
    }

    /// How many runtimes have polled their task.
    pub fn ready(&self) -> usize {
        self.ready.0.load(Ordering::Acquire)
    }

    fn ended(&self) -> u64 {
        self.ended.iter().map(|e| e.0.load(Ordering::Acquire)).sum()
    }

    /// Every task ends at its next poll. Call until they have.
    pub fn stop(&self) {
        self.times.0.stop.store(true, Ordering::Release);
        (0..NODES).for_each(|n| self.wake(n));
    }

    /// What the runtimes counted. One that did not end is missing.
    pub fn tallies(&self) -> Vec<Tally> {
        let mut v = std::mem::take(&mut *self.tallies.lock().expect("no panic while it is held"));
        v.sort_by_key(|t| t.id);
        v
    }

    /// Send one message and wake its receiver. When it was sent, and when the wake call was over.
    fn send(&self, from: usize, to: usize, out: &mut Out) -> (u64, u64) {
        let link = self.links[from][to].as_ref().expect("the way of a message has only links");
        let fault = out.fault();
        if fault == Some(Fault::NoWake) {
            // The wake of the message before may still be on its way, and its poll would take this one too. Then no wake is missing.
            std::thread::sleep(LONG_ASLEEP);
        }
        let m = Msg { nth: out.nth, sent: self.now() };
        assert!(fault != Some(Fault::Panic), "planted by a test");
        if fault != Some(Fault::Lost) {
            link.put(out.at, m);
            out.at += 1;
        }
        if fault == Some(Fault::Twice) {
            link.put(out.at, m);
            out.at += 1;
        }
        out.nth += 1;
        if fault != Some(Fault::NoWake) {
            self.wake(to);
        }
        (m.sent, self.now())
    }
}

/// What a test plants. The program has none.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum Fault {
    Lost,
    Twice,
    NoWake,
    Panic,
}

/// The sending end of a link. The number of a message and its place are the same as long as none is lost or doubled.
#[derive(Default)]
struct Out {
    at: u64,
    nth: u64,
    #[cfg(test)]
    fault: Option<(Fault, u64)>,
}

impl Out {
    #[cfg(test)]
    fn fault(&self) -> Option<Fault> {
        self.fault.filter(|f| f.1 == self.nth).map(|f| f.0)
    }

    #[cfg(not(test))]
    #[allow(clippy::unused_self)]
    fn fault(&self) -> Option<Fault> {
        None
    }
}

/// The receiving end of a link.
struct In {
    from: usize,
    at: u64,
    /// The number that the next message must have.
    nth: u64,
}

/// What one runtime counted.
pub struct Tally {
    pub id: usize,
    /// From the send of a message to the start of the poll that took it: between runtimes, and from outside.
    pub hops: Histogram<u64>,
    pub entry: Histogram<u64>,
    /// Around the wake call.
    pub wakes: Histogram<u64>,
    pub sent: u64,
    pub taken: u64,
    pub wrong: u64,
    pub over_1s: u64,
    pub hop_max_ns: u64,
    pub polls: u64,
    pub empty_polls: u64,
    /// Polls with another waker than the first.
    pub other_waker: u64,
    /// Where the last poll ran.
    pub cpu: Option<usize>,
}

impl Tally {
    fn new(id: usize) -> Self {
        Tally {
            id,
            hops: hist(),
            entry: hist(),
            wakes: hist(),
            sent: 0,
            taken: 0,
            wrong: 0,
            over_1s: 0,
            hop_max_ns: 0,
            polls: 0,
            empty_polls: 0,
            other_waker: 0,
            cpu: None,
        }
    }
}

/// The task of one runtime: takes what has come over its links, and sends each message on.
pub struct Node {
    pub id: usize,
    all: Arc<All>,
    /// Made on the main thread for all runtimes, and written by each for every message.
    ins: Vec<Padded<In>>,
    outs: [Out; NODES],
    tally: Tally,
}

impl Node {
    pub fn all(all: &Arc<All>) -> Vec<Node> {
        let links = all.shape.links();
        let ins = |id| links.iter().filter(|l| l.1 == id).map(|l| Padded(In { from: l.0, at: 0, nth: 0 })).collect();
        (0..all.shape.nodes()).map(|id| Node { id, all: all.clone(), ins: ins(id), outs: Default::default(), tally: Tally::new(id) }).collect()
    }

    /// Something goes wrong with the `nth` message that this runtime sends to `to`.
    #[cfg(test)]
    pub fn plant(&mut self, to: usize, nth: u64, fault: Fault) {
        self.outs[to].fault = Some((fault, nth));
    }

    /// Where the receiving ends lie, and how many bytes each takes.
    #[cfg(test)]
    pub fn ins_at(&self) -> Vec<(usize, usize)> {
        self.ins.iter().map(|i| (std::ptr::from_ref(i) as usize, size_of_val(i))).collect()
    }
}

impl Future for Node {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let Node { id, all, ins, outs, tally } = self.get_mut();
        let start = all.now();
        tally.polls += 1;
        if let Some(w) = all.wakers[*id].0.get() {
            tally.other_waker += u64::from(!w.will_wake(cx.waker()));
        } else {
            let _ = all.wakers[*id].0.set(cx.waker().clone());
            all.ready.0.fetch_add(1, Ordering::Release);
        }
        let times = &all.times.0;
        let before = tally.taken;
        for Padded(link) in ins {
            let from = link.from;
            let slots = all.links[from][*id].as_ref().expect("made with the same list");
            // One that was sent after the start of this poll stays: its wake comes after the start too, and so brings another poll.
            while let Some(m) = slots.take(link.at, start) {
                link.at += 1;
                tally.taken += 1;
                tally.wrong += u64::from(m.nth != link.nth);
                link.nth = m.nth + 1;
                let hop = start - m.sent;
                tally.over_1s += u64::from(hop > TOO_LONG);
                tally.hop_max_ns = tally.hop_max_ns.max(hop);
                let measured = times.from.load(Ordering::Relaxed)..times.to.load(Ordering::Relaxed);
                if measured.contains(&m.sent) {
                    record_ns(if from == OUTSIDE { &mut tally.entry } else { &mut tally.hops }, hop);
                }
                let over = all.shape.goes_round() && start >= measured.end;
                match all.shape.next(*id, from).filter(|_| !over) {
                    Some(to) => {
                        let (sent, after) = all.send(*id, to, &mut outs[to]);
                        tally.sent += 1;
                        if measured.contains(&sent) {
                            record_ns(&mut tally.wakes, after - sent);
                        }
                    }
                    None => {
                        let ended = &all.ended[*id].0;
                        ended.store(ended.load(Ordering::Relaxed) + 1, Ordering::Release);
                    }
                }
            }
        }
        tally.empty_polls += u64::from(tally.taken == before);
        if !times.stop.load(Ordering::Acquire) {
            return Poll::Pending;
        }
        // SAFETY: takes nothing and only returns a number.
        tally.cpu = usize::try_from(unsafe { libc::sched_getcpu() }).ok();
        let done = std::mem::replace(tally, Tally::new(*id));
        all.tallies.lock().expect("no panic while it is held").push(done);
        Poll::Ready(())
    }
}

/// What the thread outside sent.
pub struct Sent {
    pub issued: u64,
    pub ended: u64,
    pub finished: bool,
    /// How late each group of messages was sent. Empty when messages go round.
    pub late: Histogram<u64>,
}

impl Sent {
    /// None when more ended than were sent: a doubled message ends twice.
    pub fn on_the_way(&self) -> u64 {
        self.issued.saturating_sub(self.ended)
    }
}

/// Send the messages from outside, on this thread, and wait until all have ended.
pub fn drive(all: &All, warm: Duration, measure: Duration) -> Sent {
    let shape = all.shape;
    let start = all.now() + 1_000_000;
    let from = start + ns(warm);
    let to = from + ns(measure);
    all.times.0.from.store(from, Ordering::Release);
    all.times.0.to.store(to, Ordering::Release);
    let mut outs: [Out; NODES] = Default::default();
    let mut s = Sent { issued: 0, ended: 0, finished: false, late: hist() };
    let mut due = start;
    'send: while due < to {
        wait_until(all, due);
        if shape.every().is_some() {
            record_ns(&mut s.late, all.now() - due);
        }
        for _ in 0..shape.at_once() {
            for &entry in shape.entries() {
                let full_since = all.now();
                while s.on_the_way() >= MAX_OUT {
                    s.ended = all.ended();
                    if all.now() - full_since > TOO_LONG {
                        break 'send;
                    }
                    std::hint::spin_loop();
                }
                all.send(OUTSIDE, entry, &mut outs[entry]);
                s.issued += 1;
            }
        }
        match shape.every() {
            Some(every) => due += every,
            None => break,
        }
    }
    std::thread::sleep(Duration::from_nanos(to.saturating_sub(all.now())));
    // Longer than a message may lie, so that one that nobody was woken for is seen as such.
    let until = all.now() + 2 * TOO_LONG;
    loop {
        s.ended = all.ended();
        s.finished = s.ended >= s.issued && all.now() >= to;
        if s.finished || all.now() >= until {
            return s;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Asleep until shortly before, then awake: a sleep alone ends some 50 us late.
fn wait_until(all: &All, due: u64) {
    std::thread::sleep(Duration::from_nanos(due.saturating_sub(all.now()).saturating_sub(200_000)));
    while all.now() < due {
        std::hint::spin_loop();
    }
}

fn ns(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// What the checks look at. Warm-up and the messages from outside are in it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Counts {
    /// Messages from outside, and those of them that came to their end.
    pub issued: u64,
    pub ended: u64,
    /// Over all links.
    pub sent: u64,
    pub taken: u64,
    /// Messages that were not the next one of their link.
    pub wrong: u64,
    pub over_1s: u64,
    pub hop_max_ns: u64,
    /// All messages ended in time.
    pub finished: bool,
}

impl Counts {
    pub fn of(s: &Sent, tallies: &[Tally]) -> Self {
        let sum = |f: fn(&Tally) -> u64| tallies.iter().map(f).sum::<u64>();
        Counts {
            issued: s.issued,
            ended: s.ended,
            sent: s.issued + sum(|t| t.sent),
            taken: sum(|t| t.taken),
            wrong: sum(|t| t.wrong),
            over_1s: sum(|t| t.over_1s),
            hop_max_ns: tallies.iter().map(|t| t.hop_max_ns).max().unwrap_or(0),
            finished: s.finished,
        }
    }

    pub fn failures(&self) -> Vec<String> {
        let mut v = Vec::new();
        let mut say = |bad: bool, text: String| if bad { v.push(text) };
        say(!self.finished, "the messages did not end".into());
        say(self.ended != self.issued, format!("{} of {} messages came to their end", self.ended, self.issued));
        say(self.taken != self.sent, format!("{} of {} sent messages were taken", self.taken, self.sent));
        say(self.wrong > 0, format!("{} messages were lost, doubled or out of order", self.wrong));
        say(self.over_1s > 0, format!("{} hops took over 1 s, the longest {} ns", self.over_1s, self.hop_max_ns));
        v
    }
}
