//! Webinars and meetings, and who signed up.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::online::{LiveCopy, LiveGift, LiveTotals, LiveTrouble};
use openmind_core::contact::Email;
use openmind_core::id::{Id, LiveEvent, LiveGuest, Person, Studio};
use openmind_core::locale::Locale;
use openmind_core::online::{ClaimState, LiveKind, LiveState, LiveTimes};

use super::Saved;
use crate::database::DbFault;

/// A room at the service, and where in the account it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomRef {
    pub place: String,
    pub room: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveEventRow {
    pub id: Id<LiveEvent>,
    pub studio: Id<Studio>,
    pub kind: LiveKind,
    pub copy: BTreeMap<String, LiveCopy>,
    pub language: Locale,
    pub times: LiveTimes,
    pub seats: Option<u32>,
    pub host: Option<Id<Person>>,
    pub elsewhere: Option<String>,
    pub gift: Option<LiveGift>,
    /// Our own address, for the links in emails.
    pub origin: String,
    pub made_by: Id<Person>,
    pub stopped_at: Option<Timestamp>,
    pub room: Option<RoomRef>,
    pub host_seen_at: Option<Timestamp>,
    pub guest_seen_at: Option<Timestamp>,
    pub closed_at: Option<Timestamp>,
    /// When who came was known to the end.
    pub counted_at: Option<Timestamp>,
    /// Since when, and how many, came in through the one link of a meeting.
    pub entries: Option<(Timestamp, u32)>,
    pub invites: u32,
    pub troubles: BTreeMap<LiveTrouble, u32>,
    pub totals: Option<LiveTotals>,
    pub forgotten_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub version: u32,
}

impl LiveEventRow {
    pub fn state(&self) -> LiveState {
        LiveState {
            times: self.times,
            stopped_at: self.stopped_at,
            host_seen_at: self.host_seen_at,
            guest_seen_at: self.guest_seen_at,
        }
    }
}

/// A yes to news by email, and the words they agreed to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewsYes {
    pub at: Timestamp,
    pub words: String,
}

/// `Debug` prints no name and no address.
#[derive(Clone, PartialEq, Eq)]
pub struct LiveGuestRow {
    pub id: Id<LiveGuest>,
    pub event: Id<LiveEvent>,
    pub person: Option<Id<Person>>,
    pub given_name: String,
    pub family_name: String,
    pub email: Email,
    pub language: Locale,
    pub news: Option<NewsYes>,
    pub signed_up_at: Timestamp,
    /// When the email with their link was planned last.
    pub link_sent_at: Timestamp,
    /// How often, by signing up.
    pub links_sent: u32,
    pub stopped_at: Option<Timestamp>,
    pub opened_at: Option<Timestamp>,
    pub minutes: Option<u32>,
    pub claim: Option<(ClaimState, Timestamp)>,
}

impl std::fmt::Debug for LiveGuestRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LiveGuestRow({})", self.id)
    }
}

pub trait LiveRepo {
    fn event(&self, event: &Id<LiveEvent>) -> Result<Option<LiveEventRow>, DbFault>;
    /// Those of a studio, the latest first.
    fn events(&self, studio: &Id<Studio>, most: u32) -> Result<Vec<LiveEventRow>, DbFault>;
    /// Of all studios, webinars that are not over, the next one first.
    fn webinars_to_come(&self, now: Timestamp) -> Result<Vec<LiveEventRow>, DbFault>;
    fn add_event(&self, event: &LiveEventRow) -> Result<(), DbFault>;
    /// What people wrote. Writes only if the version is still that of the row, and adds one to it.
    fn change_event(&self, event: &LiveEventRow) -> Result<Saved, DbFault>;
    /// Everything else about it: the room, what happened there, and the numbers.
    fn note_event(&self, event: &LiveEventRow) -> Result<(), DbFault>;

    fn guest(&self, guest: &Id<LiveGuest>) -> Result<Option<LiveGuestRow>, DbFault>;
    fn guest_at(
        &self,
        event: &Id<LiveEvent>,
        email: &Email,
    ) -> Result<Option<LiveGuestRow>, DbFault>;
    /// In the order in which they signed up.
    fn guests(&self, event: &Id<LiveEvent>) -> Result<Vec<LiveGuestRow>, DbFault>;
    /// Without those who can't come.
    fn seats_taken(&self, event: &Id<LiveEvent>) -> Result<u32, DbFault>;
    /// Adds them, or replaces the row with the same id.
    fn keep_guest(&self, guest: &LiveGuestRow) -> Result<(), DbFault>;
    fn forget_guests(&self, event: &Id<LiveEvent>) -> Result<(), DbFault>;

    /// They, or whoever has the same mailbox. It is known by a keyed hash.
    fn had_gift(&self, person: &Id<Person>, mailbox_hash: &str) -> Result<bool, DbFault>;
    fn note_gift(
        &self,
        person: &Id<Person>,
        mailbox_hash: &str,
        at: Timestamp,
    ) -> Result<(), DbFault>;
}
