//! Every line of configs/rt2/rivals.trials against the real binary. A trial must be accepted in each test it is meant for, with exactly
//! the settings it names, and a trial with a `# only:` line must be refused in the other tests, which is why it has that line.
use std::collections::HashMap;
use std::process::Command;

const TESTS: [&str; 4] = ["spawn", "wake", "timer1ms", "echo64"];
/// Trials with a setting that this binary does not have yet. They must be refused, so this test fails as soon as the setting is there: empty the list then.
const NOT_YET: [&str; 2] = ["smol-spin", "compio-spin"];

struct Trial { name: String, rt: String, env: Vec<(String, String)>, only: Option<String> }

/// Same line format as scripts/knob_sweep.sh: name|binary|runtime|ENV=VAL;ENV2=VAL2, and `# only: name|workload`.
fn trials() -> Vec<Trial> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/configs/rt2/rivals.trials")).unwrap();
    let only: HashMap<&str, &str> = text.lines().filter_map(|l| l.strip_prefix("# only: ")?.split_once('|')).collect();
    text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| {
        let f: Vec<&str> = l.split('|').collect();
        assert_eq!(f.len(), 4, "bad trial line: {l}");
        let env = f[3].split(';').map(|kv| { let (k, v) = kv.split_once('=').unwrap(); (k.into(), v.into()) }).collect();
        Trial { name: f[0].into(), rt: f[2].into(), env, only: only.get(f[0]).map(|w| w.to_string()) }
    }).collect()
}

fn run(t: &Trial, wl: &str) -> (Option<i32>, String, Option<serde_json::Value>) {
    let out = std::env::temp_dir().join(format!("rivals-{}-{wl}-{}.json", t.name, std::process::id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([t.rt.as_str(), wl, "0.02", "0.1", out.to_str().unwrap()])
        .env_remove("ARL_KNOBS").env_remove("ARL_SMOL_PIN_CORE")
        .envs(t.env.iter().map(|(k, v)| (k, v))).output().unwrap();
    let v = std::fs::read_to_string(&out).ok().map(|s| serde_json::from_str(&s).unwrap());
    let _ = std::fs::remove_file(&out);
    (o.status.code(), String::from_utf8_lossy(&o.stderr).into_owned(), v)
}

// One test, so that the runs do not take each other's core.
#[test]
fn every_trial_runs_where_it_is_meant_to_and_nowhere_else() {
    let all = trials();
    assert_eq!((all.len(), all.iter().filter(|t| t.only.is_some()).count()), (25, 5));
    for n in NOT_YET { assert!(all.iter().any(|t| t.name == n), "{n} is not in the file"); }
    let mut ran = 0;
    for t in &all {
        if t.rt == "rt2" && !cfg!(feature = "rt2") { continue; }
        for wl in TESTS {
            let what = format!("{}/{wl}", t.name);
            let (code, err, v) = run(t, wl);
            if NOT_YET.contains(&t.name.as_str()) {
                assert!(code == Some(2) && err.contains("unsupported setting awake"), "{what} is no longer refused for its setting `awake`: take {} out of NOT_YET ({code:?}: {err})", t.name);
                assert!(v.is_none(), "{what} was refused and wrote a result");
                continue;
            }
            if t.only.as_deref().is_some_and(|w| w != wl) {
                assert_eq!(code, Some(2), "{what} is outside its scope and was not refused: {err}");
                assert!(v.is_none(), "{what} was refused and wrote a result");
                continue;
            }
            // Exit 3 = this kernel refused the ring setup; the settings themselves were accepted.
            if code == Some(3) { assert!(err.contains("NOT RUN"), "{what}: {err}"); eprintln!("NOT RUN here: {what}: {err}"); continue; }
            assert_eq!(code, Some(0), "{what}: {err}");
            let v = v.unwrap_or_else(|| panic!("{what}: no output"));
            assert!(v["count"].as_u64().unwrap() > 0, "{what}: {v}");
            if let Some((_, raw)) = t.env.iter().find(|(k, _)| k == "ARL_KNOBS") {
                assert_eq!(v["knobs"], serde_json::from_str::<serde_json::Value>(raw).unwrap(), "{what}");
            }
            ran += 1;
        }
    }
    // tokio and smol need no ring, so at least their seven and two trials that are here ran in all four tests, and the four with a timerfd in one.
    assert!(ran >= 9 * 4 + 4, "only {ran} runs");
}
