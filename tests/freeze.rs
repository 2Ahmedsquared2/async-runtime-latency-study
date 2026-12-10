use async_runtime_latency::freeze::{verify, lock_line};
use std::fs;

#[test]
fn tuned_config_must_be_in_lock() {
    let d = std::env::temp_dir().join(format!("frz{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    let cfg = d.join("u1.toml");
    fs::write(&cfg, "event_interval = 1\n").unwrap();
    let lock = d.join("FROZEN.lock");
    fs::write(&lock, "").unwrap();
    assert!(verify(&lock, &cfg).is_err(), "unlocked config must be refused");
    fs::write(&lock, lock_line(&cfg).unwrap()).unwrap();
    assert!(verify(&lock, &cfg).is_ok());
    fs::write(&cfg, "event_interval = 2\n").unwrap();
    assert!(verify(&lock, &cfg).is_err(), "edited config must be refused");
}

#[test]
fn repo_tuned_configs_are_frozen() {
    for e in fs::read_dir("configs/tuned/tokio").unwrap() {
        let p = e.unwrap().path();
        verify(std::path::Path::new("configs/FROZEN.lock"), &p).unwrap();
    }
}
