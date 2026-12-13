//! A2: registered buffers. monoio 0.2.4 has no registered-buffer API, so the knob is
//! measured on a raw io_uring echo pair (src/uring_raw.rs): plain Read/Write versus
//! ReadFixed/WriteFixed on buffers registered with the ring. Same echo64/echo4k shape.
use std::process::{Command, Output};

fn run(wl: &str, knobs: &str, refuse: bool) -> (Output, std::path::PathBuf) {
    let out = std::env::temp_dir().join(format!("uring-raw-{wl}-{}-{}.json", knobs.len(), std::process::id()));
    let _ = std::fs::remove_file(&out);
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    c.args(["uring-raw", wl, "0.02", "0.1", out.to_str().unwrap()]).env("ARL_KNOBS", knobs);
    if refuse { c.env("ARL_FORCE_URING_REFUSE", "1"); } else { c.env_remove("ARL_FORCE_URING_REFUSE"); }
    (c.output().unwrap(), out)
}
fn err(o: &Output) -> String { String::from_utf8_lossy(&o.stderr).into_owned() }

#[test]
fn base_and_registered_echo_both_run_and_record() {
    for knobs in [r#"{"registered_buffers":false}"#, r#"{"registered_buffers":true}"#] {
        for wl in ["echo64", "echo4k"] {
            let (o, out) = run(wl, knobs, false);
            if o.status.code() == Some(4) { assert!(err(&o).starts_with("NOT RUN:")); continue; }
            assert!(o.status.success(), "{}", err(&o));
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
            assert!(v["count"].as_u64().unwrap() > 10, "{v}");
            assert_eq!(v["knobs"]["registered_buffers"], knobs.contains("true"));
        }
    }
}
#[test]
fn registration_refusal_is_not_run() {
    let (o, out) = run("echo64", r#"{"registered_buffers":true}"#, true);
    assert_eq!(o.status.code(), Some(4), "{}", err(&o));
    assert!(err(&o).starts_with("NOT RUN:"));
    assert!(!out.exists());
}
#[test]
fn non_echo_workloads_and_unknown_keys_are_refused() {
    assert_eq!(run("spawn", "{}", false).0.status.code(), Some(2));
    assert_eq!(run("echo64", r#"{"sqpoll":true}"#, false).0.status.code(), Some(2));
}
#[test]
fn ring_setup_refusal_is_not_run_even_without_registration() {
    let (o, out) = run("echo64", r#"{"registered_buffers":false}"#, true);
    assert_eq!(o.status.code(), Some(4), "{}", err(&o));
    assert!(err(&o).starts_with("NOT RUN:"));
    assert!(!out.exists());
}
#[test]
fn server_core_is_distinct_from_pinned_client_core() {
    let cores = core_affinity::get_core_ids().unwrap();
    if cores.len() < 2 { return; }
    let c = cores[0].id;
    assert_ne!(async_runtime_latency::uring_raw::server_core(c, &cores.iter().map(|x| x.id).collect::<Vec<_>>()), Some(c));
    assert_eq!(async_runtime_latency::uring_raw::server_core(c, &[c]), None);
}
