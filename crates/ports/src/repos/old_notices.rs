//! What the old system told by itself of bookings and cancels, kept for each import.

use jiff::Timestamp;
use openmind_core::id::{Id, Import};
use openmind_core::import::notice::Notice;

use crate::database::DbFault;

/// A booking as the readings know it, to find its notices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OldBooking<'a> {
    pub id: &'a str,
    pub class: Option<&'a str>,
    pub person: Option<&'a str>,
}

/// A notice of one client, with the class that it speaks of, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeardNotice {
    pub class: Option<String>,
    pub at: Timestamp,
}

/// What was heard of one import.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeardSums {
    /// The newest notice of any kind. `None`: none came.
    pub last_at: Option<Timestamp>,
    pub unknown: u32,
    pub unheard: u32,
    pub last_unheard_at: Option<Timestamp>,
    /// The field names of the newest unknown one, else empty.
    pub unknown_fields: Vec<String>,
}

pub trait OldNoticeRepo {
    /// `false`: one with this message was kept already.
    fn keep(
        &self,
        import: &Id<Import>,
        told: (&str, &Notice),
        now: Timestamp,
    ) -> Result<bool, DbFault>;
    /// Keeps a notice of a kind that we want, in a shape that we do not. Only field names.
    fn keep_unknown(
        &self,
        import: &Id<Import>,
        told: (&str, &[String]),
        now: Timestamp,
    ) -> Result<bool, DbFault>;
    fn of(&self, import: &Id<Import>, booking: &OldBooking<'_>) -> Result<Vec<Notice>, DbFault>;
    fn sums(&self, import: &Id<Import>) -> Result<HeardSums, DbFault>;
    /// When notices of this class were heard after `since`, oldest first.
    fn heard_of_class(
        &self,
        import: &Id<Import>,
        class_id: &str,
        since: Timestamp,
    ) -> Result<Vec<Timestamp>, DbFault>;
    /// When notices of this client were heard after `since`, each with the class that it speaks of.
    fn heard_of_client(
        &self,
        import: &Id<Import>,
        client_id: &str,
        since: Timestamp,
    ) -> Result<Vec<HeardNotice>, DbFault>;
    /// The classes of notices heard after `since`, not of an unknown kind, each with its first
    /// `heard_at`, oldest first.
    fn classes_since(
        &self,
        import: &Id<Import>,
        since: Timestamp,
        most: u32,
    ) -> Result<Vec<(String, Timestamp)>, DbFault>;
    /// A booking that a reading found new, and of which no notice had come.
    fn miss(&self, import: &Id<Import>, outside_id: &str, now: Timestamp) -> Result<(), DbFault>;
    /// It is known by now, so it is not unheard any more.
    fn found(&self, import: &Id<Import>, outside_id: &str) -> Result<(), DbFault>;
    /// Deletes some of it. Whether there was any.
    fn forget(&self, import: &Id<Import>, most: u32) -> Result<bool, DbFault>;
}
