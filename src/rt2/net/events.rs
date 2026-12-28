//! The buffer that one `epoll_wait` fills.
//!
//! It is not cleared before a look. The kernel only writes to it, and [`wait`] hands out the events the kernel wrote
//! and nothing behind them, so no byte is read that was not written first.

use std::io;
use std::mem::MaybeUninit;
use std::os::fd::RawFd;

/// Most events one look takes. More that are ready stay with the kernel for the next look.
pub(super) const MAX: usize = 64;

pub(super) type Buf = [MaybeUninit<libc::epoll_event>; MAX];

/// A buffer for [`wait`]. Costs nothing: no byte of it is written here.
#[inline]
pub(super) fn buf() -> Buf {
    [MaybeUninit::uninit(); MAX]
}

/// One `epoll_wait(2)` on `ep`. Returns the events the kernel put into `buf`, which may be none. The rest of `buf`
/// is left as it was. A wait that a signal ended is the error `Interrupted`.
#[inline]
pub(super) fn wait(ep: RawFd, buf: &mut Buf, timeout_ms: i32) -> io::Result<&[libc::epoll_event]> {
    let room = libc::c_int::try_from(MAX).expect("MAX fits in a C int");
    // SAFETY: `buf` is exclusively borrowed and has room for `MAX` events, which is the count the kernel is given, so
    // it writes inside `buf` only. The kernel never reads the buffer, so it does not have to be initialised. A
    // `MaybeUninit<epoll_event>` has the size and alignment of an `epoll_event`, so the pointer cast is the buffer
    // the kernel expects.
    let n = unsafe { libc::epoll_wait(ep, buf.as_mut_ptr().cast::<libc::epoll_event>(), room, timeout_ms) };
    if n < 0 {
        return Err(io::Error::last_os_error());
    }
    // epoll_wait(2): the return value is the number of events placed in the buffer, at most the count it was given.
    // The `min` keeps the slice inside `buf` even if a kernel or a shim broke that promise.
    let n = usize::try_from(n).expect("not negative").min(MAX);
    // SAFETY: the kernel wrote both fields of each of the first `n` events, so they are initialised (padding between
    // the fields, where a target has it, is not part of the value). `n <= MAX`, so the slice lies inside `buf`. It
    // is aligned, because `buf` is an array of `MaybeUninit<epoll_event>`. Its lifetime is the exclusive borrow of
    // `buf`, so nothing can write to these events while the slice is alive.
    Ok(unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<libc::epoll_event>(), n) })
}

#[cfg(test)]
mod tests {
    use super::{buf, wait, Buf, MAX};
    use std::mem::MaybeUninit;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

    const MARK: libc::epoll_event = libc::epoll_event { events: 0xdead_beef, u64: 0x0123_4567_89ab_cdef };

    fn marked() -> Buf {
        [MaybeUninit::new(MARK); MAX]
    }

    /// The events of `b` from `from` on.
    ///
    /// # Safety
    /// `b` must come from `marked`. In a buffer from `buf` the events behind the ready ones are not initialised.
    unsafe fn rest(b: &Buf, from: usize) -> Vec<(u32, u64)> {
        // SAFETY: `marked` initialised all `MAX` events, and `wait` only ever writes whole events over them.
        b[from..].iter().map(|e| unsafe { e.assume_init() }).map(|e| ({ e.events }, { e.u64 })).collect()
    }

    fn eventfd() -> OwnedFd {
        // SAFETY: a plain syscall; the result is checked before it is owned.
        let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
        assert!(fd >= 0, "eventfd: {}", std::io::Error::last_os_error());
        // SAFETY: a new descriptor that nothing else owns.
        unsafe { OwnedFd::from_raw_fd(fd) }
    }

    fn fire(fd: &OwnedFd) {
        let one = 1u64;
        // SAFETY: writes 8 bytes from a live `u64` into a live eventfd.
        let r = unsafe { libc::write(fd.as_raw_fd(), std::ptr::from_ref(&one).cast(), 8) };
        assert_eq!(r, 8, "eventfd write: {}", std::io::Error::last_os_error());
    }

    #[test]
    fn nothing_ready_gives_no_events_and_writes_nothing() {
        let ep = crate::rt2::net::epoll_create().unwrap();
        let fd = eventfd();
        crate::rt2::net::epoll_add(ep.as_raw_fd(), fd.as_raw_fd(), libc::EPOLLIN, 7).unwrap();
        let mut b = marked();
        assert!(wait(ep.as_raw_fd(), &mut b, 0).unwrap().is_empty());
        // SAFETY: `b` comes from `marked`.
        let left = unsafe { rest(&b, 0) };
        assert_eq!(left, vec![({ MARK.events }, { MARK.u64 }); MAX]);
    }

    #[test]
    fn hands_out_what_the_kernel_wrote_and_leaves_the_rest() {
        let ep = crate::rt2::net::epoll_create().unwrap();
        let fds: Vec<OwnedFd> = (0..3).map(|_| eventfd()).collect();
        for (token, fd) in (10u64..).zip(&fds) {
            crate::rt2::net::epoll_add(ep.as_raw_fd(), fd.as_raw_fd(), libc::EPOLLIN, token).unwrap();
        }
        fire(&fds[0]);
        fire(&fds[2]);
        let mut b = marked();
        let got = wait(ep.as_raw_fd(), &mut b, 0).unwrap();
        let mut tokens: Vec<u64> = got.iter().map(|e| e.u64).collect();
        tokens.sort_unstable();
        assert_eq!(tokens, [10, 12]);
        assert!(got.iter().all(|e| e.events & libc::EPOLLIN.cast_unsigned() != 0));
        // SAFETY: `b` comes from `marked`.
        let left = unsafe { rest(&b, 2) };
        assert_eq!(left, vec![({ MARK.events }, { MARK.u64 }); MAX - 2]);
    }

    /// The buffer the runtime uses, which nothing has written: the events that come back must be readable. Under Miri
    /// a read of a byte the kernel did not write fails this test.
    #[test]
    fn a_fresh_buffer_gives_whole_events() {
        let ep = crate::rt2::net::epoll_create().unwrap();
        let fds: Vec<OwnedFd> = (0..MAX + 6).map(|_| eventfd()).collect();
        for (token, fd) in (0u64..).zip(&fds) {
            crate::rt2::net::epoll_add(ep.as_raw_fd(), fd.as_raw_fd(), libc::EPOLLIN, token).unwrap();
            fire(fd);
        }
        let mut b = buf();
        let got = wait(ep.as_raw_fd(), &mut b, 0).unwrap();
        // More are ready than fit: the slice is full and no longer.
        assert_eq!(got.len(), MAX);
        let mut tokens: Vec<u64> = got.iter().map(|e| e.u64).collect();
        tokens.sort_unstable();
        tokens.dedup();
        assert_eq!(tokens.len(), MAX);
        assert!(tokens.iter().all(|&t| t < 70));
        assert!(got.iter().all(|e| e.events & libc::EPOLLIN.cast_unsigned() != 0));
    }

    #[test]
    fn a_bad_descriptor_is_an_error() {
        let mut b = buf();
        let e = wait(-1, &mut b, 0).unwrap_err();
        // Miri has the error too, but as EINVAL.
        assert_eq!(e.raw_os_error(), Some(if cfg!(miri) { libc::EINVAL } else { libc::EBADF }));
    }

    /// Only a signal is let through. A runtime whose epoll descriptor is broken would otherwise look again and again, and say nothing.
    #[test]
    #[should_panic(expected = "rt2: epoll_wait: ")]
    fn any_other_error_stops_the_runtime() {
        // An eventfd is no epoll descriptor.
        crate::rt2::net::Io::new(0, 0, false, Some(eventfd())).epoll_wait(0);
    }

    /// A parked runtime that gets a signal: the wait ends with nothing seen, and the next look works as always.
    #[test]
    #[cfg_attr(miri, ignore)] // Miri has no signals
    fn a_signal_ends_the_wait_with_nothing_seen() {
        use crate::rt2::net::{epoll_add, epoll_create, Io, TOKEN_WAKE};
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        static SIGNALS: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn on_signal(_: libc::c_int) {
            SIGNALS.fetch_add(1, Ordering::Relaxed);
        }

        // SAFETY: zero is a valid sigaction: no flags, an empty mask.
        let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
        action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        // SAFETY: the handler only adds to an atomic. No other test of this program uses SIGUSR2.
        assert_eq!(unsafe { libc::sigaction(libc::SIGUSR2, &action, std::ptr::null_mut()) }, 0);

        let ep = epoll_create().unwrap();
        let fd = eventfd();
        epoll_add(ep.as_raw_fd(), fd.as_raw_fd(), libc::EPOLLIN, TOKEN_WAKE).unwrap();
        let io = Io::new(0, 0, false, Some(ep));
        // SAFETY: no conditions.
        let waiting = unsafe { libc::pthread_self() };
        let done = AtomicBool::new(false);
        std::thread::scope(|s| {
            // Again and again, because the first signal may come before the wait has begun.
            s.spawn(|| {
                let since = std::time::Instant::now();
                while !done.load(Ordering::Relaxed) {
                    if since.elapsed() > std::time::Duration::from_secs(10) {
                        // The signals do not end it. This does, and then `woke` fails the test.
                        return fire(&fd);
                    }
                    // SAFETY: `waiting` is the thread that runs this scope, so it is alive.
                    assert_eq!(unsafe { libc::pthread_kill(waiting, libc::SIGUSR2) }, 0);
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            });
            // Nothing is ready and the call has no time limit, so in the first 10 s only a signal can end this.
            let seen = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| io.epoll_wait(-1)));
            done.store(true, Ordering::Relaxed);
            let seen = seen.expect("a signal is no error");
            assert!(!seen.woke && !seen.timer);
        });
        assert!(SIGNALS.load(Ordering::Relaxed) > 0);
        fire(&fd);
        let seen = io.epoll_wait(0);
        assert!(seen.woke && !seen.timer);
    }
}
