//! Tags that staff put on people.

use jiff::Timestamp;
use openmind_core::id::{Id, Person, Tag};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagRow {
    pub id: Id<Tag>,
    pub name: String,
    pub color: String,
}

pub trait TagRepo {
    /// By name, without the archived ones.
    fn all(&self) -> Result<Vec<TagRow>, DbFault>;
    fn add(&self, tag: &TagRow) -> Result<(), DbFault>;
    fn change(&self, tag: &TagRow) -> Result<(), DbFault>;
    /// Whoever has it no longer does.
    fn archive(&self, tag: &Id<Tag>, at: Timestamp) -> Result<(), DbFault>;

    fn of(&self, person: &Id<Person>) -> Result<Vec<Id<Tag>>, DbFault>;
    /// Nothing changes for someone who has it already.
    fn give(
        &self,
        person: &Id<Person>,
        tag: &Id<Tag>,
        by: &Id<Person>,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    fn take(&self, person: &Id<Person>, tag: &Id<Tag>) -> Result<(), DbFault>;
}
