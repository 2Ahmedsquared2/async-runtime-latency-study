//! How many TCP data segments a server answers with, for the echo server tests. Linux only.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::fd::AsRawFd;
use std::time::Duration;

/// Data segments this socket has received: `tcpi_data_segs_in`, at byte 152 of the kernel's `struct tcp_info`.
fn data_segs_in(s: &TcpStream) -> u32 {
    let mut b = [0u8; 160];
    let mut len = b.len() as libc::socklen_t;
    // SAFETY: a live fd, and a buffer of `len` bytes that the kernel fills at most.
    let r = unsafe { libc::getsockopt(s.as_raw_fd(), libc::IPPROTO_TCP, libc::TCP_INFO, b.as_mut_ptr().cast(), &mut len) };
    assert!(r == 0 && len as usize == b.len(), "TCP_INFO gave {len} bytes");
    u32::from_ne_bytes(b[152..156].try_into().unwrap())
}

/// Sends eight 64-byte messages in one write and reads the echoes. With TCP_NODELAY on the server, each of its writes is one segment.
pub fn segments_for_eight_messages(addr: SocketAddr) -> u32 {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_nodelay(true).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(&[7u8; 8 * 64]).unwrap();
    s.read_exact(&mut [0u8; 8 * 64]).unwrap();
    data_segs_in(&s)
}
