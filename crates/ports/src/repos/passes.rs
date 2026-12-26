//! What people have a right to, and what they used of it.

use std::collections::BTreeMap;
use std::num::NonZeroU16;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Booking, Id, Merchant, Pass, PassUse, Person};
use openmind_core::money::Cents;
use openmind_core::pass::PassFacts;
use serde::{Deserialize, Serialize};

use crate::database::DbFault;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UseReason {
    Booking,
    /// The booking no longer needs it.
    Returned,
    Adjustment,
}

/// Uses that a booking has of a pass, and has not given back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldUse {
    /// The one that took it.
    pub id: Id<PassUse>,
    pub pass: Id<Pass>,
    /// Who sold the pass.
    pub merchant: Id<Merchant>,
    pub uses: NonZeroU16,
    /// What it earns. Zero for a membership.
    pub value: Cents,
}

/// A line that is added and never changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UseRow {
    pub id: Id<PassUse>,
    pub pass: Id<Pass>,
    pub booking: Option<Id<Booking>>,
    /// Below zero gives back.
    pub uses: i64,
    pub value: Cents,
    pub reason: UseReason,
    pub by: Option<Id<Person>>,
}

/// A pass with what a person calls it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedPass {
    pub facts: PassFacts,
    /// By language.
    pub name: BTreeMap<String, String>,
    /// Uses it had at first. `None`: no limit.
    pub granted: Option<u32>,
}

pub trait PassRepo {
    /// All but those that were taken back.
    fn of(&self, person: &Id<Person>) -> Result<Vec<NamedPass>, DbFault>;
    fn get(&self, pass: &Id<Pass>) -> Result<Option<NamedPass>, DbFault>;
    fn used_by(&self, booking: &Id<Booking>) -> Result<Option<HeldUse>, DbFault>;
    /// The pass a booking used last, also if it gave the use back.
    fn last_of(&self, booking: &Id<Booking>) -> Result<Option<Id<Pass>>, DbFault>;
    /// `false` if it was noted before.
    fn note_earned(&self, held: &Id<PassUse>, at: Timestamp) -> Result<bool, DbFault>;
    /// `false` if it was not earned.
    fn undo_earned(&self, held: &Id<PassUse>) -> Result<bool, DbFault>;
    fn add_use(&self, line: &UseRow, at: Timestamp) -> Result<(), DbFault>;
    /// Gives it a first and a last day.
    fn set_days(&self, pass: &Id<Pass>, from: Date, until: Date) -> Result<(), DbFault>;
}
