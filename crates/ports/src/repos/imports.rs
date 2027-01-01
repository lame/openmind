//! What another system said about a studio, and what became of it here.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::business::Business;
use openmind_core::contact::Email;
use openmind_core::id::{
    Booking, Id, Import, Membership, Merchant, Pass, Person, Product, Service, StoredFile, Studio,
};
use openmind_core::import::plan::{
    Compared, Count, Fetched, Head, ImportState, Layout, SignedOff, Step,
};
use openmind_core::import::record::Record;
use openmind_core::import::{
    FutureUses, ImportPart, ImportSource, NameDecision, NameKind, PastOutcome, Trouble, Verdict,
};
use openmind_core::money::Cents;

use super::people::PersonName;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportRow {
    pub id: Id<Import>,
    pub merchant: Id<Merchant>,
    pub studio: Id<Studio>,
    pub source: ImportSource,
    pub future_uses: FutureUses,
    pub state: ImportState,
    pub round: u32,
    /// `None`: it waits for a person.
    pub step: Option<Step>,
    pub fault: Option<String>,
    pub signed: Option<SignedOff>,
    pub started_by: Id<Person>,
    pub started_at: Timestamp,
    pub moved_at: Option<Timestamp>,
    pub bills_from: Option<Timestamp>,
    /// How many rows there were of each kind when it last came to rest.
    pub counts: Vec<Count>,
    /// When the members without a card were last asked for one.
    pub cards_asked_at: Option<Timestamp>,
    /// The last time that the old system was read directly.
    pub fetched: Option<Fetched>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportFileRow {
    pub id: Id<StoredFile>,
    pub import: Id<Import>,
    pub name: String,
    pub bytes: u32,
    pub part_bytes: u32,
    pub parts_here: u32,
    pub layout: Option<Layout>,
    pub head: Option<Head>,
    /// The round it was read in.
    pub read_in: Option<u32>,
    pub rows_read: u32,
    pub added_at: Timestamp,
}

/// A row as it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadRow {
    pub part: ImportPart,
    pub outside_id: String,
    pub other_name: Option<String>,
    pub who: Option<String>,
    pub record: Record,
    pub hash: String,
    pub troubles: Vec<Trouble>,
    /// `Unchecked` if it can be used.
    pub verdict: Verdict,
    pub sort: String,
}

/// What happened to a row that was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptRow {
    New,
    /// Instead of what an earlier round said.
    Again,
    /// This round had one of the same name, which stays.
    Twice {
        same: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagedRow {
    pub part: ImportPart,
    pub outside_id: String,
    pub who: Option<String>,
    pub record: Record,
    pub troubles: Vec<Trouble>,
    pub verdict: Verdict,
    pub sort: String,
    pub our_id: Option<String>,
    /// Whether the import made ours.
    pub made: bool,
    /// As it was last brought over.
    pub applied: Option<Record>,
    /// Its line changed over, so what the old system says of it now does not count.
    pub is_ours: bool,
}

/// What changes over with a line of business. For classes it is all but these, because whatever
/// belongs to no other line goes with them.
#[derive(Debug)]
pub struct Taken<'a> {
    pub line: Business,
    pub services: Vec<&'a Id<Service>>,
    pub products: Vec<&'a Id<Product>>,
}

/// How to find a row of another file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outside<'a> {
    Id(&'a str),
    /// Such as an email. Two can have it.
    OtherName(&'a str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameRow {
    pub kind: NameKind,
    pub plain: String,
    pub name: String,
    pub decision: NameDecision,
    pub our_id: Option<String>,
    pub made: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastVisitRow {
    pub day: Date,
    pub service: String,
    pub instructor: Option<String>,
    pub outcome: PastOutcome,
}

/// Someone who is here already.
pub type Known = (Id<Person>, PersonName);

/// Which rows are looked at again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    /// Those that a decision can change.
    Open,
    /// Those that came over or are over too, because a day has passed or other files have come.
    All,
}

/// A booking of a line that runs here, and the pass it took from, which the old system still keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Across {
    pub booking: Id<Booking>,
    pub pass: Id<Pass>,
}

pub trait ImportRepo {
    /// The newest first, with those that were undone.
    fn all(&self) -> Result<Vec<ImportRow>, DbFault>;
    fn get(&self, import: &Id<Import>) -> Result<Option<ImportRow>, DbFault>;
    /// Fails if the merchant has one already.
    fn add(&self, import: &ImportRow) -> Result<(), DbFault>;
    fn change(&self, import: &ImportRow) -> Result<(), DbFault>;

    /// In the order they came.
    fn files(&self, import: &Id<Import>) -> Result<Vec<ImportFileRow>, DbFault>;
    fn file(&self, file: &Id<StoredFile>) -> Result<Option<ImportFileRow>, DbFault>;
    /// Adds it, or replaces what is known about it.
    fn put_file(&self, file: &ImportFileRow) -> Result<(), DbFault>;
    fn remove_file(&self, file: &Id<StoredFile>) -> Result<(), DbFault>;

    /// One that says nothing new keeps its verdict.
    fn keep(&self, import: &Id<Import>, row: &ReadRow, round: u32) -> Result<KeptRow, DbFault>;
    /// Rows with one of these verdicts, in their order. `after` is the sort and the outside id of
    /// the last one before.
    fn rows(
        &self,
        import: &Id<Import>,
        which: (ImportPart, Verdict),
        after: Option<(&str, &str)>,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault>;
    /// At most two, which is enough to know that a name is not clear.
    fn find(
        &self,
        import: &Id<Import>,
        part: ImportPart,
        name: Outside<'_>,
    ) -> Result<Vec<StagedRow>, DbFault>;
    /// Every people row of an import.
    fn people_rows(&self, import: &Id<Import>) -> Result<Vec<StagedRow>, DbFault>;
    /// The next of them after this number, at most `most`.
    fn people_after(
        &self,
        import: &Id<Import>,
        after: &str,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault>;
    /// Whether a row of this part is about this client.
    fn has_of(&self, import: &Id<Import>, part: ImportPart, who: &str) -> Result<bool, DbFault>;
    /// The classes of booking rows that could not come over, so their places here are short.
    fn lost_booking_classes(&self, import: &Id<Import>) -> Result<Vec<String>, DbFault>;
    /// Whether any row of the import waits to be brought over.
    fn has_waiting(&self, import: &Id<Import>) -> Result<bool, DbFault>;
    /// Whether any row waits, apart from the unchecked rows of a quick reading that stopped in this
    /// round.
    fn has_waiting_apart(&self, import: &Id<Import>, round: u32) -> Result<bool, DbFault>;
    /// Rows of a part that are about this client, by their outside id.
    fn of_client(
        &self,
        import: &Id<Import>,
        part: ImportPart,
        who: &str,
    ) -> Result<Vec<StagedRow>, DbFault>;
    /// The next client after this one, by the id there.
    fn next_client(
        &self,
        import: &Id<Import>,
        after: Option<&str>,
    ) -> Result<Option<String>, DbFault>;
    /// The next one of whom this round had a booking or a sale.
    fn next_met(
        &self,
        import: &Id<Import>,
        round: u32,
        after: Option<&str>,
    ) -> Result<Option<String>, DbFault>;
    /// The row of this part that stands for this one of ours.
    fn of_ours(
        &self,
        import: &Id<Import>,
        part: ImportPart,
        our_id: &str,
    ) -> Result<Option<StagedRow>, DbFault>;
    /// Rows of a part that a person should look at, after this outside id.
    fn troubled(
        &self,
        import: &Id<Import>,
        part: ImportPart,
        after: &str,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault>;
    /// So many of those that came over are to go again, and what was of the past goes at once.
    /// `false`: all of it was so already.
    fn give_up(&self, import: &Id<Import>, most: u32) -> Result<bool, DbFault>;
    /// Its verdict and troubles, and what ours is.
    fn mark(&self, import: &Id<Import>, row: &StagedRow) -> Result<(), DbFault>;
    /// They are looked at again. Gone ones stay gone.
    /// the client. How many there were.
    fn check_past(&self, import: &Id<Import>, part: ImportPart, most: u32) -> Result<u64, DbFault>;
    fn drop_row(
        &self,
        import: &Id<Import>,
        part: ImportPart,
        outside_id: &str,
    ) -> Result<(), DbFault>;
    /// So many are looked at again, but none that a person or a day settled for good. Of
    /// the past only what was a problem. `false`: there were none left.
    fn uncheck(
        &self,
        import: &Id<Import>,
        part: ImportPart,
        how: Again,
        most: u32,
    ) -> Result<bool, DbFault>;
    /// So many that were not in this round are gone. What never came over is forgotten. `false`:
    /// there were none left.
    fn sweep(
        &self,
        import: &Id<Import>,
        part: ImportPart,
        round: u32,
        most: u32,
    ) -> Result<bool, DbFault>;
    /// Like `sweep` for bookings, but only rows whose record names one of these classes.
    fn sweep_classes(
        &self,
        import: &Id<Import>,
        classes: &[String],
        round: u32,
        most: u32,
    ) -> Result<bool, DbFault>;
    fn counts(&self, import: &Id<Import>) -> Result<Vec<Count>, DbFault>;
    /// Both sides of what must be equal.
    fn compare(&self, import: &Id<Import>) -> Result<Vec<Compared>, DbFault>;

    /// Notes a name, if it is new.
    fn meet(
        &self,
        import: &Id<Import>,
        kind: NameKind,
        plain: &str,
        name: &str,
    ) -> Result<(), DbFault>;
    fn names(&self, import: &Id<Import>) -> Result<Vec<NameRow>, DbFault>;
    fn decide(
        &self,
        import: &Id<Import>,
        name: &NameRow,
        by: Option<&Id<Person>>,
    ) -> Result<(), DbFault>;

    /// Turns so many checked rows of the past into visits or sales, and lets go of the rows. How
    /// many there were.
    fn keep_past(&self, import: &Id<Import>, part: ImportPart, most: u32) -> Result<u64, DbFault>;
    /// What this person did before the move, the newest first.
    fn past_visits(&self, person: &Id<Person>, most: u32) -> Result<Vec<PastVisitRow>, DbFault>;

    /// Whoever has this address and still comes.
    fn who_has(&self, email: &Email) -> Result<Vec<Known>, DbFault>;
    /// When the last of them was added.
    fn last_with(&self, email: &Email) -> Result<Option<Timestamp>, DbFault>;
    /// Whether the visits of this pass are those that the old system says are left: the import made
    /// it, or it is of the paid days of a membership that the import made.
    fn is_as_said(&self, import: &Id<Import>, pass: &Id<Pass>) -> Result<bool, DbFault>;
    /// Removes what the import made of a row. Fails when something of ours needs it.
    fn remove_ours(&self, part: ImportPart, our_id: &str) -> Result<(), DbFault>;
    /// Removes what was made for a name. Fails when something of ours needs it.
    fn remove_named(&self, kind: NameKind, our_id: &str) -> Result<(), DbFault>;
    /// The imported memberships that still run, after this one.
    fn memberships(
        &self,
        import: &Id<Import>,
        after: Option<&Id<Membership>>,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault>;
    /// Who pays an imported membership that goes on, and has no card that we can charge.
    fn without_card(&self, import: &Id<Import>, most: u32) -> Result<Vec<Id<Person>>, DbFault>;
    /// Takes the periods and the passes of a membership away, to write them anew.
    fn clear_membership(&self, membership: &Id<Membership>) -> Result<(), DbFault>;
    /// Gives back all that bookings which still follow took from passes that still follow, as if no
    /// one had chosen yet. What one of them took from a pass of ours stays, unless it was cancelled.
    fn clear_uses(&self, import: &Id<Import>) -> Result<(), DbFault>;
    /// Bookings to come that have a place and took from no pass yet, after this one, by the time of
    /// the class. With the row they come from.
    fn to_pay(
        &self,
        import: &Id<Import>,
        after: Option<&str>,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault>;
    /// A pass has more visits and more value than was thought, because the old system had taken this
    /// one off already.
    fn add_to_pass(&self, pass: &str, uses: i64, value: Cents) -> Result<(), DbFault>;
    /// What was brought over of a line is ours from now on. No later reading touches it.
    fn take_over(
        &self,
        import: &Id<Import>,
        what: &Taken<'_>,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    /// All that is left after the last line, so that nothing falls between them.
    fn take_over_rest(&self, import: &Id<Import>, now: Timestamp) -> Result<(), DbFault>;
    /// The bookings that run here by now, but took from a pass that still follows.
    fn across(&self, import: &Id<Import>) -> Result<Vec<Across>, DbFault>;
    /// Makes what such a booking took a pass of its own, which is ours. The other one has as many
    /// visits left as before.
    fn split_off(
        &self,
        import: &Id<Import>,
        what: &Across,
        new: &Id<Pass>,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    /// Where the old system takes a visit only when the class is over: takes what was split off and
    /// is still to come from the passes that follow, so nobody has it twice.
    fn hold_back(&self, import: &Id<Import>, now: Timestamp) -> Result<(), DbFault>;
    /// Of what was taken over at this moment: what bookings of classes that are over took from
    /// passes was earned in the old system.
    fn end_past_uses(&self, import: &Id<Import>, now: Timestamp) -> Result<(), DbFault>;
    /// Lets the first bills of the imported memberships go out. How many there were.
    fn release_bills(&self, import: &Id<Import>) -> Result<u64, DbFault>;
    /// Deletes some of what the old system said. How many rows there were.
    fn forget(&self, import: &Id<Import>, most: u32) -> Result<u64, DbFault>;

    /// The same after an undo, when nothing of ours is left that the rows stand for.
    fn forget_wholly(&self, import: &Id<Import>, most: u32) -> Result<u64, DbFault>;
}
