//! The apps that the company connected, and what was sent to each.

use jiff::Timestamp;
use openmind_core::consent::Consent;
use openmind_core::id::{Connection, Id, Person, Session};
use openmind_core::linked::{LinkState, LinkTrouble, LinkVia, LinkedApp, MemberState};
use openmind_core::locale::Locale;
use serde::{Deserialize, Serialize};

use crate::database::DbFault;
use crate::linked::OutsideAccount;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkRow {
    pub id: Id<Connection>,
    pub app: LinkedApp,
    /// How we work with it. It stays as it was until a person connects again.
    pub version: u16,
    pub account: OutsideAccount,
    pub via: LinkVia,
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
    /// Without those that were removed.
    fn links(&self) -> Result<Vec<LinkRow>, DbFault>;
    /// Also one that was removed.
    fn link(&self, id: &Id<Connection>) -> Result<Option<LinkRow>, DbFault>;
    /// The last one of an app to this account, also if it was removed.
    fn link_to(&self, app: LinkedApp, account: &str) -> Result<Option<LinkRow>, DbFault>;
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

/// Someone who once said yes or no to news, at the address that their emails go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewsPerson {
    pub person: Id<Person>,
    /// In small letters.
    pub address: String,
    pub given_name: String,
    pub family_name: String,
    pub locale: Option<Locale>,
    pub consent: Consent,
}

/// What we know of an address in the list of a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudienceLink {
    pub address: String,
    pub state: MemberState,
    /// Of what was sent. Empty if it was not we who sent it.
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
    /// By address.
    fn news_people(&self) -> Result<Vec<NewsPerson>, DbFault>;
    fn in_audience(&self, id: &Id<Connection>) -> Result<Vec<AudienceLink>, DbFault>;
    fn put_in_audience(&self, id: &Id<Connection>, link: &AudienceLink) -> Result<(), DbFault>;
    fn out_of_audience(&self, id: &Id<Connection>, address: &str) -> Result<(), DbFault>;
    fn audience_read(&self, id: &Id<Connection>) -> Result<Option<AudienceRead>, DbFault>;
    fn keep_audience_read(&self, id: &Id<Connection>, read: &AudienceRead) -> Result<(), DbFault>;
    /// Also how far we have read.
    fn forget_audience(&self, id: &Id<Connection>) -> Result<(), DbFault>;
}
