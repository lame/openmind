//! Time, chance and new ids: what a rule may never reach for itself.

use jiff::Timestamp;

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
