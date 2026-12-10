//! Pre-registered tier-2 ("tuned") configurations, one JSON file per
//! runtime and use case under `configs/tuned/`. Frozen before any data
//! (see docs/preregistered-tuning.md); a change means a new named tier.
#![allow(dead_code)]

use serde::Deserialize;
use std::path::Path;

pub const RUNTIMES: [&str; 3] = ["tokio", "compio", "smol"];
pub const USE_CASES: [&str; 6] = ["u1", "u2", "u3", "u4", "u5", "u6"];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TunedConfig {
    pub runtime: String,
    pub use_case: String,
    pub tier: String,
    pub allocator: String,
    pub settings: serde_json::Map<String, serde_json::Value>,
    pub rationale: String,
}

pub fn load(dir: &Path, runtime: &str, use_case: &str) -> Result<TunedConfig, String> {
    let p = dir.join(runtime).join(format!("{use_case}.json"));
    let s = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let c: TunedConfig = serde_json::from_str(&s).map_err(|e| format!("{}: {e}", p.display()))?;
    if c.runtime != runtime || c.use_case != use_case || c.tier != "tuned" {
        return Err(format!("{}: runtime/use_case/tier mismatch", p.display()));
    }
    if c.settings.is_empty() || c.rationale.trim().is_empty() {
        return Err(format!("{}: empty settings or rationale", p.display()));
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preregistered_config_loads() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("configs/tuned");
        for r in RUNTIMES {
            for u in USE_CASES {
                load(&dir, r, u).unwrap_or_else(|e| panic!("{e}"));
            }
        }
    }

    #[test]
    fn doc_lists_every_config() {
        let doc = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/preregistered-tuning.md"),
        )
        .expect("doc exists");
        for r in RUNTIMES {
            for u in USE_CASES {
                assert!(doc.contains(&format!("configs/tuned/{r}/{u}.json")), "{r}/{u} missing from doc");
            }
        }
    }
}
