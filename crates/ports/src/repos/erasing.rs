//! Erasing a client, and what stands in the way of it.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use openmind_core::erasing::{MentionIn, Unsettled};
use openmind_core::id::{Id, Import, Merchant, Person};
use serde::{Deserialize, Serialize};

use crate::database::DbFault;

/// What becomes of a person, and the hashes that another system may bring again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Erasure {
    /// The name that stands in the place of theirs.
    pub called: String,
    pub now: Timestamp,
    pub marks: Vec<String>,
}

/// A person who was erased, with what stands for them.
pub type PersonErasure = (Id<Person>, Erasure);

/// Where their name still stands in text that staff look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MentionRow {
    pub kind: MentionIn,
    pub about: String,
}

/// One person who was erased, and the services that still hold them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErasureRow {
    pub person_id: Id<Person>,
    pub erased_at: Timestamp,
    pub open_at: Vec<String>,
    pub is_kept: bool,
}

/// An import that holds a row of theirs: its merchant, its source, and their number there.
pub type Imported = (Id<Merchant>, String, String);

/// A person with errands, and the lowest id of theirs.
pub type ErrandPerson = (Id<Person>, i64);

/// The company that keeps something of a person who was erased.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrandService {
    Stripe,
    Mailchimp,
    Twilio,
    Files,
}

/// One thing that another company still holds of a person who was erased.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrandRow {
    pub id: i64,
    pub service: ErrandService,
    pub place: String,
    pub reference: String,
}

/// Where a text or a key may name a client. Each of these tables grows with the years.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TraceIn {
    /// The answers of commands that ran.
    Answers,
    /// What was sent, and what is still to do outside.
    Effects,
    /// What imports read from an old system.
    Staged,
}

impl TraceIn {
    pub const ALL: [Self; 3] = [Self::Answers, Self::Effects, Self::Staged];
}

/// A row that names a client, by its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
    pub r#in: TraceIn,
    pub key: Vec<String>,
    /// An invitation, whose address is sealed. It goes once it is over, whoever it was for.
    pub is_sealed: bool,
}

/// What names a few clients who are erased together, in small letters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NamedBy {
    /// Their ids, their whole names, and the addresses that nobody else has.
    pub words: Vec<String>,
    /// The emails among them.
    pub emails: Vec<String>,
    /// Their numbers in each import: its id, a space, and the number.
    pub numbers: Vec<String>,
}

/// When the note of a person was kept.
pub type KeptNote = (Timestamp, Id<Person>);

pub trait ErasingRepo {
    fn unsettled(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<Unsettled>, DbFault>;
    /// Where their name still stands, at most `most` places.
    fn mentions(&self, person: &Id<Person>, most: u32) -> Result<Vec<MentionRow>, DbFault>;
    /// The imports that hold a row of theirs.
    fn imported(&self, person: &Id<Person>) -> Result<Vec<Imported>, DbFault>;
    /// The distinct non-empty given names of a person and those joined into them.
    fn given_names(&self, person: &Id<Person>) -> Result<Vec<String>, DbFault>;
    /// What names these people. An address that one of them shares with another of them counts.
    fn named_by(&self, people: &[Id<Person>]) -> Result<NamedBy, DbFault>;
    /// The key of the last of the next `most` rows after this one. `None`: fewer are left.
    fn next_part(
        &self,
        r#in: TraceIn,
        after: &[String],
        most: u32,
    ) -> Result<Option<Vec<String>>, DbFault>;
    /// The rows that name them, after one key and up to another. `None`: up to the end.
    fn traces(
        &self,
        r#in: TraceIn,
        between: (&[String], Option<&[String]>),
        named: &NamedBy,
    ) -> Result<Vec<Trace>, DbFault>;
    /// Those that came since.
    fn new_traces(&self, since: Timestamp, named: &NamedBy) -> Result<Vec<Trace>, DbFault>;
    /// Deletes them, and what hangs on a row of an import.
    fn forget_traces(&self, traces: &[Trace]) -> Result<(), DbFault>;
    /// Erases one record, without what [`ErasingRepo::traces`] finds. Runs the same steps for every
    /// person that went into it.
    fn erase(&self, person: &Id<Person>, erasure: &Erasure) -> Result<(), DbFault>;
    /// Writes what of the erasures the database lacks, and erases those who are here and not yet
    /// erased. One entry makes up in the books for what was still open.
    fn again(&self, all: &[PersonErasure], now: Timestamp) -> Result<(), DbFault>;
    /// Those whose note in the bucket is not written yet, at most `most`.
    fn unkept(&self, most: u32) -> Result<Vec<PersonErasure>, DbFault>;
    /// Writes when the note was kept, unless a mark came meanwhile.
    fn kept(&self, person: &Id<Person>, marks: u32, now: Timestamp) -> Result<(), DbFault>;
    /// Its note is not in the bucket any more, so it is written again.
    fn lost_note(&self, person: &Id<Person>) -> Result<(), DbFault>;
    /// Every mark, by the person it stands for.
    fn marks(&self) -> Result<BTreeMap<String, Id<Person>>, DbFault>;
    /// Adds one mark, and writes the note once more if it is new.
    fn add_mark(&self, person: &Id<Person>, mark: &str) -> Result<(), DbFault>;
    /// Who is in the table of erasures.
    fn erased_people(&self) -> Result<BTreeSet<Id<Person>>, DbFault>;
    /// Who a mark stands for, if anyone.
    fn marked(&self, mark: &str) -> Result<Option<Id<Person>>, DbFault>;
    /// Forgets what an import holds of one erased client whose record did not exist here.
    fn forget_client(
        &self,
        import: &Id<Import>,
        person: &Id<Person>,
        outside_id: &str,
    ) -> Result<(), DbFault>;
    /// The newest first, at most `most`.
    fn list(&self, most: u32) -> Result<Vec<ErasureRow>, DbFault>;
    /// The errands of one person, the oldest first, at most `most`.
    fn errands(&self, person: &Id<Person>, most: u32) -> Result<Vec<ErrandRow>, DbFault>;
    /// Deletes one errand that is done.
    fn errand_done(&self, errand_id: i64) -> Result<(), DbFault>;
    /// Writes that an errand failed at this time.
    fn errand_failed(&self, errand_id: i64, now: Timestamp) -> Result<(), DbFault>;
    /// Adds one errand for a person, if it is new.
    fn add_errand(
        &self,
        errand: (&Id<Person>, ErrandService, &str, &str, Timestamp),
    ) -> Result<(), DbFault>;
    /// Each person with errands, with the lowest id of theirs.
    fn errand_people(&self) -> Result<Vec<ErrandPerson>, DbFault>;
}
