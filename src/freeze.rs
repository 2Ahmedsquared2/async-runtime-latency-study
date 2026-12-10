//! Config freeze (spec B1): a tuned cell may only run if its config file's
//! SHA-256 is listed in `configs/FROZEN.lock`. A changed file is refused.
//! Lock lines are `<sha256>  <runtime>/<use_case>.json`, relative to `configs/tuned`.
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

/// One lock line for `rel` (relative to `dir`).
pub fn lock_line(dir: &Path, rel: &str) -> Result<String, String> {
    let bytes = fs::read(dir.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    let hex: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("{hex}  {rel}\n"))
}

/// Ok if the lock lists this exact file content; Err otherwise.
pub fn verify(lock: &Path, dir: &Path, rel: &str) -> Result<(), String> {
    let want = lock_line(dir, rel)?;
    let l = fs::read_to_string(lock).map_err(|e| format!("{}: {e}", lock.display()))?;
    if l.lines().any(|x| format!("{x}\n") == want) {
        Ok(())
    } else {
        Err(format!("{rel} not frozen in {}", lock.display()))
    }
}
