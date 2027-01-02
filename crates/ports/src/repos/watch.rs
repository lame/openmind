//! What the database says of the installation itself. Only counts and times.

use std::fmt;

use jiff::Timestamp;
use openmind_core::telemetry::Plain;
use openmind_core::watch::Outgoing;

use super::jobs::JobName;
use crate::database::DbFault;

/// Why timed work failed the last time. Only a [`Plain`] fault was ever written there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobFault(pub String);

impl fmt::Display for JobFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Plain for JobFault {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobLook {
    pub name: JobName,
    pub next_at: Timestamp,
    /// Until a person lets it go on, as after a restore.
    pub stands_still: bool,
    /// Without the one that runs now.
    pub faults_in_a_row: u32,
    pub last_fault: Option<JobFault>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SendingLook {
    /// Due and not done. What waits for a merchant that is not live is not due.
    pub due: u64,
    /// Since when the oldest of them has been due.
    pub oldest: Option<Timestamp>,
    /// Waits after this many tries or more.
    pub many_tries: u64,
    /// Given up since the time asked for.
    pub failed: u64,
    /// The same, where a person has to do something.
    pub needs_person: u64,
}

/// What of one kind did not go out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsent {
    pub what: Outgoing,
    /// It is late, or was tried many times, and is tried again.
    pub waits: u64,
    /// Given up, or a person has to do something first.
    pub given_up: u64,
    /// When the newest of those was last to go out.
    pub given_up_at: Option<Timestamp>,
}

/// How the copy of every change at another company stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerLook {
    pub begun_at: Timestamp,
    /// When something last arrived.
    pub arrived_at: Option<Timestamp>,
    /// The moment that the newest full copy there shows.
    pub copied_at: Option<Timestamp>,
    /// It was on once, and is not any more.
    pub off_at: Option<Timestamp>,
    /// The settings are not whole, so nothing is sent.
    pub is_wrong: bool,
    /// Lines that have not arrived.
    pub waits: u64,
    /// When the oldest of them was saved.
    pub waits_since: Option<Timestamp>,
    /// The moment of the last full copy that was proven, or of the first one.
    pub proven_at: Option<Timestamp>,
    /// Since when something there is to be marked as replaced, or a note of a deleted client can't be
    /// sent.
    pub stuck_since: Option<Timestamp>,
    /// The last proof found a difference or a fault.
    pub is_unfit: bool,
}

pub trait WatchRepo {
    /// `None` if nobody ever meant it to be on.
    fn ledger(&self) -> Result<Option<LedgerLook>, DbFault>;
    fn jobs_now(&self) -> Result<Vec<JobLook>, DbFault>;
    fn sending_now(
        &self,
        now: Timestamp,
        many_tries: u32,
        failed_since: Timestamp,
    ) -> Result<SendingLook, DbFault>;
    /// The same things by their kind, without those that are fine.
    fn unsent(
        &self,
        late_since: Timestamp,
        many_tries: u32,
        failed_since: Timestamp,
    ) -> Result<Vec<Unsent>, DbFault>;
    /// When the company was set up. `None` before that.
    fn set_up_at(&self) -> Result<Option<Timestamp>, DbFault>;
    fn size_bytes(&self) -> Result<u64, DbFault>;
}
