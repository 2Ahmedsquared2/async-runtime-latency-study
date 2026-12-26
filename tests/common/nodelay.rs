//! Reads TCP_NODELAY back from the sockets of a running server, for the throughput tests. Linux only.

/// TCP_NODELAY of the server's side of the open connections. The descriptors are copied out of the live process.
pub fn server_nodelay(pid: u32) -> Option<Vec<bool>> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let pidfd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32;
    assert!(pidfd >= 0, "pidfd_open: {}", std::io::Error::last_os_error());
    let pidfd = unsafe { OwnedFd::from_raw_fd(pidfd) };
    let mut socks = Vec::new();
    for e in std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?.flatten() {
        let n: i32 = e.file_name().to_str()?.parse().ok()?;
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_getfd, pidfd.as_raw_fd(), n, 0) } as i32;
        if fd < 0 { continue; }
        let s = unsafe { std::net::TcpStream::from_raw_fd(fd) };
        if let (Ok(a), Ok(b)) = (s.local_addr(), s.peer_addr()) { socks.push((a, b, s.nodelay().unwrap())); }
    }
    // The server's port is the one that every connection has on one side.
    let port = socks.iter().map(|s| s.0.port()).find(|p| socks.iter().filter(|s| s.0.port() == *p).count() > 1)?;
    Some(socks.iter().filter(|s| s.0.port() == port).map(|s| s.2).collect())
}
