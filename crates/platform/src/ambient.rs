//! The platform's clock and its source of chance.

use jiff::Timestamp;
use openmind_ports::ambient::{Clock, Entropy, NewIds};

#[derive(Clone, Copy, Debug)]
pub struct WorkerClock;

impl Clock for WorkerClock {
    fn now(&self) -> Timestamp {
        let milliseconds = i64::try_from(worker::Date::now().as_millis()).unwrap_or(i64::MAX);
        Timestamp::from_millisecond(milliseconds).unwrap_or(Timestamp::MAX)
    }
}

/// `crypto.getRandomValues`.
#[derive(Clone, Copy, Debug)]
pub struct WorkerEntropy;

impl Entropy for WorkerEntropy {
    #[expect(
        clippy::expect_used,
        reason = "going on without chance would make keys that can be guessed"
    )]
    fn fill(&self, into: &mut [u8]) {
        getrandom::fill(into).expect("the platform gives random bytes");
    }
}

pub const IDS: NewIds<WorkerClock, WorkerEntropy> = NewIds {
    clock: WorkerClock,
    entropy: WorkerEntropy,
};
