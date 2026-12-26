//! Time, chance and new ids: what a rule may never reach for itself.

use jiff::Timestamp;
use openmind_core::id::id_text;

pub trait Clock {
    fn now(&self) -> Timestamp;
}

pub trait Entropy {
    /// Fills the bytes with random ones that nobody can guess.
    fn fill(&self, into: &mut [u8]);
}

pub trait IdSource {
    /// The text of a new id, such as `per_01...`. Ids sort by the time they were made.
    fn next(&self, prefix: &'static str) -> String;
}

/// New ids from a clock and chance.
#[derive(Clone, Copy, Debug)]
pub struct NewIds<C, E> {
    pub clock: C,
    pub entropy: E,
}

impl<C: Clock, E: Entropy> IdSource for NewIds<C, E> {
    fn next(&self, prefix: &'static str) -> String {
        let mut random = [0; 10];
        self.entropy.fill(&mut random);
        let now = u64::try_from(self.clock.now().as_millisecond()).unwrap_or_default();
        id_text(prefix, now, random)
    }
}
