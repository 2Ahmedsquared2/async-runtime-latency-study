//! Every line of configs/round2/trials against the real binary: an active line must be accepted
//! with exactly the settings it names, and a `# NOT RUN` line must be refused, so a hook that is
//! not wired can never silently measure its own baseline.
use std::process::Command;

struct Trial { not_run: bool, name: String, rt: String, env: Vec<(String, String)> }

/// Same line format as scripts/knob_sweep.sh: name|binary|runtime|ENV=VAL;ENV2=VAL2.
fn trials(not_run: bool) -> Vec<Trial> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/configs/round2/trials")).unwrap();
    text.lines().filter_map(|l| {
        let (nr, row) = match l.strip_prefix("# NOT RUN") {
            Some(r) => (true, r.split_once(": ").expect("NOT RUN line without ': '").1),
            None if l.is_empty() || l.starts_with('#') => return None,
            None => (false, l),
        };
        let f: Vec<&str> = row.split('|').collect();
        assert_eq!(f.len(), 4, "bad trial line: {l}");
        let env = f[3].split(';').filter(|kv| !kv.is_empty())
            .map(|kv| { let (k, v) = kv.split_once('=').unwrap(); (k.to_string(), v.to_string()) }).collect();
        Some(Trial { not_run: nr, name: f[0].to_string(), rt: f[2].to_string(), env })
    }).filter(|t| t.not_run == not_run).collect()
}
fn run(tag: &str, rt: &str, env: &[(String, String)]) -> (std::process::Output, Option<serde_json::Value>) {
    let out = std::env::temp_dir().join(format!("r2-{tag}-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, "echo64", "0.02", "0.05", out.to_str().unwrap()])
        .envs(env.iter().map(|(k, v)| (k, v))).output().unwrap();
    let v = std::fs::read_to_string(&out).ok().map(|s| serde_json::from_str(&s).unwrap());
    let _ = std::fs::remove_file(&out);
    (o, v)
}

#[test]
fn active_trials_are_accepted_with_their_exact_settings() {
    for Trial { name, rt, env, .. } in trials(false) {
        let (o, v) = run(&name, &rt, &env);
        let err = String::from_utf8_lossy(&o.stderr);
        // Exit 3 = this kernel refused the ring setup; the knob itself was accepted.
        if o.status.code() == Some(3) { assert!(err.contains("NOT RUN"), "{name}: {err}"); continue; }
        assert!(o.status.success(), "{name}: {err}");
        let v = v.unwrap_or_else(|| panic!("{name}: no output"));
        if let Some((_, raw)) = env.iter().find(|(k, _)| k == "ARL_KNOBS") {
            let want: serde_json::Value = serde_json::from_str(raw).unwrap();
            assert_eq!(v["knobs"], want, "{name}");
            if !want["sqpoll_idle_ms"].is_null() {
                assert!(v["uring_probe"]["rings"][0]["sq_thread"].as_i64().unwrap_or(-1) > 0, "{name}: no SQ thread: {v}");
            }
        }
    }
}
#[test]
fn not_run_trials_are_refused_not_measured_as_the_base() {
    for Trial { name, rt, env, .. } in trials(true) {
        let (o, v) = run(&name, &rt, &env);
        assert_eq!(o.status.code(), Some(2), "{name}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(v.is_none(), "{name} wrote a result");
    }
}
#[test]
fn io_uring_hooks_are_active() {
    let active = trials(false);
    for n in ["monoio-sqpoll", "monoio-coop-taskrun", "monoio-defer-taskrun", "compio-sqpoll"] {
        assert!(active.iter().any(|t| t.name == n), "{n} is not active");
    }
}
#[test]
fn knob_value_of_the_wrong_type_is_refused() {
    for (i, (rt, knobs)) in [("monoio-knob", r#"{"coop_taskrun":"true"}"#), ("monoio-knob", r#"{"sqpoll_idle_ms":"10"}"#),
        ("monoio-knob", r#"{"driver":1}"#), ("compio-knob", r#"{"sqpoll_idle_ms":true}"#)].into_iter().enumerate() {
        let (o, v) = run(&format!("type{i}"), rt, &[("ARL_KNOBS".to_string(), knobs.to_string())]);
        assert_eq!(o.status.code(), Some(2), "{rt} {knobs}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(v.is_none(), "{rt} {knobs} wrote a result");
    }
}
