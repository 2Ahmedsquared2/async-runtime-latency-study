//! A2: registered buffers as a raw io_uring echo pair (runtime `uring-fixed`).
//!
//! monoio 0.2 and compio 0.13 do not expose IORING_REGISTER_BUFFERS, so this drives
//! the pinned io-uring crate directly: one ring, one thread, a loopback TCP pair.
//! The closed echo loop matches the other runtimes (A3): client writes `size` bytes,
//! the server side reads them all and writes them back, the client reads them all,
//! and the whole round trip is one sample. Knob `registered` picks the op family:
//! true = register_buffers + WRITE_FIXED/READ_FIXED, false = plain WRITE/READ on the
//! same ring (the trial's own base), so the contrast isolates buffer registration.
use hdrhistogram::Histogram;
use io_uring::{opcode, types, IoUring};
use serde_json::Value;
use std::net::{TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

use crate::adapters::Knobs;
use crate::workloads::{hist, record_ns};

/// Only EINVAL/EPERM/ENOSYS mean the kernel refused (exit 3, NOT RUN); anything else is a plain error.
pub fn uring_refusal(what: &str, e: std::io::Error) -> String {
    match e.raw_os_error() {
        Some(libc::EINVAL | libc::EPERM | libc::ENOSYS) => format!("NOT RUN: kernel refused io_uring {what}: {e}"),
        _ => format!("io_uring {what} failed: {e}"),
    }
}

/// Each op carries its own number as `user_data`; a completion with another number is not its result.
pub fn check_completion(want: u64, got: u64) -> Result<(), String> {
    if got == want { Ok(()) } else { Err(format!("io_uring completion of op {got} while waiting for op {want}")) }
}
struct Pair { ring: IoUring, client: TcpStream, server: TcpStream, bufs: [Vec<u8>; 2], fixed: bool, seq: u64 }

impl Pair {
    /// Submit one op and wait for its completion; returns the byte count.
    fn op(&mut self, write: bool, side: usize, off: usize, len: usize) -> Result<usize, String> {
        let fd = types::Fd(if side == 0 { self.client.as_raw_fd() } else { self.server.as_raw_fd() });
        let p = self.bufs[side][off..].as_mut_ptr();
        let (l, idx) = (len as u32, side as u16);
        let e = match (write, self.fixed) {
            (true, true) => opcode::WriteFixed::new(fd, p, l, idx).build(),
            (false, true) => opcode::ReadFixed::new(fd, p, l, idx).build(),
            (true, false) => opcode::Write::new(fd, p, l).build(),
            (false, false) => opcode::Read::new(fd, p, l).build(),
        };
        self.seq += 1;
        let e = e.user_data(self.seq);
        // SAFETY: the buffer lives in self.bufs (registered at index `side` when fixed) and
        // outlives the op, because we wait for its completion before returning.
        unsafe { self.ring.submission().push(&e).map_err(|_| "submission queue full".to_string())?; }
        // From here the op may be in flight: never return while the kernel could still touch the buffers.
        let c = loop {
            if let Some(c) = self.ring.completion().next() { break c; }
            match self.ring.submit_and_wait(1) {
                Ok(_) => {}
                Err(e) if e.raw_os_error() == Some(libc::EINTR) => {}
                Err(e) => { self.leak_bufs(); return Err(format!("submit: {e}")); }
            }
        };
        // Not our completion: our op may still be in flight, as after a failed submit.
        if let Err(e) = check_completion(self.seq, c.user_data()) { self.leak_bufs(); return Err(e); }
        let r = c.result();
        if r < 0 { return Err(format!("{} {}: {}", if write { "write" } else { "read" }, if self.fixed { "fixed" } else { "plain" }, std::io::Error::from_raw_os_error(-r))); }
        if r == 0 && len > 0 { return Err("peer closed".into()); }
        Ok(r as usize)
    }
    /// An op may still be in flight after a failed submit/wait or a stranger's completion, and dropping the ring does not
    /// synchronously cancel it on every supported kernel: leak the buffers instead of freeing them.
    fn leak_bufs(&mut self) { for b in &mut self.bufs { std::mem::forget(std::mem::take(b)); } }
    fn all(&mut self, write: bool, side: usize, size: usize) -> Result<(), String> {
        let mut n = 0; while n < size { n += self.op(write, side, n, size - n)?; } Ok(())
    }
    fn round_trip(&mut self, size: usize) -> Result<(), String> {
        self.all(true, 0, size)?; self.all(false, 1, size)?; self.all(true, 1, size)?; self.all(false, 0, size)
    }
}

pub fn run(wl: &str, w: Duration, m: Duration, k: &Knobs) -> Result<Histogram<u64>, String> {
    for key in k.keys() { if !["registered", "pin_core", "entries", "nodelay"].contains(&key.as_str()) { return Err(format!("unsupported setting {key}")); } }
    let fixed = k.get("registered").and_then(Value::as_bool).ok_or("uring-fixed needs registered: true|false")?;
    let size = match wl { "echo64" => 64, "echo4k" => 4096, o => return Err(format!("uring-fixed: workload {o} not supported (echo64|echo4k only)")) };
    let entries = match k.get("entries") { None => 8, Some(v) => match v.as_u64() {
        Some(e) if (1..=4096).contains(&e) && e.is_power_of_two() => e as u32,
        _ => return Err(format!("entries {v} must be a power of two in 1..=4096")) } };
    let nd = match k.get("nodelay") { None => true, Some(v) => v.as_bool().ok_or(format!("nodelay {v} must be true|false"))? };
    let pin = match k.get("pin_core") { None => None, Some(v) => Some(v.as_u64().ok_or(format!("pin_core {v} must be a core number"))?) };
    if let Some(c) = pin {
        if !core_affinity::set_for_current(core_affinity::CoreId { id: c as usize }) { return Err(format!("could not pin to core {c}")); }
    }
    let l = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let client = TcpStream::connect(l.local_addr().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let (server, _) = l.accept().map_err(|e| e.to_string())?;
    for s in [&client, &server] { s.set_nodelay(nd).map_err(|e| e.to_string())?; }
    let ring = IoUring::new(entries).map_err(|e| uring_refusal("setup", e))?;
    let mut p = Pair { ring, client, server, bufs: [vec![1u8; size], vec![0u8; size]], fixed, seq: 0 };
    if fixed {
        let iov: Vec<libc::iovec> = p.bufs.iter_mut().map(|b| libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: b.len() }).collect();
        // SAFETY: the iovecs point into p.bufs, which are never reallocated and outlive the ring's use of them.
        unsafe { p.ring.submitter().register_buffers(&iov) }.map_err(|e| uring_refusal("register_buffers", e))?;
    }
    let mut h = hist();
    let end = Instant::now() + w;
    while Instant::now() < end { p.round_trip(size)?; }
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let end = Instant::now() + m;
    let mut seq = 0u8;
    while Instant::now() < end {
        seq = seq.wrapping_add(1); p.bufs[0].fill(seq);
        let t = Instant::now(); p.round_trip(size)?; let v = t.elapsed().as_nanos() as u64;
        if p.bufs[0][0] != seq || p.bufs[0][size - 1] != seq { return Err("echo payload mismatch".into()); }
        record_ns(&mut h, v);
    }
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    if fixed { let _ = p.ring.submitter().unregister_buffers(); }
    Ok(h)
}
