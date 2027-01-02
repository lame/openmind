//! The people a company knows, as its staff look them up and keep them.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::contact::{Email, Phone};
use openmind_core::id::{ContactPoint, Id, Merchant, Person, StoredFile, Tag};
use openmind_core::locale::Locale;

use super::Saved;
use super::people::PersonName;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    pub name: PersonName,
    /// Empty if they said none.
    pub pronouns: String,
    pub born_on: Option<Date>,
    pub locale: Option<Locale>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whom {
    Everyone,
    /// Nobody who works here.
    Clients,
    /// Only who works here.
    Staff,
}

/// Whether someone still comes here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Active,
    Archived,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryRow {
    pub id: Id<Person>,
    pub details: Details,
    pub presence: Presence,
    pub version: u32,
}

/// One line of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryLine {
    pub id: Id<Person>,
    pub name: PersonName,
    pub email: Option<Email>,
    pub phone: Option<Phone>,
    pub tags: Vec<Id<Tag>>,
    pub presence: Presence,
    pub photo: Option<Id<StoredFile>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    Email(Email),
    Phone(Phone),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "each is a column of its own")]
pub struct ContactRow {
    pub id: Id<ContactPoint>,
    pub reach: Reach,
    pub is_main: bool,
    pub signs_in: bool,
    /// Someone typed in a code that was sent there. One that signs in may lack that: the first
    /// owner's, whom whoever set the company up named.
    pub is_proven: bool,
    /// By staff, or from another record, after the person was here. Such an email opens an account
    /// that keeps a card or answers only once it is proven.
    pub was_added_later: bool,
}

/// When someone's address was written down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    /// With the record itself, or read from where the record came from.
    WithRecord,
    Later,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardianRow {
    pub guardian: Id<Person>,
    pub dependent: Id<Person>,
    /// Of the other of the two.
    pub name: PersonName,
    pub can_book: bool,
    pub can_pay: bool,
    /// The guardian worked here when it was set, so it ends with their last role.
    pub with_role: bool,
}

/// The rest of a list.
#[derive(Clone, Copy, Debug)]
pub struct Page<'a> {
    /// The last one of the page before.
    pub after: Option<&'a Id<Person>>,
    pub most: u32,
}

/// It knows nobody who was erased, or merged into another.
pub trait DirectoryRepo {
    /// Those who still come, by family name.
    fn list(&self, page: Page<'_>, whom: Whom) -> Result<Vec<DirectoryLine>, DbFault>;
    fn list_tagged(&self, tag: &Id<Tag>, page: Page<'_>) -> Result<Vec<DirectoryLine>, DbFault>;
    /// Whoever has a word with each of these starts. At most four starts are looked at.
    fn find(&self, starts: &[String], most: u32) -> Result<Vec<DirectoryLine>, DbFault>;

    /// The day on which each of them last came, also to the system before this one. Whoever never came
    /// is left out.
    fn last_visits(
        &self,
        people: &[Id<Person>],
        now: Timestamp,
        today: Date,
    ) -> Result<BTreeMap<Id<Person>, Date>, DbFault>;

    fn get(&self, person: &Id<Person>) -> Result<Option<DirectoryRow>, DbFault>;
    fn add(&self, person: &Id<Person>, details: &Details, at: Timestamp) -> Result<(), DbFault>;
    /// Writes only if the version is still that of the row, and adds one to it.
    fn change(&self, person: &DirectoryRow, at: Timestamp) -> Result<Saved, DbFault>;
    fn set_presence(
        &self,
        person: &Id<Person>,
        presence: Presence,
        at: Timestamp,
    ) -> Result<(), DbFault>;

    fn contacts(&self, person: &Id<Person>) -> Result<Vec<ContactRow>, DbFault>;
    /// The first of its kind becomes the main one. It signs nobody in until it is proven.
    fn add_contact(
        &self,
        person: &Id<Person>,
        id: &Id<ContactPoint>,
        reach: &Reach,
        written: Written,
    ) -> Result<(), DbFault>;
    /// Another of its kind becomes the main one, if this was it.
    fn remove_contact(&self, person: &Id<Person>, contact: &ContactRow) -> Result<(), DbFault>;
    /// Whether they have to do with this merchant: a booking that was not cancelled, a request, a
    /// pass, a membership, credit or a card, or a visit in the system before this one.
    fn is_client_of(&self, person: &Id<Person>, merchant: &Id<Merchant>) -> Result<bool, DbFault>;
    /// Someone may sign in with this one, as if it had come with the record.
    fn let_in(&self, person: &Id<Person>, id: &Id<ContactPoint>) -> Result<(), DbFault>;
    /// No email of theirs signs them in any more or counts as proven, but this one if it did.
    fn close_emails(
        &self,
        person: &Id<Person>,
        but: Option<&Id<ContactPoint>>,
    ) -> Result<(), DbFault>;
    fn make_main(&self, person: &Id<Person>, contact: &ContactRow) -> Result<(), DbFault>;

    fn guardians(&self, dependent: &Id<Person>) -> Result<Vec<GuardianRow>, DbFault>;
    fn dependents(&self, guardian: &Id<Person>) -> Result<Vec<GuardianRow>, DbFault>;
    /// The name of the row is not looked at. One that is there keeps its `with_role`.
    fn set_guardian(&self, row: &GuardianRow) -> Result<(), DbFault>;
    /// How many there were.
    fn remove_guardian(
        &self,
        guardian: &Id<Person>,
        dependent: &Id<Person>,
    ) -> Result<u64, DbFault>;
}
