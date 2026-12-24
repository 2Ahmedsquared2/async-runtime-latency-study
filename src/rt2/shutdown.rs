//! One stop signal for the whole program.
//!
//! Every long-running task waits for it next to its work and then ends in its own way, for example by closing its
//! connection. The main future waits for the tasks' handles, with a time limit, and returns; what still runs then is
//! dropped with the runtime.

use std::future::Future;
use std::io::Read;
use std::os::fd::{FromRawFd, IntoRawFd};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

#[derive(Default)]
struct State {
    set: AtomicBool,
    next: AtomicU64,
    waiting: Mutex<Vec<(u64, Waker)>>,
}

impl State {
    fn waiting(&self) -> MutexGuard<'_, Vec<(u64, Waker)>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Where the signal handler writes. A handler may do almost nothing itself, so a thread reads the other end.
static SIGNAL_PIPE: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_signal(sig: libc::c_int) {
    let byte = sig.to_le_bytes()[0];
    // SAFETY: `write` may be called in a handler. `errno` belongs to the code that was interrupted, so it is put back.
    unsafe {
        let errno = errno();
        let saved = *errno;
        libc::write(SIGNAL_PIPE.load(Ordering::Acquire), std::ptr::from_ref(&byte).cast(), 1);
        *errno = saved;
    }
}

#[cfg(target_os = "linux")]
use libc::__errno_location as errno;
#[cfg(not(target_os = "linux"))]
use libc::__error as errno;

/// Clones share one signal. It can be given from any thread, once, and stays given.
#[derive(Clone, Default)]
pub struct Shutdown(Arc<State>);

impl Shutdown {
    pub fn new() -> Self {
        Self::default()
    }

    /// Give the signal when the process gets SIGINT (Ctrl-C) or SIGTERM. A second one ends the process at once.
    /// Works once per process; a second call is an error. It starts a thread that sleeps until a signal comes. Call it
    /// before a runtime with `pin_core` is made, or that thread is bound to the same core.
    pub fn on_signals() -> std::io::Result<Self> {
        let (mut read, write) = std::io::pipe()?;
        let fd = write.into_raw_fd();
        if SIGNAL_PIPE.compare_exchange(-1, fd, Ordering::AcqRel, Ordering::Relaxed).is_err() {
            // SAFETY: `fd` came from `into_raw_fd` above and nobody else has it.
            drop(unsafe { std::io::PipeWriter::from_raw_fd(fd) });
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "rt2: on_signals was called before"));
        }
        let stop = Self::new();
        let to = stop.clone();
        std::thread::Builder::new().name("rt2-signals".into()).spawn(move || {
            let mut sig = [0];
            if read.read_exact(&mut sig).is_ok() {
                to.trigger();
                // The writing end is never closed.
                let _ = read.read_exact(&mut sig);
                std::process::exit(128 + i32::from(sig[0]));
            }
        })?;
        for sig in [libc::SIGINT, libc::SIGTERM] {
            // SAFETY: sigaction is a C struct for which zero is valid: no flags, an empty mask.
            let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
            action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
            action.sa_flags = libc::SA_RESTART;
            // SAFETY: `action` is live and its handler makes only calls that are allowed in one.
            if unsafe { libc::sigaction(sig, &action, std::ptr::null_mut()) } != 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(stop)
    }

    pub fn trigger(&self) {
        // Under the lock, so that a waiter either sees the flag or is in the list.
        let woken = {
            let mut waiting = self.0.waiting();
            self.0.set.store(true, Ordering::Release);
            std::mem::take(&mut *waiting)
        };
        for (_, w) in woken {
            w.wake();
        }
    }

    pub fn is_triggered(&self) -> bool {
        self.0.set.load(Ordering::Acquire)
    }

    /// Ready once the signal was given. Keep one and lend it to [`select`](super::select) again and again: only its
    /// first poll as a task takes a lock.
    pub fn wait(&self) -> Wait {
        Wait { state: self.0.clone(), id: self.0.next.fetch_add(1, Ordering::Relaxed), waker: None }
    }
}

/// See [`Shutdown::wait`].
pub struct Wait {
    state: Arc<State>,
    id: u64,
    waker: Option<Waker>,
}

impl Future for Wait {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.state.set.load(Ordering::Acquire) {
            return Poll::Ready(());
        }
        if self.waker.as_ref().is_some_and(|w| w.will_wake(cx.waker())) {
            return Poll::Pending;
        }
        // Clone and drop wakers outside the lock: they can run any code.
        let (listed, kept) = (cx.waker().clone(), cx.waker().clone());
        let old = {
            let mut waiting = self.state.waiting();
            if self.state.set.load(Ordering::Acquire) {
                return Poll::Ready(());
            }
            if let Some(w) = waiting.iter_mut().find(|w| w.0 == self.id) {
                Some(std::mem::replace(&mut w.1, listed))
            } else {
                waiting.push((self.id, listed));
                None
            }
        };
        drop((old, self.waker.replace(kept)));
        Poll::Pending
    }
}

impl Drop for Wait {
    fn drop(&mut self) {
        if self.waker.is_some() {
            let gone = {
                let mut waiting = self.state.waiting();
                waiting.iter().position(|w| w.0 == self.id).map(|i| waiting.swap_remove(i))
            };
            drop(gone);
        }
    }
}
