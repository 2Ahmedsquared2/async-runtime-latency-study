//! Open-loop throughput search: closed-loop probe, range steps, MST bisection, and the curve.
//!
//! wrk2 (Gil Tene): latency is counted from the intended send time. A14: a 2 s closed-loop probe seeds the range
//! steps (1.2 times the probe, then 1.5 times more while a step passes, at most four times); seven steps then bisect
//! between the highest rate that passed and the first that did not. MST1ms is the highest offered rate
//! that still holds achieved ≥ 99% of offered, corrected p99 ≤ 1 ms, nothing lost, lag p99 ≤ 50 µs.
//!
//! A search step with lag over the limit counts as not passed. If at the lowest rate that did not pass the lag was over the
//! limit, or a receiver was busy for more than 80% of the step, the run is `gen_limited`. A busy receiver alone does not
//! fail a step that meets the rules. On the curve and the ladder a step with lag over the limit drops the run.
//!
//! A step the server cannot keep up with is a failed step, not an invalid one: only the generator's own lag makes a step
//! invalid. Any other error ends the process, so a broken run is reported and not scored.
use super::{Phase, SearchOutcome, StartError, TputPoint, TputStep};
use crate::loadgen::{self, Config};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// `mst` runs the closed-loop probe and the MST1ms search; `full` also walks the ladder and the curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Mst,
    Full,
}

/// One load step the search asks for. Tests fill the observation without a socket.
#[derive(Clone, Debug)]
pub struct StepAsk {
    pub rate: f64,
    pub warmup: Duration,
    pub measure: Duration,
    pub burst_window: Option<Duration>,
}

/// What a step reports back. Latencies are ns.
#[derive(Clone, Debug)]
pub struct StepObs {
    pub achieved: f64,
    pub corrected_p50: u64,
    pub corrected_p75: u64,
    pub corrected_p99: u64,
    pub corrected_p999: u64,
    pub samples: u64,
    /// Echoes received over the whole step, the window `server_cpu_ms` covers too.
    pub ops: u64,
    pub uncorrected_p99: u64,
    /// None for a step that timed out: not known there.
    pub lag_p99: Option<u64>,
    pub lost: u64,
    pub valid: bool,
    pub server_cpu_ms: u64,
    pub gen_cpu_ms: u64,
    /// Time the senders waited on a full socket, summed over them. None for a step that timed out: not known there.
    pub blocked_ms: Option<u64>,
    /// Share of the step the busiest receiver thread was on CPU, 0 to 1.
    pub recv_busy: f64,
    /// The time `server_cpu_ms` was read over: the step with its connecting and draining.
    pub wall_ms: u64,
    pub histogram: String,
    pub uncorrected_histogram: String,
    pub segments: Option<Segments>,
}

/// TCP segments the whole host sent during a step (A20, point 6): requests, echoes, and a few of other programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segments {
    /// Those that carry new data, `TCPOrigDataSent`. One a request and one an echo make 2 per echo.
    pub data: u64,
    /// All of them, `OutSegs`: also the ones that only acknowledge.
    pub all: u64,
}

const MST_WARM: Duration = Duration::from_millis(500);
const MST_MEAS: Duration = Duration::from_secs(3);
const CURVE_MEAS: Duration = Duration::from_secs(4);
const P99_LIMIT_NS: u64 = 1_000_000;
const LAG_LIMIT_NS: u64 = 50_000;
/// Above this share of the step on CPU, the busiest receiver may be what limits the rate (A14 point 5).
const RECV_BUSY_LIMIT: f64 = 0.80;
/// The first range step, in times the probe, and what each passed range step multiplies the next by (A14 point 1).
const RANGE_FIRST: f64 = 1.2;
const RANGE_GROWTH: f64 = 1.5;
/// The first range step and at most four more.
const RANGE_STEPS: usize = 5;
const BISECT_STEPS: usize = 7;
const BURST_WINDOW: Duration = Duration::from_millis(10);
const CONNS: usize = 64;
const PROBE_SECS: f64 = 2.0;
/// A probe socket silent for this long is an error, not a slow server.
const PROBE_IO_LIMIT: Duration = Duration::from_secs(5);

fn io_err(e: std::io::Error) -> StartError {
    StartError::Io(e)
}

fn lag_valid(obs: &StepObs) -> bool {
    obs.valid && obs.lag_p99.is_none_or(|l| l <= LAG_LIMIT_NS)
}

/// For a step that did not pass: the generator, and not the server, may be the reason.
fn gen_short(obs: &StepObs) -> bool {
    !lag_valid(obs) || obs.recv_busy > RECV_BUSY_LIMIT
}

fn step_passed(ask: &StepAsk, obs: &StepObs) -> bool {
    lag_valid(obs)
        && obs.lost == 0
        && obs.corrected_p99 <= P99_LIMIT_NS
        && obs.achieved >= 0.99 * ask.rate
}

/// Curve and ladder points only: there an invalid step drops the run.
fn mark_invalid(obs: &StepObs, dropped: &mut u64, gen_invalid: &mut bool) {
    if !lag_valid(obs) {
        *dropped += 1;
        *gen_invalid = true;
    }
}

fn ops_per_cpu_s(obs: &StepObs) -> f64 {
    if obs.server_cpu_ms == 0 {
        return 0.0;
    }
    obs.ops as f64 / (obs.server_cpu_ms as f64 / 1_000.0)
}

fn point_from(name: &str, ask: &StepAsk, obs: &StepObs) -> TputPoint {
    TputPoint {
        name: name.into(),
        offered: ask.rate,
        achieved: obs.achieved,
        p50: obs.corrected_p50,
        p75: obs.corrected_p75,
        p99: obs.corrected_p99,
        p999: if obs.samples > 100_000 {
            Some(obs.corrected_p999)
        } else {
            None
        },
        uncorrected_p99: obs.uncorrected_p99,
        lag_p99: obs.lag_p99,
        valid: lag_valid(obs),
        lost: obs.lost,
        server_cpu_ms: obs.server_cpu_ms,
        gen_cpu_ms: obs.gen_cpu_ms,
        ops_per_cpu_s: ops_per_cpu_s(obs),
        blocked_ms: obs.blocked_ms,
        recv_busy: obs.recv_busy,
        wall_ms: obs.wall_ms,
        histogram: obs.histogram.clone(),
        uncorrected_histogram: obs.uncorrected_histogram.clone(),
        echoes: Some(obs.ops),
        data_segs: obs.segments.map(|s| s.data),
        all_segs: obs.segments.map(|s| s.all),
    }
}

/// [`try_search`] with a step that cannot fail. Tests pass a simulated queue.
pub fn search<F>(mode: Mode, ladder: &[u64], closed_ops_s: f64, mut step: F) -> SearchOutcome
where
    F: FnMut(&StepAsk) -> StepObs,
{
    let out = try_search(mode, ladder, closed_ops_s, |ask| {
        Ok::<_, std::convert::Infallible>(step(ask))
    });
    match out {
        Ok(o) => o,
        Err(e) => match e {},
    }
}

/// Search driven by `step`; the first error ends it. [`run_all`] passes `loadgen::run_step`.
pub fn try_search<F, E>(
    mode: Mode,
    ladder: &[u64],
    closed_ops_s: f64,
    mut step: F,
) -> Result<SearchOutcome, E>
where
    F: FnMut(&StepAsk) -> Result<StepObs, E>,
{
    let mut steps: Vec<TputStep> = Vec::with_capacity(RANGE_STEPS + BISECT_STEPS);
    // One search step; hands back whether it passed.
    let mut try_rate = |rate: f64, phase: Phase, steps: &mut Vec<TputStep>, gen_limited: &mut bool| -> Result<bool, E> {
        let ask = StepAsk {
            rate,
            warmup: MST_WARM,
            measure: MST_MEAS,
            burst_window: None,
        };
        let obs = step(&ask)?;
        let passed = step_passed(&ask, &obs);
        // Each step that does not pass is at a lower rate than the ones before it that did not, so the last one decides.
        if !passed {
            *gen_limited = gen_short(&obs);
        }
        steps.push(TputStep {
            offered_rate: rate,
            achieved_rate: obs.achieved,
            corrected_p99: obs.corrected_p99,
            lag_p99: obs.lag_p99,
            lost: obs.lost,
            valid: lag_valid(&obs),
            passed,
            server_cpu_ms: obs.server_cpu_ms,
            gen_cpu_ms: obs.gen_cpu_ms,
            ops_per_cpu_s: ops_per_cpu_s(&obs),
            blocked_ms: obs.blocked_ms,
            recv_busy: obs.recv_busy,
            wall_ms: obs.wall_ms,
            phase,
        });
        Ok(passed)
    };
    let mut gen_limited = false;
    let mut lo = 0.0f64; // the highest rate that passed
    let mut top = None; // the first rate that did not
    let mut rate = (closed_ops_s * RANGE_FIRST).max(0.0);
    for _ in 0..RANGE_STEPS {
        if !try_rate(rate, Phase::Range, &mut steps, &mut gen_limited)? {
            top = Some(rate);
            break;
        }
        lo = rate;
        rate *= RANGE_GROWTH;
    }
    if let Some(mut hi) = top {
        for _ in 0..BISECT_STEPS {
            let mid = (lo + hi) / 2.0;
            if try_rate(mid, Phase::Bisect, &mut steps, &mut gen_limited)? {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    }
    let mst1ms = lo;
    let mst_capped = top.is_none();
    let mut dropped = 0u64;
    let mut gen_invalid = false;
    let mut points = Vec::new();
    if mode == Mode::Full {
        let curve: [(&str, f64, Option<Duration>); 6] = [
            ("idle", 1_000.0, None),
            ("c25", 0.25 * mst1ms, None),
            ("c50", 0.50 * mst1ms, None),
            ("c75", 0.75 * mst1ms, None),
            ("c90", 0.90 * mst1ms, None),
            ("burst", 0.50 * mst1ms, Some(Duration::from_millis(10))),
        ];
        for (name, rate, burst) in curve {
            let ask = StepAsk {
                rate,
                warmup: MST_WARM,
                measure: CURVE_MEAS,
                burst_window: burst,
            };
            let obs = step(&ask)?;
            mark_invalid(&obs, &mut dropped, &mut gen_invalid);
            points.push(point_from(name, &ask, &obs));
        }
        for (i, &rate) in ladder.iter().enumerate() {
            let ask = StepAsk {
                rate: rate as f64,
                warmup: MST_WARM,
                measure: CURVE_MEAS,
                burst_window: None,
            };
            let obs = step(&ask)?;
            mark_invalid(&obs, &mut dropped, &mut gen_invalid);
            points.push(point_from(&format!("ladder{}", i + 1), &ask, &obs));
        }
    }
    Ok(SearchOutcome {
        closed_ops_s,
        mst1ms,
        mst_capped,
        gen_limited,
        steps,
        points,
        dropped,
        gen_invalid,
    })
}

/// The point `burst-common` (A20, point 5): T1's burst, at a rate that is the same for every trial. It runs after the search.
pub fn add_common_burst<F, E>(out: &mut SearchOutcome, rate: u64, step: F) -> Result<(), E>
where
    F: FnOnce(&StepAsk) -> Result<StepObs, E>,
{
    let ask = StepAsk {
        rate: rate as f64,
        warmup: MST_WARM,
        measure: CURVE_MEAS,
        burst_window: Some(BURST_WINDOW),
    };
    let obs = step(&ask)?;
    mark_invalid(&obs, &mut out.dropped, &mut out.gen_invalid);
    out.points.push(point_from("burst-common", &ask, &obs));
    Ok(())
}

fn hist_b64(h: &hdrhistogram::Histogram<u64>) -> String {
    use hdrhistogram::serialization::Serializer as _;
    let mut buf = Vec::new();
    hdrhistogram::serialization::V2Serializer::new()
        .serialize(h, &mut buf)
        .unwrap();
    crate::base64(&buf)
}

pub(crate) fn pin_gen(gen_cpus: &[usize], k: usize) -> std::io::Result<()> {
    match gen_cpus.get(k % gen_cpus.len().max(1)) {
        Some(&id) if !core_affinity::set_for_current(core_affinity::CoreId { id }) => Err(
            std::io::Error::other(format!("could not pin the thread to core {id}")),
        ),
        _ => Ok(()),
    }
}

fn closed_loop_probe(addr: SocketAddr, msg_len: usize, gen_cpus: &[usize]) -> std::io::Result<f64> {
    let stop = Instant::now() + Duration::from_secs_f64(PROBE_SECS);
    let counts: Vec<u64> = std::thread::scope(|sc| {
        let mut hs = Vec::new();
        for k in 0..CONNS {
            hs.push(sc.spawn(move || {
                pin_gen(gen_cpus, k)?;
                let mut s = TcpStream::connect(addr)?;
                s.set_nodelay(true)?;
                s.set_read_timeout(Some(PROBE_IO_LIMIT))?;
                s.set_write_timeout(Some(PROBE_IO_LIMIT))?;
                let mut buf = vec![0u8; msg_len];
                let mut n = 0u64;
                while Instant::now() < stop {
                    s.write_all(&buf)?;
                    s.read_exact(&mut buf)?;
                    n += 1;
                }
                Ok::<u64, std::io::Error>(n)
            }));
        }
        hs.into_iter()
            .map(|h| h.join().unwrap())
            .collect::<Result<Vec<_>, _>>()
    })?;
    let total: u64 = counts.iter().sum();
    Ok(total as f64 / PROBE_SECS)
}

#[cfg(target_os = "linux")]
fn clk_tck() -> u64 {
    let t = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if t > 0 {
        t as u64
    } else {
        100
    }
}

/// Ticks one core has spent idle (idle and iowait of `/proc/stat`). The busy columns are sampled at the clock tick, and an
/// evenly spaced load can stay between the ticks and read 0. A tickless kernel adds up idle time at every idle entry and
/// exit instead, so busy time is taken as the clock less this. Kernel threads and interrupts count as busy.
#[cfg(target_os = "linux")]
fn core_idle_ticks(cpu: usize) -> std::io::Result<u64> {
    let text = std::fs::read_to_string("/proc/stat")?;
    let prefix = format!("cpu{cpu} ");
    let n: Vec<u64> = text
        .lines()
        .find_map(|l| l.strip_prefix(&prefix))
        .map(|rest| rest.split_whitespace().filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_default();
    match (n.get(3), n.get(4)) {
        (Some(idle), Some(iowait)) => Ok(idle + iowait),
        _ => Err(std::io::Error::other(format!("/proc/stat has no cpu{cpu}"))),
    }
}

#[cfg(target_os = "linux")]
fn ticks_to_ms(ticks: u64) -> u64 {
    ticks.saturating_mul(1_000) / clk_tck().max(1)
}

/// A counter of `/proc/net/snmp` or `/proc/net/netstat`: a line of names, then a line of values, both starting with `group:`.
pub fn kernel_counter(text: &str, group: &str, name: &str) -> Option<u64> {
    let mut lines = text.lines().filter_map(|l| l.strip_prefix(group)?.strip_prefix(':'));
    let place = lines.next()?.split_whitespace().position(|n| n == name)?;
    lines.next()?.split_whitespace().nth(place)?.parse().ok()
}

#[cfg(target_os = "linux")]
fn segments_sent() -> std::io::Result<Segments> {
    let read = |path: &str, group: &str, name: &str| {
        kernel_counter(&std::fs::read_to_string(path)?, group, name)
            .ok_or_else(|| std::io::Error::other(format!("{path} has no {name}")))
    };
    Ok(Segments {
        data: read("/proc/net/netstat", "TcpExt", "TCPOrigDataSent")?,
        all: read("/proc/net/snmp", "Tcp", "OutSegs")?,
    })
}

/// One real step: run it and read the server core's busy time around it.
pub fn observe_step(
    addr: SocketAddr,
    ask: &StepAsk,
    msg_len: usize,
    gen_cpus: &[usize],
    server_cpu: usize,
) -> std::io::Result<StepObs> {
    let cfg = step_config(ask, msg_len, gen_cpus);

    // Outside the time the server's core is read over.
    #[cfg(target_os = "linux")]
    let sent0 = segments_sent()?;
    #[cfg(target_os = "linux")]
    let idle0 = core_idle_ticks(server_cpu)?;
    #[cfg(not(target_os = "linux"))]
    let _ = server_cpu;
    let clock = Instant::now();

    let ran = loadgen::run_step(addr, &cfg);
    #[cfg(target_os = "linux")]
    let idle_ms = ticks_to_ms(core_idle_ticks(server_cpu)?.saturating_sub(idle0));
    let wall_ms = clock.elapsed().as_millis() as u64;
    #[cfg(not(target_os = "linux"))]
    let idle_ms = wall_ms;
    let server_cpu_ms = wall_ms.saturating_sub(idle_ms);
    #[cfg(target_os = "linux")]
    let segments = {
        let sent = segments_sent()?;
        Some(Segments { data: sent.data.saturating_sub(sent0.data), all: sent.all.saturating_sub(sent0.all) })
    };
    #[cfg(not(target_os = "linux"))]
    let segments = None;
    match ran {
        Ok(r) => Ok(StepObs { segments, ..obs_of(&r, server_cpu_ms, wall_ms) }),
        // The sender was still blocked on a full socket after the drain time: the server is far behind. That is the server's
        // failure, so the step counts as failed; calling it invalid would drop the server's worst runs. A busy receiver can
        // cause it too, so its share is kept. Any other timeout, of a connection for example, is an error and ends the run.
        Err(e) => match e.get_ref().and_then(|e| e.downcast_ref::<loadgen::StepTimedOut>()) {
            Some(t) => Ok(timed_out_obs(t, ask, server_cpu_ms, wall_ms)),
            None => Err(e),
        },
    }
}

/// A finished generator step as the search reads it.
pub fn obs_of(r: &loadgen::StepResult, server_cpu_ms: u64, wall_ms: u64) -> StepObs {
    StepObs {
        achieved: r.achieved_rate,
        corrected_p50: r.corrected.value_at_quantile(0.5),
        corrected_p75: r.corrected.value_at_quantile(0.75),
        corrected_p99: r.corrected.value_at_quantile(0.99),
        corrected_p999: r.corrected.value_at_quantile(0.999),
        samples: r.corrected.len(),
        ops: r.received,
        uncorrected_p99: r.uncorrected.value_at_quantile(0.99),
        lag_p99: Some(if r.lag.is_empty() { u64::MAX } else { r.lag.value_at_quantile(0.99) }),
        lost: r.sent.saturating_sub(r.received),
        valid: !r.gen_invalid,
        server_cpu_ms,
        gen_cpu_ms: r.gen_cpu_ns / 1_000_000,
        blocked_ms: Some(r.blocked_ns / 1_000_000),
        recv_busy: r.recv_busy,
        wall_ms,
        histogram: hist_b64(&r.corrected),
        uncorrected_histogram: hist_b64(&r.uncorrected),
        segments: None,
    }
}

/// A step whose sender did not finish: the server's failure, with only what is known of it.
pub fn timed_out_obs(t: &loadgen::StepTimedOut, ask: &StepAsk, server_cpu_ms: u64, wall_ms: u64) -> StepObs {
    StepObs {
        achieved: 0.0,
        corrected_p50: u64::MAX,
        corrected_p75: u64::MAX,
        corrected_p99: u64::MAX,
        corrected_p999: u64::MAX,
        samples: 0,
        ops: 0,
        uncorrected_p99: u64::MAX,
        lag_p99: None,
        lost: (ask.rate.round().max(1.0) * (ask.warmup + ask.measure).as_secs_f64()) as u64,
        valid: true,
        server_cpu_ms,
        gen_cpu_ms: t.gen_cpu_ns / 1_000_000,
        blocked_ms: None,
        recv_busy: t.recv_busy,
        wall_ms,
        histogram: String::new(),
        uncorrected_histogram: String::new(),
        segments: None,
    }
}

/// The generator's configuration for one step of the search.
pub fn step_config(ask: &StepAsk, msg_len: usize, gen_cpus: &[usize]) -> Config {
    let mut cfg = Config::new(ask.rate.round().max(1.0) as u64, ask.warmup, ask.measure);
    cfg.conns = CONNS;
    cfg.msg_len = msg_len;
    cfg.burst_window = ask.burst_window;
    cfg.lag_p99_limit_ns = LAG_LIMIT_NS;
    cfg.cores = gen_cpus.to_vec();
    cfg
}

/// Run the search against `addr`, whose server echoes `msg_len` bytes per message.
pub fn run_all(
    addr: SocketAddr,
    msg_len: usize,
    mode: Mode,
    ladder: &[u64],
    gen_cpus: &[usize],
    server_cpu: usize,
) -> Result<SearchOutcome, StartError> {
    let closed_ops_s = closed_loop_probe(addr, msg_len, gen_cpus).map_err(io_err)?;
    try_search(mode, ladder, closed_ops_s, |ask| {
        observe_step(addr, ask, msg_len, gen_cpus, server_cpu)
    })
    .map_err(io_err)
}
