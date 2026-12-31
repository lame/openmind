//! Which emails about the board someone wants.

use openmind_core::id::{Id, Person};

use crate::database::DbFault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoardEmails {
    /// About their own tasks and hours.
    pub own: bool,
    /// About those of everyone, for who leads.
    pub team: bool,
}

pub trait BoardEmailRepo {
    /// All of them, for who never chose.
    fn of(&self, person: &Id<Person>) -> Result<BoardEmails, DbFault>;
    fn set(&self, person: &Id<Person>, wants: BoardEmails) -> Result<(), DbFault>;
}
