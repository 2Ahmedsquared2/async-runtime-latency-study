use std::process::Command;

fn run(uc: &str) -> std::process::Output {
    let out = std::env::temp_dir().join(format!("tuned-cli-{uc}-{}.json", std::process::id()));
    Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["tokio-tuned", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .env("TUNED_UC", uc).output().unwrap()
}

#[test]
fn tokio_tuned_u1_runs_from_frozen_config() {
    let o = run("u1");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("tuned config tokio/u1 frozen"));
}

#[test]
fn tokio_tuned_missing_use_case_is_refused() {
    let o = run("u9");
    assert!(!o.status.success());
}
