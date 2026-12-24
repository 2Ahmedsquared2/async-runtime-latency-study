//! How long to wait before the next try.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::Duration;

/// Waits that double up to a limit, each with a random part so that many clients do not come back at the same time.
/// A clone starts where the original is and has random numbers of its own.
#[derive(Debug)]
pub struct Backoff {
    first: Duration,
    max: Duration,
    /// What the next wait is about.
    step: Duration,
    tries: u32,
    random: u64,
}

/// Jitter needs no secret. The keys of a `RandomState` are random and no two have the same.
fn seed() -> u64 {
    RandomState::new().build_hasher().finish() | 1
}

impl Clone for Backoff {
    fn clone(&self) -> Self {
        Backoff { random: seed(), ..*self }
    }
}

impl Backoff {
    /// The first wait is about `first`, no wait is longer than `max`. A `first` of zero never waits.
    pub fn new(first: Duration, max: Duration) -> Self {
        let first = first.min(max);
        Backoff { first, max, step: first, tries: 0, random: seed() }
    }

    /// The next wait: half of the current step for sure, the other half times a random number.
    pub fn next_wait(&mut self) -> Duration {
        let step = self.step;
        self.step = step.saturating_mul(2).min(self.max);
        self.tries = self.tries.saturating_add(1);
        // xorshift64
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        let share = u32::try_from(self.random >> 32).expect("32 bits");
        let half = step / 2;
        // The product is rounded, and by seconds when `half` is huge: hence the two limits.
        half.saturating_add(half.mul_f64(f64::from(share) / f64::from(u32::MAX))).min(step)
    }

    /// Things work again: the next wait is about `first`.
    pub fn reset(&mut self) {
        self.step = self.first;
        self.tries = 0;
    }

    /// Waits given since the last reset.
    pub fn tries(&self) -> u32 {
        self.tries
    }
}
