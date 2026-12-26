//! Levels of clients, and who has one by hand.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{ClientLevel, Id, Person, PersonLevel};
use openmind_core::level::HeldLevel;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelRow {
    pub id: Id<ClientLevel>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenLevel {
    pub id: Id<PersonLevel>,
    pub person: Id<Person>,
    pub level: Id<ClientLevel>,
    pub last_day: Option<Date>,
    pub given_by: Id<Person>,
}

/// A level that staff gave, with what ends it.
pub type HandGiven = (Id<PersonLevel>, HeldLevel);

pub trait LevelRepo {
    /// The lowest first, without the archived ones.
    fn all(&self) -> Result<Vec<LevelRow>, DbFault>;
    /// It becomes the highest.
    fn add(&self, level: &LevelRow, at: Timestamp) -> Result<(), DbFault>;
    fn rename(&self, level: &LevelRow) -> Result<(), DbFault>;
    /// The lowest first.
    fn put_in_order(&self, levels: &[Id<ClientLevel>]) -> Result<(), DbFault>;
    /// Whoever has it no longer does.
    fn archive(&self, level: &Id<ClientLevel>, at: Timestamp) -> Result<(), DbFault>;

    /// Those that nobody has ended. The last day of some may be over.
    fn held_by(&self, person: &Id<Person>) -> Result<Vec<HandGiven>, DbFault>;
    /// Takes the place of the same level given before.
    fn give(&self, given: &GivenLevel, at: Timestamp) -> Result<(), DbFault>;
    /// Whose it was. `None` if there is none to end.
    fn end(&self, id: &Id<PersonLevel>, at: Timestamp) -> Result<Option<Id<Person>>, DbFault>;
}
