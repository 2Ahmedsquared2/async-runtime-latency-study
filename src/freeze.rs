//! Config freeze (spec B1): a tuned cell may only run if its config file's
//! SHA-256 is listed in `configs/FROZEN.lock`. A changed file is refused.
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

fn sha_hex(p: &Path) -> io::Result<String> {
    let d = Sha256::digest(fs::read(p)?);
    Ok(d.iter().map(|b| format!("{b:02x}")).collect())
}

/// One lock line: `<sha256>  <file name>`.
pub fn lock_line(cfg: &Path) -> io::Result<String> {
    Ok(format!("{}  {}\n", sha_hex(cfg)?, cfg.file_name().unwrap().to_string_lossy()))
}

/// Ok if the lock lists this exact file content; Err otherwise.
pub fn verify(lock: &Path, cfg: &Path) -> Result<(), String> {
    let want = lock_line(cfg).map_err(|e| e.to_string())?;
    let l = fs::read_to_string(lock).map_err(|e| e.to_string())?;
    if l.lines().any(|x| format!("{x}\n") == want) { Ok(()) }
    else { Err(format!("{} not frozen in {}", cfg.display(), lock.display())) }
}
