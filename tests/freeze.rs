use async_runtime_latency::freeze;
use std::path::Path;

const RUNTIMES: [&str; 3] = ["tokio", "compio", "smol"];
const USE_CASES: [&str; 6] = ["u1", "u2", "u3", "u4", "u5", "u6"];

fn root() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }

#[test]
fn all_18_presets_are_frozen() {
    let lock = root().join("configs/FROZEN.lock");
    let dir = root().join("configs/tuned");
    for r in RUNTIMES { for u in USE_CASES {
        freeze::verify(&lock, &dir, &format!("{r}/{u}.json")).unwrap_or_else(|e| panic!("{e}"));
    }}
    let n = std::fs::read_to_string(&lock).unwrap().lines().filter(|l| !l.trim().is_empty()).count();
    assert_eq!(n, 18);
}

#[test]
fn changed_config_is_refused() {
    let tmp = std::env::temp_dir().join(format!("freeze-test-{}", std::process::id()));
    std::fs::create_dir_all(tmp.join("tokio")).unwrap();
    std::fs::write(tmp.join("tokio/u1.json"), "{\"a\":1}").unwrap();
    let lock = tmp.join("FROZEN.lock");
    std::fs::write(&lock, freeze::lock_line(&tmp, "tokio/u1.json").unwrap()).unwrap();
    assert!(freeze::verify(&lock, &tmp, "tokio/u1.json").is_ok());
    std::fs::write(tmp.join("tokio/u1.json"), "{\"a\":2}").unwrap();
    assert!(freeze::verify(&lock, &tmp, "tokio/u1.json").is_err());
    assert!(freeze::verify(&lock, &tmp, "tokio/u2.json").is_err());
    let _ = std::fs::remove_dir_all(&tmp);
}
