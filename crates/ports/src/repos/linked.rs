//! The apps that the company connected, and what was sent to each.

use jiff::Timestamp;
use openmind_core::consent::Consent;
use openmind_core::day_blocks::{Span, WorkHours};
use openmind_core::id::{Connection, Id, Person, Session, Task};
use openmind_core::linked::{LinkState, LinkTrouble, LinkVia, LinkedApp, MemberState};
use openmind_core::locale::Locale;
use serde::{Deserialize, Serialize};

use crate::database::DbFault;
use crate::linked::OutsideAccount;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkRow {
    pub id: Id<Connection>,
    pub app: LinkedApp,
    /// Whose it is. `None` for one of the company.
    pub person: Option<Id<Person>>,
    /// How we work with it. It stays as it was until a person connects again.
    pub version: u16,
    pub account: OutsideAccount,
    /// `None` for a word of a newer program, which stays as it is.
    pub via: Option<LinkVia>,
    /// What it writes in there, such as a calendar. `None` until it was made.
    pub place: Option<String>,
    /// What opens the account. `None` once it is removed.
    pub sealed: Option<String>,
    pub state: LinkState,
    /// When it last worked.
    pub last_ok_at: Option<Timestamp>,
    pub trouble: Option<LinkTrouble>,
}

/// A class as a calendar has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarLink {
    pub session: Id<Session>,
    pub event: String,
    pub content_hash: String,
    pub ends_at: Timestamp,
    /// When this content was not taken. What was there before stays there.
    pub refused_at: Option<Timestamp>,
}

pub trait LinkedRepo {
    /// Without those that were removed. Also those of single people.
    fn links(&self) -> Result<Vec<LinkRow>, DbFault>;
    /// Also one that was removed.
    fn link(&self, id: &Id<Connection>) -> Result<Option<LinkRow>, DbFault>;
    /// The last one of an app to this account, also if it was removed. For an app of single people,
    /// that of this person.
    fn link_to(
        &self,
        app: LinkedApp,
        account: &str,
        person: Option<&Id<Person>>,
    ) -> Result<Option<LinkRow>, DbFault>;
    /// Those that were removed and whose right was not given back yet.
    fn ending_links(&self) -> Result<Vec<LinkRow>, DbFault>;
    /// Adds it, or keeps all of it that can change.
    fn keep_link(&self, row: &LinkRow, now: Timestamp) -> Result<(), DbFault>;
}

/// What the calendar of a connection holds. Only Google Calendar uses it.
pub trait CalendarLinkRepo {
    /// What was sent and is not over yet, also what was refused.
    fn in_calendar(
        &self,
        id: &Id<Connection>,
        now: Timestamp,
    ) -> Result<Vec<CalendarLink>, DbFault>;
    fn put_in_calendar(&self, id: &Id<Connection>, link: &CalendarLink) -> Result<(), DbFault>;
    fn out_of_calendar(&self, id: &Id<Connection>, session: &Id<Session>) -> Result<(), DbFault>;
    /// What is over stays there, and need not be known here.
    fn forget_calendar(&self, id: &Id<Connection>, over_by: Timestamp) -> Result<(), DbFault>;
}

/// Whose a block of time is, in the calendar of a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockState {
    /// We put it there, and may move it.
    Ours,
    /// The person moved it, so it stays there.
    Theirs,
    /// The person removed it, or it was not taken. It does not come back.
    Gone,
    /// We are taking it out.
    Leaving,
}

/// A time in which a person works on a task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskBlock {
    pub event: String,
    pub task: Id<Task>,
    /// As it was sent.
    pub title: String,
    pub span: Span,
    pub state: BlockState,
}

/// When a calendar of a person was last compared, and with what of ours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnLook {
    pub at: Timestamp,
    pub seen_hash: String,
}

/// What the calendar of a person holds, and when they work.
pub trait OwnCalendarRepo {
    /// `None` for who said nothing yet.
    fn work_hours(&self, person: &Id<Person>) -> Result<Option<WorkHours>, DbFault>;
    fn set_work_hours(&self, person: &Id<Person>, hours: &WorkHours) -> Result<(), DbFault>;
    fn own_look(&self, id: &Id<Connection>) -> Result<Option<OwnLook>, DbFault>;
    fn keep_own_look(&self, id: &Id<Connection>, look: &OwnLook) -> Result<(), DbFault>;
    /// By time.
    fn task_blocks(&self, id: &Id<Connection>) -> Result<Vec<TaskBlock>, DbFault>;
    fn put_task_block(&self, id: &Id<Connection>, block: &TaskBlock) -> Result<(), DbFault>;
    fn drop_task_block(&self, id: &Id<Connection>, event: &str) -> Result<(), DbFault>;
    /// Those that were over by then.
    fn forget_task_blocks(&self, id: &Id<Connection>, over_by: Timestamp) -> Result<(), DbFault>;
    /// Also when it was last compared.
    fn forget_own_calendar(&self, id: &Id<Connection>) -> Result<(), DbFault>;
}

/// Someone who once said yes or no to news, at the address that their emails go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewsPerson {
    pub person: Id<Person>,
    /// In small letters.
    pub address: String,
    pub given_name: String,
    pub family_name: String,
    pub locale: Option<Locale>,
    /// `None` if they never gave an answer.
    pub consent: Option<Consent>,
}

/// What we know of an address in the list of a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudienceLink {
    pub address: String,
    pub state: MemberState,
    /// For whom it was sent.
    pub people: Vec<Id<Person>>,
    /// The time of the answer here that this stands for. `None` if it is nobody's any more.
    pub said_at: Option<Timestamp>,
    /// When they left, by the clock there.
    pub left_at: Option<Timestamp>,
    /// Of what was sent. Empty if it was not we who sent it, or if nobody knows whether it arrived.
    pub content_hash: String,
    /// When this content was not taken.
    pub refused_at: Option<Timestamp>,
}

/// How far we have read what people chose there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudienceRead {
    /// What happened before this is known. `None` before the first round is over.
    pub since: Option<Timestamp>,
    /// When the last round began.
    pub begun: Timestamp,
    /// Which people come next, and how many of them to pass over. `None` when the round is over.
    pub next: Option<(MemberState, u32)>,
}

/// What the list of a connection holds. Only Mailchimp uses it.
pub trait AudienceLinkRepo {
    /// Everyone who gave an answer about news, by address.
    fn news_people(&self) -> Result<Vec<NewsPerson>, DbFault>;
    /// Everyone who gets emails at one of these, also those who never gave an answer.
    fn people_at(&self, addresses: &[String]) -> Result<Vec<NewsPerson>, DbFault>;
    fn audience_link(
        &self,
        id: &Id<Connection>,
        address: &str,
    ) -> Result<Option<AudienceLink>, DbFault>;
    fn in_audience(&self, id: &Id<Connection>) -> Result<Vec<AudienceLink>, DbFault>;
    fn put_in_audience(&self, id: &Id<Connection>, link: &AudienceLink) -> Result<(), DbFault>;
    fn out_of_audience(&self, id: &Id<Connection>, address: &str) -> Result<(), DbFault>;
    fn audience_read(&self, id: &Id<Connection>) -> Result<Option<AudienceRead>, DbFault>;
    fn keep_audience_read(&self, id: &Id<Connection>, read: &AudienceRead) -> Result<(), DbFault>;
    /// Also how far we have read.
    fn forget_audience(&self, id: &Id<Connection>) -> Result<(), DbFault>;
}

/// What we know of a file in the folder of a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderFile {
    /// What it is, such as the report of one month.
    pub key: String,
    /// Its id there. `None` while there is nothing to say.
    pub file: Option<String>,
    /// Of what was sent. Empty until we know that it arrived.
    pub content_hash: String,
    /// It never changes again, or a person removed it there.
    pub is_final: bool,
    pub checked_at: Timestamp,
    /// When this content was not taken.
    pub refused_at: Option<Timestamp>,
}

/// What the folder of a connection holds. Only Google Drive uses it.
pub trait FolderFileRepo {
    fn in_folder(&self, id: &Id<Connection>) -> Result<Vec<FolderFile>, DbFault>;
    fn put_in_folder(&self, id: &Id<Connection>, file: &FolderFile) -> Result<(), DbFault>;
    fn forget_folder(&self, id: &Id<Connection>) -> Result<(), DbFault>;
}
