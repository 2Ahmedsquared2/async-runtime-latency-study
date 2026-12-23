//! Throughput workloads `echo64r` / `echo4kr`: CLI contract, record JSON, and `start_server` pin check.
use async_runtime_latency::adapters::Knobs;
use async_runtime_latency::tput::{
    start_server, Phase, ServerSpec, StartError, TputPoint, TputRecord, TputStep,
};
use serde_json::json;
use std::process::{Command, Output};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
}

fn with_valid_tput_env(c: &mut Command) -> &mut Command {
    c.env("ARL_TPUT_SERVER_CPU", "1")
        .env("ARL_TPUT_GEN_CPUS", "2,3")
        .env("ARL_TPUT_MODE", "mst")
        .env_remove("ARL_TPUT_LADDER")
        .env_remove("ARL_KNOBS")
}

fn combined(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn exit_code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}

// mini-knob without its feature is the runtime that is still not built.
#[cfg(not(feature = "mini-knob"))]
#[test]
fn echo64r_with_valid_env_is_not_built() {
    let mut c = bin();
    with_valid_tput_env(&mut c);
    let o = c.args(["mini-knob", "echo64r"]).output().unwrap();
    let text = combined(&o);
    assert_eq!(exit_code(&o), 3, "{text}");
    assert!(text.contains("NOT BUILT"), "{text}");
}

#[test]
fn missing_or_malformed_tput_env_exits_2_and_names_the_variable() {
    // (variable to change, new value or None to unset, extra MODE/LADDER setup, name the error must contain)
    let cases: &[(&str, Option<&str>, Option<&str>, &str)] = &[
        ("ARL_TPUT_SERVER_CPU", None, None, "ARL_TPUT_SERVER_CPU"),
        (
            "ARL_TPUT_SERVER_CPU",
            Some("x"),
            None,
            "ARL_TPUT_SERVER_CPU",
        ),
        ("ARL_TPUT_GEN_CPUS", None, None, "ARL_TPUT_GEN_CPUS"),
        (
            "ARL_TPUT_GEN_CPUS",
            Some("2,nope"),
            None,
            "ARL_TPUT_GEN_CPUS",
        ),
        // The server's CPU is 1 here.
        ("ARL_TPUT_GEN_CPUS", Some("2,1"), None, "ARL_TPUT_GEN_CPUS"),
        ("ARL_TPUT_GEN_CPUS", Some("2,3,2"), None, "ARL_TPUT_GEN_CPUS"),
        ("ARL_TPUT_MODE", None, None, "ARL_TPUT_MODE"),
        ("ARL_TPUT_MODE", Some("curve"), None, "ARL_TPUT_MODE"),
        ("ARL_TPUT_LADDER", None, Some("full"), "ARL_TPUT_LADDER"),
        (
            "ARL_TPUT_LADDER",
            Some("1,2,3"),
            Some("full"),
            "ARL_TPUT_LADDER",
        ),
        // The common burst (A20) is a point of the full mode only.
        ("ARL_TPUT_BURST", Some("100"), None, "ARL_TPUT_BURST"),
        ("ARL_TPUT_BURST", Some("0"), Some("full"), "ARL_TPUT_BURST"),
        ("ARL_TPUT_BURST", Some("x"), Some("full"), "ARL_TPUT_BURST"),
    ];
    for (var, value, mode, name) in cases {
        let mut c = bin();
        with_valid_tput_env(&mut c);
        if let Some(m) = mode {
            c.env("ARL_TPUT_MODE", m);
            if *var == "ARL_TPUT_BURST" {
                c.env("ARL_TPUT_LADDER", "1,2,3,4");
            }
        }
        match value {
            Some(val) => {
                c.env(var, val);
            }
            None => {
                c.env_remove(var);
            }
        }
        let o = c.args(["tokio", "echo64r"]).output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(
            exit_code(&o),
            2,
            "{name}: stdout={} stderr={err}",
            String::from_utf8_lossy(&o.stdout)
        );
        assert!(err.contains(name), "stderr should name {name}: {err}");
    }
}

fn sample_record() -> TputRecord {
    let mut knobs = Knobs::new();
    knobs.insert("pin_core".into(), json!(1));
    TputRecord {
        kind: "tput".into(),
        runtime: "tokio".into(),
        workload: "echo64r".into(),
        trial: "base".into(),
        knobs,
        server_cpu: 1,
        gen_cpus: vec![2, 3],
        closed_ops_s: 12_345.0,
        mst1ms: 10_000.0,
        mst_capped: false,
        gen_limited: false,
        steps: vec![TputStep {
            offered_rate: 10_000.0,
            achieved_rate: 9_950.0,
            corrected_p99: 800_000,
            lag_p99: Some(20_000),
            lost: 0,
            valid: true,
            passed: true,
            server_cpu_ms: 30,
            gen_cpu_ms: 20,
            ops_per_cpu_s: 330_000.0,
            blocked_ms: Some(0),
            recv_busy: 0.25,
            wall_ms: 3_520,
            phase: Phase::Range,
        }],
        points: vec![
            TputPoint {
                name: "idle".into(),
                offered: 1_000.0,
                achieved: 1_000.0,
                p50: 10_000,
                p75: 12_000,
                p99: 20_000,
                p999: None,
                uncorrected_p99: 18_000,
                lag_p99: Some(5_000),
                valid: true,
                lost: 0,
                server_cpu_ms: 40,
                gen_cpu_ms: 30,
                ops_per_cpu_s: 25_000.0,
                blocked_ms: Some(0),
                recv_busy: 0.25,
                wall_ms: 4_520,
                histogram: "HIST_IDLE".into(),
                uncorrected_histogram: "RAW_IDLE".into(),
                echoes: Some(10),
                data_segs: Some(20),
                all_segs: Some(25),
            },
            TputPoint {
                name: "c90".into(),
                offered: 9_000.0,
                achieved: 8_990.0,
                p50: 15_000,
                p75: 18_000,
                p99: 40_000,
                p999: Some(90_000),
                uncorrected_p99: 35_000,
                lag_p99: Some(8_000),
                valid: true,
                lost: 0,
                server_cpu_ms: 80,
                gen_cpu_ms: 50,
                ops_per_cpu_s: 112_375.0,
                blocked_ms: Some(0),
                recv_busy: 0.25,
                wall_ms: 4_520,
                histogram: "HIST_P90".into(),
                uncorrected_histogram: "RAW_P90".into(),
                echoes: Some(10),
                data_segs: Some(20),
                all_segs: Some(25),
            },
        ],
        dropped: 0,
        gen_invalid: false,
    }
}

#[test]
fn tput_record_round_trips_json_with_kind_tput() {
    let rec = sample_record();
    let json = serde_json::to_string(&rec).unwrap();
    assert!(json.contains("\"kind\":\"tput\""), "{json}");
    let back: TputRecord = serde_json::from_str(&json).unwrap();
    assert_eq!(back, rec);
    assert!(back.points[0].p999.is_none());
    assert_eq!(back.points[1].p999, Some(90_000));
}

fn keys(v: &serde_json::Value) -> Vec<&str> {
    let mut k: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    k.sort_unstable();
    k
}

// The analysis scripts read these names, so a renamed field must fail here and not in a later round.
#[test]
fn tput_record_json_field_names() {
    let v = serde_json::to_value(sample_record()).unwrap();
    assert_eq!(
        keys(&v),
        [
            "closed_ops_s",
            "dropped",
            "gen_cpus",
            "gen_invalid",
            "gen_limited",
            "kind",
            "knobs",
            "mst1ms",
            "mst_capped",
            "points",
            "runtime",
            "server_cpu",
            "steps",
            "trial",
            "workload"
        ]
    );
    assert_eq!(
        keys(&v["steps"][0]),
        [
            "achieved_rate",
            "blocked_ms",
            "corrected_p99",
            "gen_cpu_ms",
            "lag_p99",
            "lost",
            "offered_rate",
            "ops_per_cpu_s",
            "passed",
            "phase",
            "recv_busy",
            "server_cpu_ms",
            "valid",
            "wall_ms"
        ]
    );
    assert_eq!(v["steps"][0]["phase"], json!("range"));
    assert_eq!(serde_json::to_value(Phase::Bisect).unwrap(), json!("bisect"));
    assert_eq!(
        keys(&v["points"][0]),
        [
            "achieved",
            "all_segs",
            "blocked_ms",
            "data_segs",
            "echoes",
            "gen_cpu_ms",
            "histogram",
            "lag_p99",
            "lost",
            "name",
            "offered",
            "ops_per_cpu_s",
            "p50",
            "p75",
            "p99",
            "p99.9",
            "recv_busy",
            "server_cpu_ms",
            "uncorrected_histogram",
            "uncorrected_p99",
            "valid",
            "wall_ms"
        ]
    );
    assert!(v["points"][0]["p99.9"].is_null());
    assert_eq!(v["points"][1]["p99.9"], json!(90_000));
}

#[test]
fn start_server_refuses_pin_core_other_than_server_core() {
    let mut knobs = Knobs::new();
    knobs.insert("pin_core".into(), json!(2));
    let spec = ServerSpec {
        runtime: "tokio".into(),
        msg_bytes: 64,
        core: Some(1),
        knobs,
    };
    match start_server(&spec) {
        Err(StartError::Io(e)) => {
            let msg = e.to_string();
            assert!(msg.contains("pin_core"), "{msg}");
        }
        other => panic!("expected Io refusal, got {other:?}"),
    }
}

fn pin_refusal(pin: serde_json::Value, core: Option<usize>) -> Option<String> {
    let mut knobs = Knobs::new();
    knobs.insert("pin_core".into(), pin);
    let spec = ServerSpec {
        runtime: "tokio".into(),
        msg_bytes: 64,
        core,
        knobs,
    };
    match start_server(&spec) {
        Err(StartError::Io(e)) if e.to_string().contains("pin_core") => Some(e.to_string()),
        _ => None,
    }
}

#[test]
fn start_server_takes_pin_core_only_when_it_is_the_server_core() {
    // The same core is not refused: the call gets as far as the server itself.
    assert_eq!(pin_refusal(json!(1), Some(1)), None);
    assert!(pin_refusal(json!(1), None).is_some());
    assert!(pin_refusal(json!("1"), Some(1)).is_some());
    assert!(pin_refusal(json!(-1), Some(1)).is_some());
}

#[test]
fn unknown_runtime_for_echo64r_exits_2_and_spawn_still_runs() {
    let mut c = bin();
    with_valid_tput_env(&mut c);
    let o = c.args(["not-a-runtime", "echo64r"]).output().unwrap();
    let text = combined(&o);
    assert_eq!(exit_code(&o), 2, "{text}");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("unknown runtime not-a-runtime"), "{err}");

    let out = std::env::temp_dir().join(format!("tput-cli-spawn-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let o = bin()
        .args(["tokio-ct", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let j: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert!(j["count"].as_u64().unwrap() > 0);
    let _ = std::fs::remove_file(&out);
}

#[test]
fn a_setting_these_servers_do_not_read_exits_2() {
    let mut c = bin();
    with_valid_tput_env(&mut c).env("ARL_SMOL_NODELAY", "0");
    let o = c.args(["smol", "echo64r"]).output().unwrap();
    assert_eq!(exit_code(&o), 2, "{}", combined(&o));
    assert!(combined(&o).contains("ARL_SMOL_NODELAY"), "{}", combined(&o));
}
