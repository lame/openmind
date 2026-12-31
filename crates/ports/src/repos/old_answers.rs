//! What the website's server said that the old system answered, kept for each import.

use std::fmt;

use jiff::Timestamp;
use openmind_core::id::{Id, Import, Person, Service};
use openmind_core::import::answers::{SaidKind, SaidSide, Tally};

use crate::database::DbFault;

/// The key with which the server of a website sends answers. The key itself is kept nowhere.
#[derive(Clone, PartialEq, Eq)]
pub struct AnswerKeyRow {
    pub key_hash: String,
    pub made_at: Timestamp,
    pub made_by: Id<Person>,
    /// When the last answer came.
    pub last_at: Option<Timestamp>,
    pub skipped: u32,
    pub unknown: u32,
}

impl fmt::Debug for AnswerKeyRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnswerKeyRow")
            .field("made_at", &self.made_at)
            .field("last_at", &self.last_at)
            .finish_non_exhaustive()
    }
}

/// One compared answer: what both sides said about a class or a client.
#[derive(Clone, PartialEq, Eq)]
pub struct AnswerRow {
    pub about: SaidKind,
    /// The class or client as the old system calls it.
    pub outside_id: String,
    /// What the class was and when it starts. Kept, because a class that is over goes here too.
    /// `None` for a client.
    pub class: Option<(Id<Service>, Timestamp)>,
    /// When the old system answered.
    pub at: Timestamp,
    pub theirs: SaidSide,
    pub ours: SaidSide,
    pub differs: bool,
    /// Since when it differs without a break.
    pub differs_since: Option<Timestamp>,
}

impl fmt::Debug for AnswerRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnswerRow")
            .field("about", &self.about)
            .field("at", &self.at)
            .field("differs", &self.differs)
            .finish_non_exhaustive()
    }
}

/// How many of classes and clients were compared, and how many differ now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnswerSums {
    pub places: Tally,
    pub clients: Tally,
}

pub trait OldAnswerRepo {
    /// Keeps this key in place of an earlier one, and starts counting anew.
    fn keep_key(&self, import: &Id<Import>, key: &AnswerKeyRow) -> Result<(), DbFault>;
    fn key(&self, import: &Id<Import>) -> Result<Option<AnswerKeyRow>, DbFault>;
    fn end_key(&self, import: &Id<Import>) -> Result<(), DbFault>;
    /// Notes when an answer came, and how many of it were skipped or unknown.
    fn touched(
        &self,
        import: &Id<Import>,
        now: Timestamp,
        counted: (u32, u32),
    ) -> Result<(), DbFault>;
    /// Keeps a compared answer, if it is newer than the one kept. `false`: an older one came.
    fn keep(&self, import: &Id<Import>, row: &AnswerRow) -> Result<bool, DbFault>;
    /// The answer kept for this class or client, if any.
    fn answer(
        &self,
        import: &Id<Import>,
        about: SaidKind,
        outside_id: &str,
    ) -> Result<Option<AnswerRow>, DbFault>;
    /// The differences, the longest standing first. A class that has begun by `now` is not one.
    fn differences(
        &self,
        import: &Id<Import>,
        now: Timestamp,
        most: u32,
    ) -> Result<Vec<AnswerRow>, DbFault>;
    /// What was compared and what differs now. A class that has begun by `now` does not differ.
    fn sums(&self, import: &Id<Import>, now: Timestamp) -> Result<AnswerSums, DbFault>;
    /// Deletes the stored answers about a class and a client from a moment on.
    fn forget_noticed(
        &self,
        import: &Id<Import>,
        class_id: Option<&str>,
        client_id: Option<&str>,
        since: Timestamp,
    ) -> Result<(), DbFault>;
    /// Deletes some of it, and the key when no answer is left. Whether there was any.
    fn forget(&self, import: &Id<Import>, most: u32) -> Result<bool, DbFault>;
}
