//! What people have a right to, and what they used of it.

use std::collections::BTreeMap;
use std::num::NonZeroU16;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Booking, Id, Merchant, Pass, PassUse, Person, Product};
use openmind_core::money::Cents;
use openmind_core::pass::{PassFacts, PassSource, PassState};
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
    pub person: Id<Person>,
    /// Who sold it.
    pub merchant: Id<Merchant>,
    /// By language.
    pub name: BTreeMap<String, String>,
    /// Uses it had at first. `None`: no limit.
    pub granted: Option<u32>,
    /// The system that the studio used before still keeps it, so it pays for nothing here.
    pub followed: bool,
}

/// A pass that begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewPass {
    pub id: Id<Pass>,
    pub person: Id<Person>,
    pub product: Id<Product>,
    pub merchant: Id<Merchant>,
    pub source: PassSource,
    /// What it comes from, such as a line of an order. One source gives one pass.
    pub source_id: Option<String>,
    /// `None`: no limit.
    pub uses: Option<u32>,
    /// What was paid for it, without tax.
    pub value: Cents,
    /// Both missing when it starts with its first use.
    pub from: Option<Date>,
    pub until: Option<Date>,
}

pub trait PassRepo {
    fn add(&self, pass: &NewPass, at: Timestamp) -> Result<(), DbFault>;
    /// It cost less after all, or part of its price went back. Below zero, that came back to us.
    fn lower_value(&self, pass: &Id<Pass>, by: Cents) -> Result<(), DbFault>;
    fn set_state(&self, pass: &Id<Pass>, state: PassState) -> Result<(), DbFault>;
    /// Whether a booking of a session that is not over yet uses it.
    fn is_held(&self, pass: &Id<Pass>, now: Timestamp) -> Result<bool, DbFault>;
    fn freeze(&self, pass: &Id<Pass>, from: Date) -> Result<(), DbFault>;
    /// Ends the freeze that lasts, and says when it began.
    fn unfreeze(&self, pass: &Id<Pass>, until: Date) -> Result<Option<Date>, DbFault>;
    /// Active passes whose last day may be over: the known one, or the one that follows from the
    /// first use. Only of merchants whose passes are ours to end.
    fn may_be_over(
        &self,
        today: Date,
        after: Option<&Id<Pass>>,
        most: u32,
    ) -> Result<Vec<Id<Pass>>, DbFault>;
    /// All but those that were taken back.
    fn of(&self, person: &Id<Person>) -> Result<Vec<NamedPass>, DbFault>;
    /// Those of all of these people that are active or on hold, without what each is good for.
    fn open_of(&self, people: &[Id<Person>]) -> Result<Vec<NamedPass>, DbFault>;
    fn get(&self, pass: &Id<Pass>) -> Result<Option<NamedPass>, DbFault>;
    fn used_by(&self, booking: &Id<Booking>) -> Result<Option<HeldUse>, DbFault>;
    /// Whether the pass was split off a membership whose visits have no limit.
    fn is_split_of_unlimited(&self, pass: &Id<Pass>) -> Result<bool, DbFault>;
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
