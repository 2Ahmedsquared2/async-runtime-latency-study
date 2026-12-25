//! `ARL_TPUT_MODE=fixed`: one step at one offered rate, for a profile of the server core (scripts/perf_profile.sh).
//! `ARL_TPUT_RATE` in requests a second, `ARL_TPUT_SECS` whole seconds of measuring after half a second of warm-up.
//! The generator, its cores and its checks are those of the search.
use super::{env_required, msg_bytes, parse_cpu, parse_cpu_list, parse_knobs, search, start_server, trial_label, RunFail, ServerSpec};
use std::time::Duration;

fn above_zero(name: &str) -> Result<u32, RunFail> {
    let raw = env_required(name).map_err(RunFail::Usage)?;
    match raw.parse::<u32>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(RunFail::Usage(format!("{name}: not a whole number above 0: {raw}"))),
    }
}

pub(super) fn run(rt: &str, wl: &str) -> Result<(), RunFail> {
    let msg_bytes = msg_bytes(wl).map_err(RunFail::Usage)?;
    let cpu = env_required("ARL_TPUT_SERVER_CPU").and_then(|c| parse_cpu("ARL_TPUT_SERVER_CPU", &c)).map_err(RunFail::Usage)?;
    let gen = env_required("ARL_TPUT_GEN_CPUS").and_then(|c| parse_cpu_list("ARL_TPUT_GEN_CPUS", &c)).map_err(RunFail::Usage)?;
    if gen.contains(&cpu) {
        return Err(RunFail::Usage(format!("ARL_TPUT_GEN_CPUS: {gen:?} holds the server's CPU {cpu}")));
    }
    let (rate, secs) = (above_zero("ARL_TPUT_RATE")?, above_zero("ARL_TPUT_SECS")?);
    let knobs = parse_knobs().map_err(RunFail::Usage)?;
    let spec = ServerSpec { runtime: rt.into(), msg_bytes, core: Some(cpu), knobs: knobs.clone() };
    let server = start_server(&spec)?;
    // After the server's threads exist, as in the search.
    search::pin_gen(&gen, gen.len() - 1).map_err(|e| RunFail::Usage(e.to_string()))?;
    let ask = search::StepAsk {
        rate: rate.into(),
        warmup: Duration::from_millis(500),
        measure: Duration::from_secs(secs.into()),
        burst_window: None,
    };
    #[cfg(all(target_os = "linux", feature = "floor-count"))]
    super::calls::reset(msg_bytes);
    let o = search::observe_step(server.addr, &ask, msg_bytes, &gen, cpu).map_err(|e| RunFail::Usage(e.to_string()))?;
    #[cfg(all(target_os = "linux", feature = "floor-count"))]
    let calls = Some(super::calls::snapshot());
    #[cfg(not(all(target_os = "linux", feature = "floor-count")))]
    let calls: Option<()> = None;
    println!(
        "{}",
        serde_json::json!({
            "kind": "tput-fixed", "runtime": rt, "workload": wl, "trial": trial_label(), "knobs": knobs,
            "server_cpu": cpu, "gen_cpus": gen, "offered": rate, "achieved": o.achieved, "echoes": o.ops, "lost": o.lost,
            "p50": o.corrected_p50, "p99": o.corrected_p99, "lag_p99": o.lag_p99, "valid": o.valid,
            "recv_busy": o.recv_busy, "server_cpu_ms": o.server_cpu_ms, "wall_ms": o.wall_ms,
            "data_segs": o.segments.map(|s| s.data), "calls": calls,
        })
    );
    Ok(())
}
