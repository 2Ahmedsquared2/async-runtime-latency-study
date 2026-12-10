use async_runtime_latency::freeze;
use std::path::Path;

fn root() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }

#[test]
fn every_tuned_config_matches_lock() {
    let lock = freeze::read_lock(&root().join("configs/FROZEN.lock")).unwrap();
    for r in ["tokio", "compio", "smol"] { for u in ["u1","u2","u3","u4","u5","u6"] {
        let rel = format!("configs/tuned/{r}/{u}.json");
        freeze::verify(root(), &lock, &rel).unwrap_or_else(|e| panic!("{e}"));
    }}
}

#[test]
fn changed_config_is_refused() {
    let d = std::env::temp_dir().join(format!("freeze-{}", std::process::id()));
    std::fs::create_dir_all(d.join("c")).unwrap();
    std::fs::write(d.join("c/x.json"), "{}").unwrap();
    let lock = freeze::parse_lock(&format!("{}  c/x.json\n", freeze::sha256_file(&d.join("c/x.json")).unwrap())).unwrap();
    assert!(freeze::verify(&d, &lock, "c/x.json").is_ok());
    std::fs::write(d.join("c/x.json"), "{ }").unwrap();
    assert!(freeze::verify(&d, &lock, "c/x.json").is_err());
    assert!(freeze::verify(&d, &lock, "c/missing.json").is_err());
}
