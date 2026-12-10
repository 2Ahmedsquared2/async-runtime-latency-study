//! Config freeze (spec B1): a tuned config may only be used if its SHA-256 is
//! listed in `configs/FROZEN.lock` (`<sha256>  <relative path>` per line).
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

pub type Lock = BTreeMap<String, String>;

pub fn sha256_file(p: &Path) -> Result<String, String> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect())
}

pub fn parse_lock(s: &str) -> Result<Lock, String> {
    let mut m = Lock::new();
    for (i, l) in s.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') { continue; }
        let (h, p) = l.split_once("  ").ok_or(format!("lock line {}: bad format", i + 1))?;
        if h.len() != 64 || !h.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("lock line {}: bad hash", i + 1));
        }
        m.insert(p.trim().to_string(), h.to_ascii_lowercase());
    }
    Ok(m)
}

pub fn read_lock(p: &Path) -> Result<Lock, String> {
    parse_lock(&std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?)
}

/// Refuses a config that is missing from the lock or whose hash changed.
pub fn verify(root: &Path, lock: &Lock, rel: &str) -> Result<(), String> {
    let want = lock.get(rel).ok_or(format!("{rel}: not in FROZEN.lock"))?;
    let got = sha256_file(&root.join(rel))?;
    if &got != want { return Err(format!("{rel}: hash {got} != frozen {want}")); }
    Ok(())
}
