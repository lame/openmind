//! Two records of one person become one.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::joining::{Alike, Obstacle};

use super::directory::DirectoryLine;
use crate::database::DbFault;

/// What a record holds, in numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holdings {
    pub since: Timestamp,
    pub signs_in: bool,
    pub coming: u32,
    pub visits: u32,
    pub passes: u32,
    pub memberships: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoubleRow {
    pub one: DirectoryLine,
    pub two: DirectoryLine,
    pub alike: Alike,
}

pub trait JoiningRepo {
    fn holdings(&self, person: &Id<Person>, now: Timestamp) -> Result<Holdings, DbFault>;
    /// What stands in the way of moving all that `other` has to `keep`.
    fn obstacles(&self, keep: &Id<Person>, other: &Id<Person>) -> Result<Vec<Obstacle>, DbFault>;
    /// Moves it. Only without obstacles.
    fn join(&self, keep: &Id<Person>, other: &Id<Person>, now: Timestamp) -> Result<(), DbFault>;
    /// Whose record this is by now: their own, or the one that it went into.
    fn now_of(&self, person: &Id<Person>) -> Result<Id<Person>, DbFault>;
    /// Their own id, and those of the records that went into theirs.
    fn all_of(&self, person: &Id<Person>) -> Result<Vec<Id<Person>>, DbFault>;
    /// Pairs of those who still come, without those that were said to be different people.
    fn doubles(&self, alike: Alike, most: u32) -> Result<Vec<DoubleRow>, DbFault>;
    fn keep_apart(
        &self,
        pair: (&Id<Person>, &Id<Person>),
        by: &Id<Person>,
        now: Timestamp,
    ) -> Result<(), DbFault>;
}
