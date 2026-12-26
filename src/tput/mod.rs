//! Throughput workloads `echo64r` and `echo4kr`: server handle, search types, and the JSON record.
//!
//! Dispatch of these names follows the existing workload match in `src/main.rs`. Corrected latency
//! (from the intended send time) and uncorrected latency (from the actual send) follow wrk2, as
//! `loadgen` already records them.
#[cfg(all(target_os = "linux", feature = "floor-count"))]
pub mod calls;
#[cfg(feature = "floor")]
mod buffered;
mod echo_std;
mod echo_tpc;
#[cfg(feature = "floor")]
mod fixed;
pub mod search;

use crate::adapters::Knobs;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::SocketAddr;

/// How to start one echo server. `knobs` is the same `ARL_KNOBS` map the adapters take.
#[derive(Clone, Debug)]
pub struct ServerSpec {
    pub runtime: String,
    pub msg_bytes: usize,
    /// Server core from `ARL_TPUT_SERVER_CPU`; `None` means do not pin.
    pub core: Option<usize>,
    pub knobs: Knobs,
}

/// A live echo server. Dropping it runs the stop closure, then joins the server thread if one was given.
pub struct ServerHandle {
    pub addr: SocketAddr,
    stop: Option<Box<dyn FnOnce() + Send>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ServerHandle {
    /// `stop` must make the server thread end: dropping the handle calls it and then joins `thread`.
    pub fn new(
        addr: SocketAddr,
        stop: Box<dyn FnOnce() + Send>,
        thread: Option<std::thread::JoinHandle<()>>,
    ) -> Self {
        ServerHandle {
            addr,
            stop: Some(stop),
            thread,
        }
    }
}

impl fmt::Debug for ServerHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerHandle")
            .field("addr", &self.addr)
            .finish()
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// `NotBuilt`: this binary has no such server (mini-knob or rt2 without its feature, or not Linux). `Io` is a refused knob or a socket error.
#[derive(Debug)]
pub enum StartError {
    NotBuilt,
    Io(std::io::Error),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::NotBuilt => write!(f, "NOT BUILT"),
            StartError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for StartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StartError::Io(e) => Some(e),
            StartError::NotBuilt => None,
        }
    }
}

impl From<std::io::Error> for StartError {
    fn from(e: std::io::Error) -> Self {
        StartError::Io(e)
    }
}

fn io_err(msg: impl Into<String>) -> StartError {
    StartError::Io(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        msg.into(),
    ))
}

/// Refuse a `pin_core` knob that names a core other than `spec.core`.
fn check_pin_core(spec: &ServerSpec) -> Result<(), StartError> {
    let Some(v) = spec.knobs.get("pin_core") else {
        return Ok(());
    };
    let Some(pin) = v.as_u64() else {
        return Err(io_err(format!("pin_core {v} must be a core number")));
    };
    match spec.core {
        Some(core) if pin == core as u64 => Ok(()),
        Some(core) => Err(io_err(format!(
            "pin_core {pin} differs from server core {core}"
        ))),
        None => Err(io_err(format!(
            "pin_core {pin} differs from server core (none)"
        ))),
    }
}

/// Start the echo server for `spec.runtime`. tokio, smol, mini-knob, rt2 and null go to `echo_std`;
/// monoio, glommio and compio go to `echo_tpc`.
pub fn start_server(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    check_pin_core(spec)?;
    match spec.runtime.as_str() {
        "tokio" | "smol" | "mini-knob" | "rt2" | "null" => echo_std::start(spec),
        #[cfg(feature = "floor")]
        "null-et" | "null-batch" | "tokio-buffered" | "tokio-joined" | "rt2-buffered" | "smol-buffered" => echo_std::start(spec),
        "monoio" | "glommio" | "compio" => echo_tpc::start(spec),
        #[cfg(feature = "floor")]
        "monoio-buffered" | "glommio-buffered" | "compio-buffered" => echo_tpc::start(spec),
        other => Err(io_err(format!("unknown runtime {other}"))),
    }
}

/// One MST search step as stored in [`TputRecord`]. Rates are ops/s; latencies are ns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TputStep {
    pub offered_rate: f64,
    pub achieved_rate: f64,
    /// Corrected p99: latency from the intended send time, as wrk2.
    pub corrected_p99: u64,
    /// Null for a step that timed out: not known there.
    pub lag_p99: Option<u64>,
    pub lost: u64,
    pub valid: bool,
    pub passed: bool,
    /// Whole step, warm-up included, as in [`TputPoint`].
    pub server_cpu_ms: u64,
    pub gen_cpu_ms: u64,
    pub ops_per_cpu_s: f64,
    /// Time the senders waited on a full socket, summed over them. The catch-up after such a wait counts as sender lag, so a
    /// `gen_limited` run with a high value here may be the server's doing. Null for a step that timed out: not known there.
    pub blocked_ms: Option<u64>,
    /// Share of the step the busiest receiver thread was on CPU, 0 to 1: see [`crate::loadgen::StepResult::recv_busy`].
    pub recv_busy: f64,
    /// The time `server_cpu_ms` was read over: the step with its connecting and draining.
    pub wall_ms: u64,
    pub phase: Phase,
}

/// Which part of the search (A14) a step belongs to. The range steps run first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Range,
    Bisect,
}

/// One curve point. `p999` is null below 100,000 samples. `histogram` is HdrHistogram V2, base64,
/// the same encoding as `hist_base64_v2` on the histograms in [`crate::loadgen::StepRecord`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TputPoint {
    pub name: String,
    pub offered: f64,
    pub achieved: f64,
    pub p50: u64,
    pub p75: u64,
    pub p99: u64,
    #[serde(rename = "p99.9")]
    pub p999: Option<u64>,
    /// Uncorrected p99: latency from the actual send, stored beside the corrected figure and never used in a claim.
    pub uncorrected_p99: u64,
    /// Null for a step that timed out, as in [`TputStep`].
    pub lag_p99: Option<u64>,
    pub valid: bool,
    /// Requests of the whole step that were never echoed. The percentiles cover received echoes only, so above 0 they flatter.
    pub lost: u64,
    /// Time the server core was not idle over the whole step, warm-up included, in steps of 10 ms.
    pub server_cpu_ms: u64,
    /// CPU time of the generator threads over the whole step.
    pub gen_cpu_ms: u64,
    /// Echoes received over the whole step per second of `server_cpu_ms`.
    pub ops_per_cpu_s: f64,
    /// As in [`TputStep`].
    pub blocked_ms: Option<u64>,
    pub recv_busy: f64,
    pub wall_ms: u64,
    pub histogram: String,
    /// Latency from the actual send, encoded as `histogram`. A12 stores it beside the corrected one; no claim uses it.
    pub uncorrected_histogram: String,
    /// Echoes received over the whole step, warm-up included: what the two counts below are divided by (A20, point 6).
    /// These three are null in records from before A20.
    pub echoes: Option<u64>,
    /// See [`search::Segments`]. Null where the kernel has no such counters.
    pub data_segs: Option<u64>,
    pub all_segs: Option<u64>,
}

/// What the search hands back for [`TputRecord`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchOutcome {
    pub closed_ops_s: f64,
    pub mst1ms: f64,
    /// Every range step passed: the range ended before the server did, so `mst1ms` is a lower bound.
    pub mst_capped: bool,
    /// The lowest rate that did not pass was past the generator's reach (sender lag over the limit, or a receiver
    /// busy for more than 80% of the step), so `mst1ms` is a lower bound. Never set together with `mst_capped`.
    pub gen_limited: bool,
    pub steps: Vec<TputStep>,
    pub points: Vec<TputPoint>,
    /// Curve and ladder points whose sender lag was over the limit. Search steps do not count here (A14).
    pub dropped: u64,
    /// `dropped` is above 0.
    pub gen_invalid: bool,
}

/// One JSON line per throughput run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TputRecord {
    pub kind: String,
    pub runtime: String,
    pub workload: String,
    pub trial: String,
    pub knobs: Knobs,
    pub server_cpu: usize,
    pub gen_cpus: Vec<usize>,
    pub closed_ops_s: f64,
    pub mst1ms: f64,
    /// See [`SearchOutcome::mst_capped`].
    pub mst_capped: bool,
    /// See [`SearchOutcome::gen_limited`].
    pub gen_limited: bool,
    pub steps: Vec<TputStep>,
    pub points: Vec<TputPoint>,
    pub dropped: u64,
    pub gen_invalid: bool,
}

impl TputRecord {
    fn from_search(
        runtime: &str,
        workload: &str,
        trial: String,
        knobs: Knobs,
        server_cpu: usize,
        gen_cpus: Vec<usize>,
        search: SearchOutcome,
    ) -> Self {
        TputRecord {
            kind: "tput".into(),
            runtime: runtime.into(),
            workload: workload.into(),
            trial,
            knobs,
            server_cpu,
            gen_cpus,
            closed_ops_s: search.closed_ops_s,
            mst1ms: search.mst1ms,
            mst_capped: search.mst_capped,
            gen_limited: search.gen_limited,
            steps: search.steps,
            points: search.points,
            dropped: search.dropped,
            gen_invalid: search.gen_invalid,
        }
    }
}

fn env_required(name: &str) -> Result<String, String> {
    match std::env::var(name) {
        Ok(v) if !v.is_empty() => Ok(v),
        Ok(_) => Err(format!("{name}: missing or empty")),
        Err(std::env::VarError::NotPresent) => Err(format!("{name}: missing")),
        Err(std::env::VarError::NotUnicode(_)) => Err(format!("{name}: not unicode")),
    }
}

fn parse_cpu(name: &str, raw: &str) -> Result<usize, String> {
    raw.parse::<usize>()
        .map_err(|_| format!("{name}: not a CPU number: {raw}"))
}

fn parse_cpu_list(name: &str, raw: &str) -> Result<Vec<usize>, String> {
    let mut out = Vec::new();
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(format!("{name}: empty CPU in list: {raw}"));
        }
        out.push(parse_cpu(name, part)?);
    }
    if out.is_empty() {
        return Err(format!("{name}: need at least one CPU"));
    }
    Ok(out)
}

fn parse_ladder(raw: &str) -> Result<Vec<u64>, String> {
    let mut out = Vec::new();
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(format!("ARL_TPUT_LADDER: empty rate in list: {raw}"));
        }
        let n: u64 = part
            .parse()
            .map_err(|_| format!("ARL_TPUT_LADDER: not a rate: {part}"))?;
        if n == 0 {
            return Err(format!("ARL_TPUT_LADDER: rate must be above 0: {part}"));
        }
        out.push(n);
    }
    if out.len() != 4 {
        return Err(format!(
            "ARL_TPUT_LADDER: need four rates, got {}",
            out.len()
        ));
    }
    Ok(out)
}

/// The rate of the common burst (A20, point 5), or None when the stage has none.
fn parse_burst(mode: search::Mode) -> Result<Option<u64>, String> {
    let raw = match std::env::var("ARL_TPUT_BURST") {
        Err(std::env::VarError::NotPresent) => return Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => return Err("ARL_TPUT_BURST: not unicode".into()),
        Ok(raw) => raw,
    };
    if mode != search::Mode::Full {
        return Err("ARL_TPUT_BURST: only in full mode".into());
    }
    match raw.parse::<u64>() {
        Ok(n) if n > 0 => Ok(Some(n)),
        _ => Err(format!("ARL_TPUT_BURST: not a rate above 0: {raw}")),
    }
}

fn parse_knobs() -> Result<Knobs, String> {
    match std::env::var("ARL_KNOBS") {
        Err(std::env::VarError::NotPresent) => Ok(Knobs::new()),
        Err(std::env::VarError::NotUnicode(_)) => Err("ARL_KNOBS: not unicode".into()),
        Ok(raw) => serde_json::from_str(&raw).map_err(|e| format!("ARL_KNOBS: {e}")),
    }
}

fn trial_label() -> String {
    std::env::var("ARL_TRIAL").unwrap_or_default()
}

fn msg_bytes(wl: &str) -> Result<usize, String> {
    match wl {
        "echo64r" => Ok(64),
        "echo4kr" => Ok(4096),
        other => Err(format!("unknown throughput workload {other}")),
    }
}

/// Read the `ARL_TPUT_*` environment, start the server, run the search, print one JSON line.
/// Returns the process exit code: 0 on success, 2 on a bad variable or I/O error, 3 when the server is `NotBuilt`.
pub fn run(rt: &str, wl: &str) -> i32 {
    #[cfg(feature = "floor")]
    let ran = if std::env::var("ARL_TPUT_MODE").is_ok_and(|m| m == "fixed") { fixed::run(rt, wl) } else { run_inner(rt, wl) };
    #[cfg(not(feature = "floor"))]
    let ran = run_inner(rt, wl);
    match ran {
        Ok(()) => 0,
        Err(RunFail::Usage(msg)) => {
            eprintln!("{msg}");
            2
        }
        Err(RunFail::NotBuilt) => {
            println!("NOT BUILT");
            3
        }
    }
}

enum RunFail {
    Usage(String),
    NotBuilt,
}

impl From<StartError> for RunFail {
    fn from(e: StartError) -> Self {
        match e {
            StartError::NotBuilt => RunFail::NotBuilt,
            StartError::Io(err) => RunFail::Usage(err.to_string()),
        }
    }
}

fn run_inner(rt: &str, wl: &str) -> Result<(), RunFail> {
    let msg_bytes = msg_bytes(wl).map_err(RunFail::Usage)?;
    let server_cpu = parse_cpu(
        "ARL_TPUT_SERVER_CPU",
        &env_required("ARL_TPUT_SERVER_CPU").map_err(RunFail::Usage)?,
    )
    .map_err(RunFail::Usage)?;
    let gen_cpus = parse_cpu_list(
        "ARL_TPUT_GEN_CPUS",
        &env_required("ARL_TPUT_GEN_CPUS").map_err(RunFail::Usage)?,
    )
    .map_err(RunFail::Usage)?;
    let distinct: std::collections::BTreeSet<_> = gen_cpus.iter().collect();
    if gen_cpus.contains(&server_cpu) || distinct.len() != gen_cpus.len() {
        return Err(RunFail::Usage(format!(
            "ARL_TPUT_GEN_CPUS: {gen_cpus:?} repeats a CPU or holds the server's CPU {server_cpu}"
        )));
    }
    let mode_raw = env_required("ARL_TPUT_MODE").map_err(RunFail::Usage)?;
    let mode = match mode_raw.as_str() {
        "mst" => search::Mode::Mst,
        "full" => search::Mode::Full,
        other => {
            return Err(RunFail::Usage(format!(
                "ARL_TPUT_MODE: want mst or full, got {other}"
            )))
        }
    };
    let ladder = match (mode, std::env::var("ARL_TPUT_LADDER")) {
        (search::Mode::Full, Err(std::env::VarError::NotPresent)) => {
            return Err(RunFail::Usage(
                "ARL_TPUT_LADDER: missing (required in full mode)".into(),
            ));
        }
        (search::Mode::Full, Err(std::env::VarError::NotUnicode(_))) => {
            return Err(RunFail::Usage("ARL_TPUT_LADDER: not unicode".into()));
        }
        (search::Mode::Full, Ok(raw)) => parse_ladder(&raw).map_err(RunFail::Usage)?,
        (search::Mode::Mst, Ok(raw)) if !raw.is_empty() => {
            parse_ladder(&raw).map_err(RunFail::Usage)?
        }
        _ => Vec::new(),
    };
    let burst = parse_burst(mode).map_err(RunFail::Usage)?;
    let knobs = parse_knobs().map_err(RunFail::Usage)?;
    // These servers take settings from ARL_KNOBS only: a trial that sets ARL_SMOL_* would measure its own base.
    if let Some((k, _)) = std::env::vars_os().find(|(k, _)| k.to_string_lossy().starts_with("ARL_SMOL_")) {
        return Err(RunFail::Usage(format!(
            "{}: not read by {wl}, use ARL_KNOBS",
            k.to_string_lossy()
        )));
    }
    let spec = ServerSpec {
        runtime: rt.into(),
        msg_bytes,
        core: Some(server_cpu),
        knobs: knobs.clone(),
    };
    let handle = start_server(&spec)?;
    // After the server's threads exist, so that none of them inherits it. This thread connects the sockets and adds up the
    // histograms: on the server's core that work would count as server CPU time.
    search::pin_gen(&gen_cpus, gen_cpus.len() - 1).map_err(StartError::Io)?;
    let mut outcome = search::run_all(handle.addr, msg_bytes, mode, &ladder, &gen_cpus, server_cpu)?;
    if let Some(rate) = burst {
        search::add_common_burst(&mut outcome, rate, |ask| {
            search::observe_step(handle.addr, ask, msg_bytes, &gen_cpus, server_cpu)
        })
        .map_err(StartError::Io)?;
    }
    let rec = TputRecord::from_search(rt, wl, trial_label(), knobs, server_cpu, gen_cpus, outcome);
    match serde_json::to_string(&rec) {
        Ok(line) => {
            println!("{line}");
            Ok(())
        }
        Err(e) => Err(RunFail::Usage(format!("TputRecord: {e}"))),
    }
}
