//! The tokio and smol echo must match the other runtimes: TCP_NODELAY set the same way on
//! both ends, and one connection for the warm-up and the measurement.
//! The tests look at this process's own sockets while an echo runs.
use async_runtime_latency::workloads::{self, NODELAY};
use std::collections::BTreeSet;
use std::net::TcpStream;
use std::os::fd::{FromRawFd, IntoRawFd};
use std::sync::{atomic::Ordering::Relaxed, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// One echo at a time: the socket scan and NODELAY are process-wide.
fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// (local port, peer port, nodelay) of every connected TCP socket in this process.
fn connected() -> Vec<(u16, u16, bool)> {
    (3..256).filter_map(|fd| {
        // SAFETY: only getsockname, getpeername and getsockopt are called, which fail cleanly on a
        // descriptor that is closed or no socket; into_raw_fd gives it back without closing it.
        if unsafe { libc::fcntl(fd, libc::F_GETFD) } < 0 { return None; }
        let s = unsafe { TcpStream::from_raw_fd(fd) };
        let r = match (s.local_addr(), s.peer_addr(), s.nodelay()) { (Ok(l), Ok(p), Ok(n)) => Some((l.port(), p.port(), n)), _ => None };
        let _ = s.into_raw_fd();
        r
    }).collect()
}

fn tokio_echo() {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
        .block_on(workloads::echo_tokio(64, Duration::from_millis(200), Duration::from_millis(200)));
}
fn smol_echo() { smol::block_on(workloads::echo_smol(64, Duration::from_millis(200), Duration::from_millis(200))); }

/// Every socket seen while `echo` runs.
fn sockets_during(echo: fn()) -> Vec<(u16, u16, bool)> {
    let before: BTreeSet<_> = connected().into_iter().map(|s| (s.0, s.1)).collect();
    let t = std::thread::spawn(echo);
    let mut seen = Vec::new();
    while !t.is_finished() {
        std::thread::sleep(Duration::from_millis(20));
        seen.extend(connected().into_iter().filter(|s| !before.contains(&(s.0, s.1))));
    }
    t.join().unwrap();
    assert!(!seen.is_empty(), "no echo socket seen");
    seen
}

/// Every socket of the echo, on both ends, carries `want`.
fn check_nodelay(echo: fn(), want: bool) {
    let _t = turn();
    NODELAY.store(want, Relaxed);
    let seen = sockets_during(echo);
    NODELAY.store(true, Relaxed);
    let seen: BTreeSet<_> = seen.into_iter().collect();
    assert!(seen.len() >= 2, "want both ends of a connection, got {seen:?}");
    assert!(seen.iter().all(|s| s.2 == want), "(local, peer, nodelay) with nodelay={want}: {seen:?}");
}
#[test]
fn tokio_echo_sets_nodelay_on_both_ends() { check_nodelay(tokio_echo, true); }
#[test]
fn smol_echo_sets_nodelay_on_both_ends() { check_nodelay(smol_echo, true); }
#[test]
fn nodelay_off_means_both_ends() { check_nodelay(tokio_echo, false); check_nodelay(smol_echo, false); }

fn check_one_connection(echo: fn()) {
    let _t = turn();
    let pairs: BTreeSet<_> = sockets_during(echo).into_iter().map(|(l, p, _)| (l.min(p), l.max(p))).collect();
    assert_eq!(pairs.len(), 1, "warm-up and measurement used different connections: {pairs:?}");
}
#[test]
fn tokio_echo_warms_the_connection_it_measures() { check_one_connection(tokio_echo); }
#[test]
fn smol_echo_warms_the_connection_it_measures() { check_one_connection(smol_echo); }
