//! The apps that the company connected, and what was sent to each.

use jiff::Timestamp;
use openmind_core::id::{Connection, Id, Session};
use openmind_core::linked::{LinkState, LinkTrouble, LinkedApp};

use crate::database::DbFault;
use crate::linked::OutsideAccount;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkRow {
    pub id: Id<Connection>,
    pub app: LinkedApp,
    /// How we work with it. It stays as it was until a person connects again.
    pub version: u16,
    pub account: OutsideAccount,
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
