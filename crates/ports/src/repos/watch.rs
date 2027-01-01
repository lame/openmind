//! What the database says of the installation itself. Only counts and times.

use std::fmt;

use jiff::Timestamp;
use openmind_core::telemetry::Plain;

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

pub trait WatchRepo {
    fn jobs_now(&self) -> Result<Vec<JobLook>, DbFault>;
    fn sending_now(
        &self,
        now: Timestamp,
        many_tries: u32,
        failed_since: Timestamp,
    ) -> Result<SendingLook, DbFault>;
    /// When the company was set up. `None` before that.
    fn set_up_at(&self) -> Result<Option<Timestamp>, DbFault>;
    fn size_bytes(&self) -> Result<u64, DbFault>;
}
