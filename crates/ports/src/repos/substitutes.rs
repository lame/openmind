//! Classes that need someone else to give them.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::id::{Id, Person, Service, Session, Studio, Substitution};
use openmind_core::substitute::SubstituteState;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubstitutionRow {
    pub id: Id<Substitution>,
    pub session: Id<Session>,
    /// Who cannot give it. `None` if nobody was planned.
    pub instructor: Option<Id<Person>>,
    pub asked_by: Id<Person>,
    /// Who said yes.
    pub taken_by: Option<Id<Person>>,
    pub state: SubstituteState,
    pub note: String,
    /// The time that people were asked for.
    pub starts_at: Timestamp,
    /// When managers hear that nobody has said yes.
    pub warn_at: Timestamp,
    pub warned_at: Option<Timestamp>,
    pub asked_at: Timestamp,
    pub settled_at: Option<Timestamp>,
    /// Goes up when people are asked again, and when the state changes.
    pub version: u32,
}

/// Who can give what, for the services where someone wrote it down.
pub type Teachers = BTreeMap<Id<Service>, Vec<Id<Person>>>;

pub trait SubstituteRepo {
    fn substitution(&self, id: &Id<Substitution>) -> Result<Option<SubstitutionRow>, DbFault>;
    /// The one for a class that is not settled. There is never more than one.
    fn live_substitution(&self, session: &Id<Session>) -> Result<Option<SubstitutionRow>, DbFault>;
    /// Those of a studio that are not settled, by time.
    fn live_substitutions(&self, studio: &Id<Studio>) -> Result<Vec<SubstitutionRow>, DbFault>;
    /// Adds it, or replaces all but the class and who asked. Its version is the one it gets.
    fn keep_substitution(&self, row: &SubstitutionRow) -> Result<(), DbFault>;

    fn noes(&self, id: &Id<Substitution>) -> Result<Vec<Id<Person>>, DbFault>;
    fn add_no(
        &self,
        id: &Id<Substitution>,
        person: &Id<Person>,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// People are asked for another time, so what they said no longer counts.
    fn forget_noes(&self, id: &Id<Substitution>) -> Result<(), DbFault>;

    /// Those that nobody has taken and of which the managers have yet to hear, and those whose class
    /// has begun.
    fn due_substitutions(&self, now: Timestamp, most: u32)
    -> Result<Vec<SubstitutionRow>, DbFault>;
    /// When the next of them is due.
    fn next_substitution(&self) -> Result<Option<Timestamp>, DbFault>;

    /// Who can give what, where someone wrote it down.
    fn teachers(&self) -> Result<Teachers, DbFault>;
    fn set_teachers(&self, service: &Id<Service>, people: &[Id<Person>]) -> Result<(), DbFault>;
}
