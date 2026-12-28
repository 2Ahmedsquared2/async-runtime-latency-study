//! What a turn costs when a spawned task wakes itself or another task, on rt2 and on tokio with one thread.
//!
//! Usage: task_turns <runtime> <case> <turns> <out.json>
//! runtimes: tokio, rt2 (build with --features rt2)
//! cases, in ns a turn: `yield-1` and `yield-32` (that many tasks that only yield; a turn is one poll of one of them) and `ping-pong`
//! (two tasks that pass one message to and fro over two channels; a turn is one message). `<case>-beside` is the same beside a timer
//! that is an hour away and a connection on which nothing arrives. A tenth of <turns> runs first and is not timed.
//! case `handover`, without a clock: the two tasks of `ping-pong` beside a main future that reads single bytes from a full buffer and
//! yields after 512 of them. How many bytes does it read between the send of one task and the run of the other? <turns> is not used.
//! ARL_KNOBS: `pin_core`.
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// What `handover` reads, in bytes. Less than the buffer of either runtime.
const READS: u64 = 16_384;
/// As many reads as rt2 allows from its buffer in one poll. Tokio's `BufReader` has no such limit, so the reader gives way itself.
const READS_PER_POLL: u64 = 512;

/// The turns of all tasks together. Everything runs on one thread; the atomics are there because tokio's `spawn` asks for `Send`.
struct Turns {
    warm: u64,
    all: u64,
    done: AtomicU64,
    start: OnceLock<Instant>,
    end: OnceLock<Instant>,
}

impl Turns {
    fn new(turns: u64) -> Arc<Self> {
        let warm = turns / 10;
        Arc::new(Turns { warm, all: warm + turns, done: AtomicU64::new(0), start: OnceLock::new(), end: OnceLock::new() })
    }

    /// Counts a turn. False when there are none left.
    fn next(&self) -> bool {
        let n = self.done.load(Relaxed);
        if n == self.warm {
            let _ = self.start.set(Instant::now());
        }
        if n == self.all {
            let _ = self.end.set(Instant::now()); // the other tasks come here later, and the first time stays
            return false;
        }
        self.done.store(n + 1, Relaxed);
        true
    }

    fn ns_per_turn(&self) -> f64 {
        let (start, end) = (self.start.get().expect("the warm-up is over"), self.end.get().expect("all turns are done"));
        (*end - *start).as_secs_f64() * 1e9 / (self.all - self.warm) as f64
    }
}

/// What the main future has read, and for each message that was sent meanwhile how much of it before the message arrived.
#[derive(Default)]
struct Handovers {
    reading: AtomicBool,
    over: AtomicBool,
    read: AtomicU64,
    waited: Mutex<Vec<u64>>,
}

impl Handovers {
    /// A message arrived, with what had been read when it was sent, if the reading had begun. Gives what goes with the next one,
    /// or `None` when the reading is over.
    fn arrived(&self, sent_at: Option<u64>) -> Option<Option<u64>> {
        let read = self.read.load(Relaxed);
        if let Some(then) = sent_at {
            self.waited.lock().unwrap().push(read - then);
        }
        (!self.over.load(Relaxed)).then(|| self.reading.load(Relaxed).then_some(read))
    }

    fn record(&self) -> Value {
        let mut w = self.waited.lock().unwrap().clone();
        w.sort_unstable();
        let at_once = w.iter().filter(|&&n| n == 0).count();
        json!({"messages": w.len(), "at_once": at_once, "median_reads": w.get(w.len() / 2), "most_reads": w.last()})
    }
}

/// The same program text for each runtime, so that only its own spawn, yield, channel, timer and stream differ.
macro_rules! cases {
    ($spawn:path, $yield_now:path, $channel:path, $sleep:path, $stream:ty) => {
        use super::*;

        /// A task that only yields.
        fn yielding(t: Arc<Turns>) -> impl Future {
            $spawn(async move {
                while t.next() {
                    $yield_now().await;
                }
            })
        }

        /// Two tasks that pass a message to and fro. `answer` gets each message and gives the next one, or `None` to stop both.
        fn ping_pong<M: Send + 'static>(first: M, answer: impl Fn(M) -> Option<M> + Clone + Send + 'static) -> [impl Future; 2] {
            let ((to_a, at_a), (to_b, at_b)) = ($channel(8), $channel(8));
            assert!(to_a.try_send(first).is_ok());
            [(at_a, to_b), (at_b, to_a)].map(|(mut at, to)| {
                let answer = answer.clone();
                $spawn(async move {
                    while let Some(m) = at.recv().await {
                        let Some(next) = answer(m) else { break };
                        assert!(to.try_send(next).is_ok());
                    }
                })
            })
        }

        /// A connection to this process: the far end, and the near one on the runtime.
        async fn connection() -> (std::net::TcpStream, $stream) {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let near = <$stream>::connect(listener.local_addr().unwrap()).await.unwrap();
            (listener.accept().unwrap().0, near)
        }

        pub async fn timed(case: &str, turns: u64) -> Option<Value> {
            let (load, beside) = case.strip_suffix("-beside").map_or((case, false), |load| (load, true));
            let t = Turns::new(turns);
            let mut far = None;
            if beside {
                let (peer, mut near) = connection().await;
                far = Some(peer);
                drop($spawn(async move {
                    let got = near.read_exact(&mut [0]).await;
                    panic!("the idle connection: {got:?}");
                }));
                drop($spawn($sleep(Duration::from_secs(3600))));
            }
            match load {
                "yield-1" => finish([yielding(t.clone())]).await,
                "yield-32" => finish([(); 32].map(|()| yielding(t.clone()))).await,
                "ping-pong" => {
                    let count = t.clone();
                    finish(ping_pong(0, move |m: u64| count.next().then_some(m))).await;
                }
                _ => return None,
            }
            drop(far);
            Some(json!({"ns_per_turn": t.ns_per_turn()}))
        }

        async fn finish(tasks: impl IntoIterator<Item = impl Future>) {
            // Before any handle is awaited: rt2 may run a task that has not started inside the poll that awaits it.
            $yield_now().await;
            for task in tasks {
                let _ = task.await;
            }
        }

        pub async fn handover() -> Value {
            let h = Arc::new(Handovers::default());
            let (mut far, near) = connection().await;
            std::io::Write::write_all(&mut far, &vec![7; READS as usize + 1]).unwrap();
            $sleep(Duration::from_millis(50)).await;
            let mut near = with_buffer(near);
            // One call into the kernel brings all, and the main future starts the rest with a whole share.
            near.read_exact(&mut [0]).await.unwrap();
            assert_eq!(near.buffered(), READS as usize, "bytes in the buffer");
            let seen = h.clone();
            let tasks = ping_pong(None, move |stamp| seen.arrived(stamp));
            $yield_now().await;
            h.reading.store(true, Relaxed);
            for n in 1..=READS {
                near.read_exact(&mut [0]).await.unwrap();
                h.read.store(n, Relaxed);
                if n % READS_PER_POLL == 0 && n < READS {
                    $yield_now().await;
                }
            }
            h.reading.store(false, Relaxed);
            h.over.store(true, Relaxed);
            finish(tasks).await;
            h.record()
        }
    };
}

mod on_tokio {
    use tokio::io::{AsyncReadExt, BufReader};

    struct Buffered(BufReader<tokio::net::TcpStream>);

    impl Buffered {
        async fn read_exact(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.0.read_exact(b).await
        }

        fn buffered(&self) -> usize {
            self.0.buffer().len()
        }
    }

    fn with_buffer(s: tokio::net::TcpStream) -> Buffered {
        Buffered(BufReader::with_capacity(32 * 1024, s))
    }

    cases!(tokio::spawn, tokio::task::yield_now, tokio::sync::mpsc::channel, tokio::time::sleep, tokio::net::TcpStream);
}

#[cfg(feature = "rt2")]
mod on_rt2 {
    use async_runtime_latency::rt2;

    /// The runtime reads ahead by itself.
    fn with_buffer(s: rt2::TcpStream) -> rt2::TcpStream {
        s
    }

    cases!(rt2::spawn, rt2::yield_now, rt2::channel, rt2::sleep, rt2::TcpStream);
}

fn refuse(e: &str) -> ! {
    eprintln!("refused: {e}");
    std::process::exit(2)
}

/// Pins this thread as ARL_KNOBS says.
fn pin() -> Result<(), String> {
    let knobs: Value = serde_json::from_str(&std::env::var("ARL_KNOBS").unwrap_or("{}".into())).map_err(|e| format!("ARL_KNOBS: {e}"))?;
    for (k, v) in knobs.as_object().ok_or("ARL_KNOBS: not an object")? {
        let core = v.as_u64().filter(|_| k == "pin_core").ok_or_else(|| format!("ARL_KNOBS: unsupported setting {k}: {v}"))?;
        let id = usize::try_from(core).map_err(|e| e.to_string())?;
        if !core_affinity::set_for_current(core_affinity::CoreId { id }) {
            return Err(format!("could not pin to CPU {id}"));
        }
    }
    Ok(())
}

fn run(rt: &str, case: &str, turns: u64) -> Result<Value, String> {
    let record = match rt {
        "tokio" => {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
            rt.block_on(async { if case == "handover" { Some(on_tokio::handover().await) } else { on_tokio::timed(case, turns).await } })
        }
        #[cfg(feature = "rt2")]
        "rt2" => async_runtime_latency::rt2::Runtime::new()
            .block_on(async { if case == "handover" { Some(on_rt2::handover().await) } else { on_rt2::timed(case, turns).await } }),
        _ => return Err(format!("no runtime {rt} in this build")),
    };
    record.ok_or_else(|| format!("no case {case}"))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [rt, case, turns, out] = &a[..] else { refuse("usage: task_turns <runtime> <case> <turns> <out.json>") };
    let turns = turns.parse().ok().filter(|n| (1..=1_000_000_000).contains(n)).unwrap_or_else(|| refuse(&format!("not a number of turns: {turns}")));
    pin().unwrap_or_else(|e| refuse(&e));
    let mut record = run(rt, case, turns).unwrap_or_else(|e| refuse(&e));
    record["runtime"] = json!(rt);
    record["case"] = json!(case);
    record["turns"] = json!(turns);
    if let Err(e) = std::fs::write(out, record.to_string()) {
        refuse(&format!("{out}: {e}"));
    }
}
