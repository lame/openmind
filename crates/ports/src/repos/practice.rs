//! What our rules would have answered while another system still runs the studio, next to what that
//! system did.

use jiff::Timestamp;
use openmind_core::business::Business;
use openmind_core::id::{Id, Import, Person, Service, Session};
use openmind_core::import::ImportPart;
use openmind_core::practice::{PracticeAnswer, PracticeQuestion};

use crate::database::DbFault;

/// What a question is known by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PracticeKey {
    pub question: PracticeQuestion,
    /// The part of the import that it is about.
    pub part: ImportPart,
    /// What the other system calls it. A bill has its day with it.
    pub outside_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PracticeRow {
    pub key: PracticeKey,
    pub line: Business,
    pub person: Id<Person>,
    /// What was booked.
    pub service: Option<Id<Service>>,
    pub starts_at: Option<Timestamp>,
    /// When the client did it there.
    pub at: Timestamp,
    /// Both sides. `None`: it was not looked at yet.
    pub answers: Option<Answers>,
    /// Why a person thinks that a difference is fine.
    pub note: Option<String>,
    pub noted_by: Option<Id<Person>>,
}

/// Where a page of differences ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PracticePlace {
    pub at: Timestamp,
    pub key: PracticeKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answers {
    pub theirs: PracticeAnswer,
    pub ours: PracticeAnswer,
    pub differs: bool,
}

/// How one line of business does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PracticeSum {
    pub line: Business,
    pub asked: u32,
    pub differ: u32,
    /// Those of them that nobody has explained.
    pub open: u32,
    pub first_at: Timestamp,
    /// When the last one that nobody has explained was.
    pub last_open_at: Option<Timestamp>,
}

pub trait PracticeRepo {
    /// Puts a question, or puts it anew. A note stays if both answers do.
    fn put(&self, import: &Id<Import>, row: &PracticeRow) -> Result<(), DbFault>;
    /// The next bookings that were not looked at yet, in the order in which they were made.
    fn to_answer(&self, import: &Id<Import>, most: u32) -> Result<Vec<PracticeRow>, DbFault>;
    fn answer(
        &self,
        import: &Id<Import>,
        key: &PracticeKey,
        answers: &Answers,
    ) -> Result<(), DbFault>;
    /// It is not there any more, so it can't be answered.
    fn withdraw(&self, import: &Id<Import>, key: &PracticeKey) -> Result<(), DbFault>;
    /// Takes this booking and those made after it out of the class and out of the days of the
    /// client, so that all is as it was when it was made. Only for work that is set aside.
    fn step_back(
        &self,
        import: &Id<Import>,
        row: &PracticeRow,
        session: &Id<Session>,
    ) -> Result<(), DbFault>;
    /// How many gave up a place in the same class after this was done. By now their places are gone,
    /// but at that moment they had them.
    fn given_up_later(&self, import: &Id<Import>, row: &PracticeRow) -> Result<u32, DbFault>;
    /// The differences, the newest first, before this one.
    fn differences(
        &self,
        import: &Id<Import>,
        before: Option<&PracticePlace>,
        most: u32,
    ) -> Result<Vec<PracticeRow>, DbFault>;
    fn sums(&self, import: &Id<Import>) -> Result<Vec<PracticeSum>, DbFault>;
    /// `false`: there is no such difference.
    fn explain(
        &self,
        import: &Id<Import>,
        key: &PracticeKey,
        note: Option<&str>,
        by: (&Id<Person>, Timestamp),
    ) -> Result<bool, DbFault>;
    /// Notes that rows of this part were read in this round, from a file that came then.
    fn note_reading(
        &self,
        import: &Id<Import>,
        part: ImportPart,
        read: (u32, Timestamp),
    ) -> Result<(), DbFault>;
    /// When the file of the reading before the last came. `None`: there was none.
    fn read_before(
        &self,
        import: &Id<Import>,
        part: ImportPart,
    ) -> Result<Option<Timestamp>, DbFault>;
    /// When this part was last read. While a round is still read, that is the round before.
    fn last_read(
        &self,
        import: &Id<Import>,
        part: ImportPart,
    ) -> Result<Option<Timestamp>, DbFault>;
    /// How many bookings and cancels had both answers, and how many went differently here.
    fn of_bookings(&self, import: &Id<Import>) -> Result<(u32, u32), DbFault>;
    /// Deletes some of it. Whether there was any.
    fn forget(&self, import: &Id<Import>, most: u32) -> Result<bool, DbFault>;
}
