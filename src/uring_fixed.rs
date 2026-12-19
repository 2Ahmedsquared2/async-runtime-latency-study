//! A2: registered buffers as a raw io_uring echo pair (runtime `uring-fixed`).
//!
//! monoio 0.2 and compio 0.13 do not expose IORING_REGISTER_BUFFERS, so this drives
//! the pinned io-uring crate directly: one ring, one thread, a loopback TCP pair.
//! The closed echo loop matches the other runtimes (A3): client writes `size` bytes,
//! the server side reads them all and writes them back, the client reads them all,
//! and the whole round trip is one sample. Knob `registered` picks the op family:
//! true = register_buffers + WRITE_FIXED/READ_FIXED, false = plain WRITE/READ on the
//! same ring (the trial's own base), so the contrast isolates buffer registration.
//!
//! W3 adds ring setup flags, SQPOLL with a CQ spin, registered files, and linked
//! send/recv. See docs/knobs.md.
use hdrhistogram::Histogram;
use io_uring::{opcode, squeue, types, IoUring};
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

const ALLOWED: &[&str] = &[
    "registered", "pin_core", "entries", "nodelay",
    "defer_taskrun", "single_issuer", "coop_taskrun",
    "sqpoll_idle_ms", "sq_thread_cpu", "registered_files", "linked",
];

fn bool_knob(k: &Knobs, name: &str, default: bool) -> Result<bool, String> {
    match k.get(name) {
        None => Ok(default),
        Some(v) => v.as_bool().ok_or_else(|| format!("{name} {v} must be true|false")),
    }
}

fn u32_knob(k: &Knobs, name: &str) -> Result<Option<u32>, String> {
    match k.get(name) {
        None => Ok(None),
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| format!("unsupported value {name}={v}"))?;
            u32::try_from(n).map(Some).map_err(|_| format!("{name} {n} exceeds u32"))
        }
    }
}

fn check_keys(k: &Knobs) -> Result<(), String> {
    for key in k.keys() {
        if !ALLOWED.contains(&key.as_str()) {
            return Err(format!("unsupported setting {key}"));
        }
    }
    Ok(())
}

struct Pair {
    ring: IoUring,
    client: TcpStream,
    server: TcpStream,
    bufs: [Vec<u8>; 2],
    fixed: bool,
    registered_files: bool,
    sqpoll: bool,
    seq: u64,
    enters: u64,
    count_enters: bool,
}

impl Pair {
    fn fd_raw(&self, side: usize) -> i32 {
        if side == 0 { self.client.as_raw_fd() } else { self.server.as_raw_fd() }
    }

    fn build_op(&mut self, write: bool, side: usize, off: usize, len: u32, link: bool) -> Result<squeue::Entry, String> {
        let p = self.bufs[side][off..].as_mut_ptr();
        let idx = u16::try_from(side).map_err(|_| format!("buffer index {side} exceeds u16"))?;
        let e = if self.registered_files {
            let fd = types::Fixed(u32::try_from(side).map_err(|_| format!("file index {side} exceeds u32"))?);
            match (write, self.fixed) {
                (true, true) => opcode::WriteFixed::new(fd, p, len, idx).build(),
                (false, true) => opcode::ReadFixed::new(fd, p, len, idx).build(),
                (true, false) => opcode::Write::new(fd, p, len).build(),
                (false, false) => opcode::Read::new(fd, p, len).build(),
            }
        } else {
            let fd = types::Fd(self.fd_raw(side));
            match (write, self.fixed) {
                (true, true) => opcode::WriteFixed::new(fd, p, len, idx).build(),
                (false, true) => opcode::ReadFixed::new(fd, p, len, idx).build(),
                (true, false) => opcode::Write::new(fd, p, len).build(),
                (false, false) => opcode::Read::new(fd, p, len).build(),
            }
        };
        Ok(if link { e.flags(squeue::Flags::IO_LINK) } else { e })
    }

    fn push_op(&mut self, write: bool, side: usize, off: usize, len: usize, link: bool) -> Result<u64, String> {
        let l = u32::try_from(len).map_err(|_| format!("op length {len} exceeds u32"))?;
        let e = self.build_op(write, side, off, l, link)?;
        self.seq += 1;
        let e = e.user_data(self.seq);
        // SAFETY: the buffer lives in self.bufs (registered at index `side` when fixed) and
        // outlives the op, because we wait for its completion before returning.
        unsafe { self.ring.submission().push(&e).map_err(|_| "submission queue full".to_string())?; }
        Ok(self.seq)
    }

    fn note_enter(&mut self) {
        if self.count_enters { self.enters += 1; }
    }

    fn enter_wait(&mut self, want: usize) -> Result<(), String> {
        loop {
            self.note_enter();
            let r = if want == 0 { self.ring.submit() } else { self.ring.submit_and_wait(want) };
            match r {
                Ok(_) => return Ok(()),
                Err(e) if e.raw_os_error() == Some(libc::EINTR) => {}
                Err(e) => { self.leak_bufs(); return Err(format!("submit: {e}")); }
            }
        }
    }

    /// SQPOLL: wake the kernel thread only when `IORING_SQ_NEED_WAKEUP` is set.
    fn sqpoll_kick(&mut self) -> Result<(), String> {
        if !self.ring.submission().need_wakeup() { return Ok(()); }
        loop {
            self.note_enter();
            match self.ring.submit() {
                Ok(_) => return Ok(()),
                Err(e) if e.raw_os_error() == Some(libc::EINTR) => {}
                Err(e) => { self.leak_bufs(); return Err(format!("submit: {e}")); }
            }
        }
    }

    fn wait_progress(&mut self) -> Result<(), String> {
        if self.sqpoll {
            if self.ring.submission().need_wakeup() { self.sqpoll_kick()?; }
            else { std::hint::spin_loop(); }
            Ok(())
        } else {
            self.enter_wait(1)
        }
    }

    fn finish_cqe(&self, write: bool, r: i32, len: usize) -> Result<usize, String> {
        if r < 0 { return Err(format!("{} {}: {}", if write { "write" } else { "read" }, if self.fixed { "fixed" } else { "plain" }, std::io::Error::from_raw_os_error(-r))); }
        if r == 0 && len > 0 { return Err("peer closed".into()); }
        usize::try_from(r).map_err(|_| format!("negative byte count {r}"))
    }

    /// Submit one op and wait for its completion; returns the byte count.
    fn op(&mut self, write: bool, side: usize, off: usize, len: usize) -> Result<usize, String> {
        let want = self.push_op(write, side, off, len, false)?;
        // From here the op may be in flight: never return while the kernel could still touch the buffers.
        if !self.sqpoll { self.enter_wait(1)?; }
        else { self.sqpoll_kick()?; }
        let c = loop {
            if let Some(c) = self.ring.completion().next() { break c; }
            self.wait_progress()?;
        };
        // Not our completion: our op may still be in flight, as after a failed submit.
        if let Err(e) = check_completion(want, c.user_data()) { self.leak_bufs(); return Err(e); }
        self.finish_cqe(write, c.result(), len)
    }

    /// An op may still be in flight after a failed submit/wait or a stranger's completion, and dropping the ring does not
    /// synchronously cancel it on every supported kernel: leak the buffers instead of freeing them.
    fn leak_bufs(&mut self) { for b in &mut self.bufs { std::mem::forget(std::mem::take(b)); } }

    fn all(&mut self, write: bool, side: usize, size: usize) -> Result<(), String> {
        let mut n = 0; while n < size { n += self.op(write, side, n, size - n)?; } Ok(())
    }

    fn wait_ids(&mut self, want: &[u64]) -> Result<Vec<i32>, String> {
        let mut got = vec![None; want.len()];
        let mut n = 0;
        while n < want.len() {
            // Take the entry out first, so the completion-queue borrow ends before leak_bufs.
            let next = self.ring.completion().next();
            if let Some(c) = next {
                let ud = c.user_data();
                let Some(i) = want.iter().position(|&w| w == ud) else {
                    self.leak_bufs();
                    return Err(format!("io_uring completion of op {ud} while waiting for linked ops"));
                };
                if got[i].is_some() {
                    self.leak_bufs();
                    return Err(format!("duplicate io_uring completion of op {ud}"));
                }
                got[i] = Some(c.result());
                n += 1;
                continue;
            }
            self.wait_progress()?;
        }
        let mut out = Vec::with_capacity(want.len());
        for r in got {
            out.push(r.ok_or_else(|| "linked completion missing".to_string())?);
        }
        Ok(out)
    }

    /// One chain: client write LINK, server read LINK, server write LINK, client read.
    /// One enter (or one SQPOLL kick) submits the chain. Each hop asks for `size` bytes;
    /// a short transfer is an error, because a later linked write would send unread bytes.
    fn round_trip_linked(&mut self, size: usize) -> Result<(), String> {
        let chain = linked_chain();
        let mut ids = [0u64; 4];
        for (i, &(write, side, link)) in chain.iter().enumerate() {
            ids[i] = self.push_op(write, side, 0, size, link)?;
        }
        if self.sqpoll { self.sqpoll_kick()?; } else { self.enter_wait(4)?; }
        let res = self.wait_ids(&ids)?;
        for (i, &(write, _, _)) in chain.iter().enumerate() {
            let n = self.finish_cqe(write, res[i], size)?;
            if n != size { return Err(format!("linked op {i} transferred {n} of {size} bytes")); }
        }
        Ok(())
    }

    fn round_trip(&mut self, size: usize, linked: bool) -> Result<(), String> {
        if linked { self.round_trip_linked(size) }
        else {
            self.all(true, 0, size)?; self.all(false, 1, size)?; self.all(true, 1, size)?; self.all(false, 0, size)
        }
    }
}

/// `(write, side, link)` for the linked echo chain. Shared by the hot path and the unit test.
fn linked_chain() -> [(bool, usize, bool); 4] {
    [(true, 0, true), (false, 1, true), (true, 1, true), (false, 0, false)]
}

/// `flags` lists only what the kernel params expose (`sqpoll`, `single_issuer`).
/// Everything else that was asked for goes under `requested`.
fn setup_flags(ring: &IoUring, coop: bool, defer: bool, sq_cpu: bool, registered_files: bool, linked: bool) -> (Vec<&'static str>, Vec<&'static str>) {
    let p = ring.params();
    let mut flags = Vec::new();
    if p.is_setup_sqpoll() { flags.push("sqpoll"); }
    if p.is_setup_single_issuer() { flags.push("single_issuer"); }
    let mut requested = Vec::new();
    if coop { requested.push("coop_taskrun"); }
    if defer { requested.push("defer_taskrun"); }
    if sq_cpu { requested.push("sq_thread_cpu"); }
    if registered_files { requested.push("registered_files"); }
    if linked { requested.push("linked"); }
    (flags, requested)
}

pub fn run(wl: &str, w: Duration, m: Duration, k: &Knobs) -> Result<Histogram<u64>, String> {
    check_keys(k)?;
    let fixed = k.get("registered").and_then(Value::as_bool).ok_or("uring-fixed needs registered: true|false")?;
    let size = match wl { "echo64" => 64, "echo4k" => 4096, o => return Err(format!("uring-fixed: workload {o} not supported (echo64|echo4k only)")) };
    let entries = match k.get("entries") { None => 8, Some(v) => match v.as_u64() {
        Some(e) if (1..=4096).contains(&e) && e.is_power_of_two() => u32::try_from(e).map_err(|_| format!("entries {v} exceeds u32"))?,
        _ => return Err(format!("entries {v} must be a power of two in 1..=4096")) } };
    let nd = bool_knob(k, "nodelay", true)?;
    let pin = match k.get("pin_core") { None => None, Some(v) => Some(v.as_u64().ok_or(format!("pin_core {v} must be a core number"))?) };
    let defer = bool_knob(k, "defer_taskrun", false)?;
    let single = bool_knob(k, "single_issuer", false)?;
    let coop = bool_knob(k, "coop_taskrun", false)?;
    let registered_files = bool_knob(k, "registered_files", false)?;
    let linked = bool_knob(k, "linked", false)?;
    let sqpoll_idle = u32_knob(k, "sqpoll_idle_ms")?;
    let sq_thread_cpu = u32_knob(k, "sq_thread_cpu")?;
    if sq_thread_cpu.is_some() && sqpoll_idle.is_none() {
        return Err("sq_thread_cpu needs sqpoll_idle_ms".into());
    }
    if sqpoll_idle.is_some() && defer {
        return Err("defer_taskrun cannot be combined with sqpoll_idle_ms".into());
    }
    // The kernel refuses COOP_TASKRUN with SQPOLL on every version (io_uring.c, io_uring_create),
    // so this is a bad setting (exit 2), not a kernel limit (NOT RUN).
    if sqpoll_idle.is_some() && coop {
        return Err("coop_taskrun cannot be combined with sqpoll_idle_ms".into());
    }
    if linked && entries < 4 {
        return Err("linked needs entries of at least 4".into());
    }
    if let Some(c) = pin {
        let id = usize::try_from(c).map_err(|_| format!("pin_core {c} exceeds usize"))?;
        if !core_affinity::set_for_current(core_affinity::CoreId { id }) { return Err(format!("could not pin to core {c}")); }
    }
    let l = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let client = TcpStream::connect(l.local_addr().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let (server, _) = l.accept().map_err(|e| e.to_string())?;
    for s in [&client, &server] { s.set_nodelay(nd).map_err(|e| e.to_string())?; }
    let mut b = IoUring::builder();
    if let Some(idle) = sqpoll_idle { b.setup_sqpoll(idle); }
    if let Some(cpu) = sq_thread_cpu { b.setup_sqpoll_cpu(cpu); }
    if coop { b.setup_coop_taskrun(); }
    if defer { b.setup_single_issuer(); b.setup_defer_taskrun(); }
    else if single { b.setup_single_issuer(); }
    let ring = b.build(entries).map_err(|e| uring_refusal("setup", e))?;
    let sqpoll = ring.params().is_setup_sqpoll();
    let mut p = Pair {
        ring, client, server, bufs: [vec![1u8; size], vec![0u8; size]],
        fixed, registered_files, sqpoll, seq: 0, enters: 0, count_enters: false,
    };
    if registered_files {
        let fds = [p.client.as_raw_fd(), p.server.as_raw_fd()];
        p.ring.submitter().register_files(&fds).map_err(|e| uring_refusal("register_files", e))?;
    }
    if fixed {
        let iov: Vec<libc::iovec> = p.bufs.iter_mut().map(|b| libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: b.len() }).collect();
        // SAFETY: the iovecs point into p.bufs, which are never reallocated and outlive the ring's use of them.
        unsafe { p.ring.submitter().register_buffers(&iov) }.map_err(|e| uring_refusal("register_buffers", e))?;
    }
    let mut h = hist();
    let end = Instant::now() + w;
    while Instant::now() < end { p.round_trip(size, linked)?; }
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    p.count_enters = true;
    p.enters = 0;
    let end = Instant::now() + m;
    let mut seq = 0u8;
    let mut rts = 0u64;
    while Instant::now() < end {
        seq = seq.wrapping_add(1); p.bufs[0].fill(seq);
        let t = Instant::now(); p.round_trip(size, linked)?; let v = t.elapsed().as_nanos() as u64;
        if p.bufs[0][0] != seq || p.bufs[0][size - 1] != seq { return Err("echo payload mismatch".into()); }
        record_ns(&mut h, v);
        rts += 1;
    }
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    let enters_per_rt = if rts == 0 { 0.0 } else { p.enters as f64 / rts as f64 };
    let (flags, requested) = setup_flags(&p.ring, coop, defer, sq_thread_cpu.is_some(), registered_files, linked);
    crate::adapters::record_uring_probe_run(&flags, &requested, sqpoll, Some(enters_per_rt));
    if fixed { let _ = p.ring.submitter().unregister_buffers(); }
    if registered_files { let _ = p.ring.submitter().unregister_files(); }
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// io-uring 0.6.4 `Entry` has no flags getter; its `Debug` prints the SQE flags byte.
    #[cfg(target_os = "linux")]
    fn sqe_flags(e: &squeue::Entry) -> u8 {
        let dbg = format!("{e:?}");
        dbg.split("flags: ")
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or_else(|| panic!("no flags in {dbg}"))
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linked_chain_sets_io_link_on_all_but_the_last_op() {
        let ring = IoUring::new(8).expect("io_uring");
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let client = TcpStream::connect(listener.local_addr().expect("addr")).expect("connect");
        let (server, _) = listener.accept().expect("accept");
        let mut p = Pair {
            ring,
            client,
            server,
            bufs: [vec![1u8; 64], vec![0u8; 64]],
            fixed: false,
            registered_files: false,
            sqpoll: false,
            seq: 0,
            enters: 0,
            count_enters: false,
        };
        let chain = linked_chain();
        assert_eq!(chain.len(), 4);
        for (i, &(write, side, link)) in chain.iter().enumerate() {
            let e = p.build_op(write, side, 0, 64, link).expect("build_op");
            let bits = sqe_flags(&e);
            if i + 1 == chain.len() {
                assert_eq!(
                    bits & squeue::Flags::IO_LINK.bits(),
                    0,
                    "last op must not carry IO_LINK: {e:?}"
                );
            } else {
                assert_ne!(
                    bits & squeue::Flags::IO_LINK.bits(),
                    0,
                    "op {i} must carry IO_LINK: {e:?}"
                );
            }
        }
    }
}
