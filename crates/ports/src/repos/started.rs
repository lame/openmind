//! Long forms that someone began and has not finished.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::started::{Answers, Procedure};

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, PartialEq, Eq)]
pub struct StartedRow {
    pub procedure: Procedure,
    pub about: String,
    pub step: u32,
    pub answers: Answers,
    pub version: u32,
    pub kept_at: Timestamp,
}

/// What people type into a form never prints.
impl std::fmt::Debug for StartedRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("StartedRow").field(&self.procedure).finish()
    }
}

pub trait StartedRepo {
    /// The one that was worked on last comes first.
    fn of(&self, person: &Id<Person>) -> Result<Vec<StartedRow>, DbFault>;
    /// `version` is the one that was read, or 0 where nothing was there. The row then has the next one.
    fn keep(&self, person: &Id<Person>, row: &StartedRow) -> Result<Saved, DbFault>;
    /// Only if nobody went on with it since this version.
    fn drop_one(
        &self,
        person: &Id<Person>,
        procedure: Procedure,
        about: &str,
        version: u32,
    ) -> Result<Saved, DbFault>;
    /// Those that nobody went on with since.
    fn forget_started(&self, before: Timestamp) -> Result<(), DbFault>;
}
