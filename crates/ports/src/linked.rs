//! The apps that a studio connected: signing in there, and what each is needed for.

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::consent::Agreed;
use openmind_core::day_blocks::Span;
use openmind_core::linked::{AppProvider, MemberState, Registration};
use openmind_core::secret::Secret;

use crate::service::{ServiceFault, Written};

/// What a person brought back, with all that is needed to change it for keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppCode {
    pub registration: Registration,
    pub code: Secret,
    pub verifier: Secret,
    pub return_address: String,
}

/// Opens the account for a while.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessKey {
    pub key: Secret,
    /// `None` for one that does not end by itself.
    pub until: Option<Timestamp>,
}

/// What renewing gives. Some providers give a new lasting key each time, and the old one ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renewed {
    pub access: AccessKey,
    pub lasting: Option<Secret>,
}

/// Whose account it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutsideAccount {
    /// The provider's own lasting id.
    pub id: String,
    /// What a person knows it by, such as an address.
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Granted {
    pub account: OutsideAccount,
    pub keys: Renewed,
    /// The rights that the person really gave.
    pub rights: Vec<String>,
}

/// One provider.
#[async_trait(?Send)]
pub trait AppSignIn {
    /// The code works once, so this is never sent twice.
    async fn exchange(&self, code: &AppCode) -> Result<Granted, ServiceFault>;
    async fn renew(
        &self,
        registration: &Registration,
        lasting: &Secret,
    ) -> Result<Renewed, ServiceFault>;
    /// Gives back all that this account ever allowed us.
    async fn give_back(&self, lasting: &Secret) -> Written<()>;
}

/// A provider that gives a person keys to paste.
#[async_trait(?Send)]
pub trait AppKeys {
    /// Whose account the key opens. It fails for one that opens none.
    async fn read(&self, key: &Secret) -> Result<Granted, ServiceFault>;
}

/// A calendar of our own in someone's account.
#[derive(Clone, Copy, Debug)]
pub struct OurCalendar<'a> {
    pub access: &'a Secret,
    pub id: &'a str,
}

/// What a calendar says of a class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarEvent {
    /// Ours. Letters from a to v and digits, at least five.
    pub id: String,
    pub title: String,
    pub place: String,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    /// The clock of the studio.
    pub time_zone: String,
}

/// What putting something there came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    Done,
    /// What we write in is no longer there.
    PlaceGone,
}

#[async_trait(?Send)]
pub trait Calendar {
    /// Makes a calendar and answers its id. If the answer is lost, there may be one too many.
    async fn make(&self, access: &Secret, name: &str, time_zone: &str) -> Written<String>;
    /// Adds the event, or replaces the one with its id. Twice is the same as once.
    async fn put(&self, calendar: OurCalendar<'_>, event: &CalendarEvent) -> Written<Put>;
    /// It is fine if it is gone already.
    async fn remove(&self, calendar: OurCalendar<'_>, event: &str) -> Written<()>;
}

/// Something in a calendar of ours, whoever put it there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventThere {
    pub id: String,
    pub span: Span,
}

/// Reads what a person has to do, so that work goes around it.
#[async_trait(?Send)]
pub trait OwnTimes {
    /// When the main calendar of the account is busy. It never says with what.
    async fn busy(&self, access: &Secret, during: Span) -> Result<Vec<Span>, ServiceFault>;
    /// What is in our calendar, without what takes a whole day. `None` if it is gone.
    async fn events(
        &self,
        calendar: OurCalendar<'_>,
        during: Span,
    ) -> Result<Option<Vec<EventThere>>, ServiceFault>;
}

/// A list of people who get news, in someone's account.
#[derive(Clone, Copy, Debug)]
pub struct OurAudience<'a> {
    pub access: &'a Secret,
    pub id: &'a str,
}

/// Someone for the list. Without proof that they agreed, there is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub agreed: Agreed,
    pub address: String,
    pub given_name: String,
    pub family_name: String,
    /// Such as `es`.
    pub language: String,
    /// They left the list before, and said yes again after that.
    pub is_back: bool,
}

/// Which members to read.
#[derive(Clone, Copy, Debug)]
pub struct MemberQuery {
    pub state: MemberState,
    /// Only those that came to be so after this.
    pub since: Option<Timestamp>,
    /// How many to pass over.
    pub from: u32,
}

/// What the list says of someone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// In small letters.
    pub address: String,
    /// When they came or left. `None` if the list does not know.
    pub at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberPage {
    pub members: Vec<Said>,
    /// Where the next page begins.
    pub next: Option<u32>,
}

/// How someone stands in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seated {
    On,
    /// They had left before, and stay out. With the time of that, if it is known.
    Left(Option<Timestamp>),
    /// Someone put them away, which is not a no.
    PutAway,
    /// Nothing reaches them, such as an address that does not work.
    NotReached,
    /// The list itself is no longer there.
    ListGone,
}

#[async_trait(?Send)]
pub trait Audience {
    /// The list that the account began with. `None` if it has none.
    async fn first(&self, access: &Secret) -> Result<Option<String>, ServiceFault>;
    async fn read(
        &self,
        list: OurAudience<'_>,
        query: MemberQuery,
    ) -> Result<MemberPage, ServiceFault>;
    /// `None` if they were never there. After a write the list no longer knows when someone left, so
    /// ask first.
    async fn find(
        &self,
        list: OurAudience<'_>,
        address: &str,
    ) -> Result<Option<Seated>, ServiceFault>;
    /// Adds someone, or brings their name up to date. Someone who left stays out, unless they are
    /// back.
    async fn put(&self, list: OurAudience<'_>, member: &Member) -> Written<Seated>;
    /// Writes down their no, and answers when that was by the clock there. It is fine if they are
    /// not there.
    async fn stop(&self, list: OurAudience<'_>, address: &str) -> Written<Option<Timestamp>>;
    /// Takes them out without a no, such as an address that is no longer theirs.
    async fn remove(&self, list: OurAudience<'_>, address: &str) -> Written<()>;
    /// Deletes them there for good, so that no record of them stays. [`Audience::remove`] only puts
    /// them away, where the studio can still find them.
    async fn erase(&self, list: OurAudience<'_>, address: &str) -> Written<()>;
}

/// A folder of our own in someone's account.
#[derive(Clone, Copy, Debug)]
pub struct OurFolder<'a> {
    pub access: &'a Secret,
    pub id: &'a str,
}

#[async_trait(?Send)]
pub trait Folder {
    /// Makes a folder and answers its id. If the answer is lost, there may be one too many.
    async fn make(&self, access: &Secret, name: &str) -> Written<String>;
    /// `false` if it is gone or in the bin.
    async fn is_there(&self, folder: OurFolder<'_>) -> Result<bool, ServiceFault>;
    /// An id for a file to come, so that adding it twice gives one file.
    async fn new_id(&self, access: &Secret) -> Result<String, ServiceFault>;
    /// Adds a table without rows, as a file. It is fine if it is there already.
    async fn add(&self, folder: OurFolder<'_>, file: &str, name: &str) -> Written<Put>;
    /// Puts these rows in the file, in place of what it has.
    async fn fill(&self, access: &Secret, file: &str, table: &str) -> Written<Put>;
}

/// The way to all of them. The rest of the program knows no other, so a new app adds a line here and
/// changes nothing for those that are there.
pub trait OutsideApps {
    fn sign_in(&self, provider: AppProvider) -> &dyn AppSignIn;
    /// `None` for a provider that has no such keys.
    fn keys(&self, provider: AppProvider) -> Option<&dyn AppKeys>;
    fn google_calendar(&self) -> &dyn Calendar;
    /// To write in the calendar of a person.
    fn own_calendar(&self) -> &dyn Calendar;
    fn own_times(&self) -> &dyn OwnTimes;
    fn mailchimp(&self) -> &dyn Audience;
    fn google_drive(&self) -> &dyn Folder;
}
