use std::process::Command;

fn run(uc: &str) -> std::process::Output {
    let out = std::env::temp_dir().join(format!("tuned-cli-{uc}-{}.json", std::process::id()));
    Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["tokio-tuned", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .env("TUNED_UC", uc).output().unwrap()
}

#[test]
#[cfg(feature = "mimalloc")] // presets request mimalloc; default build refuses them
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

fn run_wl(uc: &str, wl: &str) -> (std::process::Output, std::path::PathBuf) {
    let out = std::env::temp_dir().join(format!("tuned-cli-{uc}-{wl}-{}.json", std::process::id()));
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["tokio-tuned", wl, "0.02", "0.05", out.to_str().unwrap()])
        .env("TUNED_UC", uc).output().unwrap();
    (o, out)
}

#[test]
fn tokio_tuned_u2_per_core_replication_is_refused_not_ignored() {
    let (o, _) = run_wl("u2", "spawn");
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
}

#[test]
#[cfg(feature = "mimalloc")] // presets request mimalloc; default build refuses them
fn tokio_tuned_runs_fanout64_and_uneven() {
    for wl in ["fanout64", "uneven"] {
        let (o, _) = run_wl("u1", wl);
        assert!(o.status.success(), "{wl}: {}", String::from_utf8_lossy(&o.stderr));
    }
}

#[test]
#[cfg(feature = "mimalloc")] // presets request mimalloc; default build refuses them
fn tokio_tuned_output_records_use_case_sha_and_allocator() {
    let (o, out) = run_wl("u1", "spawn");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap();
    assert_eq!(j["tuned_uc"], "u1");
    assert_eq!(j["config_sha256"].as_str().unwrap().len(), 64);
    assert!(j["allocator"].is_string());
    assert!(j["pinned"].is_string());
}

#[test]
fn tokio_tuned_allocator_mismatch_is_refused_or_matches() {
    let o = run("u1");
    let linked = if cfg!(feature = "mimalloc") { "mimalloc" } else { "system" };
    if linked == "system" {
        // every frozen tokio preset requests mimalloc: a system-allocator build must refuse
        assert_eq!(o.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&o.stderr).contains("allocator"));
    } else {
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }
}

// Pin failures cannot be forced on a normal machine, so the harness honours
// ARL_FORCE_PIN_FAIL=worker|block_on to take the real refusal path.
#[cfg(feature = "mimalloc")]
fn run_pin_fail(uc: &str, which: &str) -> (std::process::Output, std::path::PathBuf) {
    let out = std::env::temp_dir().join(format!("tuned-pinfail-{uc}-{which}-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["tokio-tuned", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .env("TUNED_UC", uc).env("ARL_FORCE_PIN_FAIL", which).output().unwrap();
    (o, out)
}

#[test]
#[cfg(feature = "mimalloc")]
fn worker_pin_failure_exits_2_without_result() {
    let (o, out) = run_pin_fail("u6", "worker");
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("could not pin worker"));
    assert!(!out.exists());
}

#[test]
#[cfg(feature = "mimalloc")]
fn block_on_pin_failure_exits_2_without_result() {
    let (o, out) = run_pin_fail("u1", "block_on");
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("could not pin the block_on thread"));
    assert!(!out.exists());
}
