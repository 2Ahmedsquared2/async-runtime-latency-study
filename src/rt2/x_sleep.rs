//! Scratch: other ways for a parked runtime to sleep, and a wake without the registry's counter. Chosen by environment.
//! `X_RT2_SLEEP=futex`: sleep on the `parked` word when no socket is open and no deadline is set, else as before.
//! `X_RT2_SLEEP=read`: sleep in a blocking `read` of an eventfd of its own, under the same condition: the eventfd without epoll.
//! `X_RT2_NOREG=1`: a remote wake does not raise the registry's in-flight count (unsound in general; the wake test outlives it).
use std::os::fd::{AsRawFd, OwnedFd};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub(crate) const AWAKE: u32 = 0;
pub(crate) const EPOLL: u32 = 1;
pub(crate) const FUTEX: u32 = 2;
pub(crate) const READ: u32 = 3;

pub(crate) static NOREG: AtomicBool = AtomicBool::new(false);

pub(crate) fn chosen() -> u32 {
    NOREG.store(std::env::var_os("X_RT2_NOREG").is_some(), Ordering::Relaxed);
    match std::env::var("X_RT2_SLEEP").as_deref() {
        Ok("futex") => FUTEX,
        Ok("read") => READ,
        Ok(other) => panic!("X_RT2_SLEEP: {other}"),
        Err(_) => EPOLL,
    }
}

/// Sleep unless `word` is no longer `FUTEX`. May return early; the caller's loop looks again.
pub(crate) fn futex_wait(word: &AtomicU32) {
    // SAFETY: `word` is a live, aligned u32; no timeout.
    unsafe {
        libc::syscall(
            libc::SYS_futex,
            word.as_ptr(),
            libc::FUTEX_WAIT | libc::FUTEX_PRIVATE_FLAG,
            FUTEX,
            ptr::null::<libc::timespec>(),
        )
    };
}

pub(crate) fn futex_wake(word: &AtomicU32) {
    // SAFETY: `word` is a live, aligned u32.
    unsafe {
        libc::syscall(
            libc::SYS_futex,
            word.as_ptr(),
            libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG,
            1,
        )
    };
}

pub(crate) fn read(efd: &OwnedFd) {
    let mut v = 0u64;
    // SAFETY: reads 8 bytes into a live `u64`.
    unsafe { libc::read(efd.as_raw_fd(), ptr::from_mut(&mut v).cast(), 8) };
}

pub(crate) fn write(efd: &OwnedFd) {
    let one = 1u64;
    // SAFETY: writes 8 bytes from a live `u64`.
    let n = unsafe { libc::write(efd.as_raw_fd(), ptr::from_ref(&one).cast(), 8) };
    assert_eq!(n, 8, "eventfd write");
}
