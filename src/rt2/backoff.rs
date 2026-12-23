//! How long to wait before the next try.

use std::time::Duration;

/// Waits that double up to a limit, each with a random part so that many clients do not come back at the same time.
#[derive(Clone, Debug)]
pub struct Backoff {
    first: Duration,
    max: Duration,
    tries: u32,
    random: u64,
}

impl Backoff {
    /// The first wait is about `first`, no wait is longer than `max`.
    pub fn new(first: Duration, max: Duration) -> Self {
        let mut seed = [0; 8];
        // Jitter needs no secret. Without random bytes the clock and an address still differ between processes.
        if super::tls::random(&mut seed).is_err() {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos());
            seed = u64::try_from(t & u128::from(u64::MAX)).expect("masked").to_ne_bytes();
        }
        Backoff { first: first.min(max), max, tries: 0, random: u64::from_ne_bytes(seed) | 1 }
    }

    /// The next wait: half of the current step for sure, the other half times a random number.
    pub fn next_wait(&mut self) -> Duration {
        let step = self.first.saturating_mul(1u32.checked_shl(self.tries).unwrap_or(u32::MAX)).min(self.max);
        self.tries = self.tries.saturating_add(1);
        // xorshift64
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        let share = u32::try_from(self.random >> 32).expect("32 bits");
        step / 2 + (step / 2).mul_f64(f64::from(share) / f64::from(u32::MAX))
    }

    /// Things work again: the next wait is about `first`.
    pub fn reset(&mut self) {
        self.tries = 0;
    }

    /// Waits given since the last reset.
    pub fn tries(&self) -> u32 {
        self.tries
    }
}
