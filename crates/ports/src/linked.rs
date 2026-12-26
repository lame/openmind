//! The apps that a studio connected: signing in there, and what each is needed for.

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::linked::{AppProvider, Registration};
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

/// What putting an event came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    Done,
    /// The calendar is no longer there.
    CalendarGone,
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

/// The way to all of them. The rest of the program knows no other, so a new app adds a line here and
/// changes nothing for those that are there.
pub trait OutsideApps {
    fn sign_in(&self, provider: AppProvider) -> &dyn AppSignIn;
    fn google_calendar(&self) -> &dyn Calendar;
}
