//! Timer slack: the kernel lets a thread's sleeps, epoll_wait and futex timeouts run late by up to
//! `slack` (default 50 us, `PR_SET_TIMERSLACK(2const)`). Practitioners set it to 1 ns on latency
//! threads. It is per thread and inherited by threads created afterwards, so it is set once in
//! `main` before any runtime starts. Linux only.

/// Parse `ARL_TIMER_SLACK_NS`. 0 is refused: the kernel reads it as "reset to the default".
pub fn parse(raw: &str) -> Result<u64, String> {
    match raw.trim().parse::<u64>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(format!("ARL_TIMER_SLACK_NS: want a positive integer of nanoseconds, got {raw:?}")),
    }
}

#[cfg(target_os = "linux")]
pub fn apply(ns: u64) -> Result<u64, String> {
    // SAFETY: prctl with integer arguments only.
    if unsafe { libc::prctl(libc::PR_SET_TIMERSLACK, ns as libc::c_ulong, 0, 0, 0) } != 0 {
        return Err(format!("PR_SET_TIMERSLACK: {}", std::io::Error::last_os_error()));
    }
    // SAFETY: as above; the return value is the slack in ns.
    let got = unsafe { libc::prctl(libc::PR_GET_TIMERSLACK, 0, 0, 0, 0) };
    if got < 0 { return Err(format!("PR_GET_TIMERSLACK: {}", std::io::Error::last_os_error())); }
    Ok(got as u64)
}

#[cfg(not(target_os = "linux"))]
pub fn apply(_ns: u64) -> Result<u64, String> { Err("timer slack is Linux only (prctl PR_SET_TIMERSLACK)".into()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_accepts_positive_integers_only() {
        assert_eq!(parse("1"), Ok(1));
        assert_eq!(parse(" 50000 "), Ok(50_000));
        for bad in ["0", "", "-1", "1.5", "x"] { assert!(parse(bad).is_err(), "{bad:?}"); }
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn apply_reads_back_and_a_new_thread_inherits_it() {
        std::thread::spawn(|| {
            assert_eq!(apply(1), Ok(1));
            let child = std::thread::spawn(|| unsafe { libc::prctl(libc::PR_GET_TIMERSLACK, 0, 0, 0, 0) });
            assert_eq!(child.join().unwrap(), 1);
        }).join().unwrap();
    }
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn apply_off_linux_is_an_error() { assert!(apply(1).is_err()); }
}
