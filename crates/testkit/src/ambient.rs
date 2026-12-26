//! Time and ids a test can predict.

use std::cell::Cell;

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::id_text;
use openmind_ports::ambient::{Clock, Entropy, IdSource};

/// A clock that moves only when it is told to.
#[derive(Debug)]
pub struct SetClock(Cell<Timestamp>);

impl SetClock {
    pub fn at(start: Timestamp) -> Self {
        Self(Cell::new(start))
    }

    pub fn pass(&self, time: SignedDuration) {
        self.0
            .set(self.0.get().saturating_add(time).unwrap_or(Timestamp::MAX));
    }
}

impl Clock for SetClock {
    fn now(&self) -> Timestamp {
        self.0.get()
    }
}

/// Ids that count up: the first is `..._0000...01`.
#[derive(Debug, Default)]
pub struct CountedIds(Cell<u64>);

impl IdSource for CountedIds {
    fn next(&self, prefix: &'static str) -> String {
        self.0.set(self.0.get().saturating_add(1));
        id_text(prefix, self.0.get(), [0; 10])
    }
}

/// A root key for tests: 32 zero bytes in base64url. It is no secret.
pub const EXAMPLE_ROOT: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/// Bytes that differ each time, and are the same in each run of a test.
#[derive(Debug, Default)]
pub struct CountedBytes(Cell<u64>);

impl Entropy for CountedBytes {
    fn fill(&self, into: &mut [u8]) {
        self.0.set(self.0.get().saturating_add(1));
        let count = self.0.get().to_be_bytes();
        for (byte, count) in into.iter_mut().zip(count.iter().cycle()) {
            *byte = *count;
        }
    }
}
